use anyhow::{Result, ensure};
use clap::{CommandFactory, Parser};
use futures_util::{StreamExt, stream};
use indicatif::MultiProgress;
use indicatif::{ProgressBar, ProgressStyle};
use queue::{Config, Job, Queue, Runner};
use serde_json::{Value, json};
use std::path::PathBuf;
use yoink_core::{DownloadRequest, YoinkEvent};
use yoink_download::Downloader;
use yoink_engine::{Scheduler, process, queue};
use yoink_plugin::{Registry, tools};

#[derive(Parser)]
#[command(
    name = "yoink",
    bin_name = "yoink",
    version,
    about,
    subcommand_negates_reqs = true,
    args_conflicts_with_subcommands = true
)]
struct Args {
    #[command(subcommand)]
    command: Option<Action>,
    /// HTTP(S) file URL
    #[arg(required_unless_present = "input", conflicts_with = "input")]
    url: Option<String>,
    /// UTF-8 file with one URL per line
    #[arg(short = 'i', long)]
    input: Option<PathBuf>,
    /// Output directory
    #[arg(short = 'o', long)]
    output: Option<PathBuf>,
    /// Inspect without saving
    #[arg(long, visible_aliases = ["dry-run", "list-formats"])]
    info: bool,
    /// Print one JSON object per URL
    #[arg(long)]
    json: bool,
    /// best, original or a video height limit such as 1080p
    #[arg(short = 'q', long)]
    quality: Option<String>,
    /// Override automatic URL routing
    #[arg(long)]
    plugin: Option<String>,
    /// Expected SHA-256 digest
    #[arg(long,conflicts_with_all=["input","info"])]
    sha256: Option<String>,
    #[arg(long)]
    retries: Option<u8>,
    /// Concurrent transfers (1-32)
    #[arg(short = 'j', long)]
    jobs: Option<usize>,
    /// Save to the queue without starting
    #[arg(long, conflicts_with = "info")]
    enqueue: bool,
    /// Extract audio only (MP3, video plugins)
    #[arg(long)]
    audio_only: bool,
    /// Download subtitles when available (video plugins)
    #[arg(long)]
    subtitles: bool,
    /// Save media thumbnail (video plugins)
    #[arg(long)]
    thumbnail: bool,
    /// Transfer speed cap in KB/s
    #[arg(long)]
    rate_limit_kbps: Option<u64>,
}

#[derive(clap::Subcommand)]
enum Action {
    /// Check the HTTP client and optional media tools
    Doctor,
    /// Start the authenticated loopback API (requires YOINK_TOKEN)
    Serve {
        /// Port to bind on 127.0.0.1 (overrides YOINK_PORT and config.toml; default 7890)
        #[arg(short = 'p', long)]
        port: Option<u16>,
    },
    /// Print current config or create a starter file
    Config {
        #[arg(long)]
        init: bool,
    },
    History {
        #[arg(long)]
        json: bool,
    },
    #[command(subcommand)]
    Tasks(Tasks),
    #[command(subcommand)]
    Plugin(PluginAction),
    #[command(subcommand)]
    Deps(DepsAction),
}
#[derive(clap::Subcommand)]
enum Tasks {
    List {
        #[arg(long)]
        json: bool,
    },
    Run {
        #[arg(short = 'j', long)]
        jobs: Option<usize>,
        #[arg(long)]
        json: bool,
    },
    Pause {
        id: i64,
    },
    Cancel {
        id: i64,
    },
    #[command(alias = "retry")]
    Resume {
        id: i64,
        #[arg(long)]
        json: bool,
    },
}
#[derive(clap::Subcommand)]
enum PluginAction {
    List {
        #[arg(long)]
        json: bool,
    },
    Info {
        id: String,
        #[arg(long)]
        json: bool,
    },
    Resolve {
        url: String,
    },
    /// Register a local plugin directory without executing any scripts
    Install {
        path: PathBuf,
        #[arg(long)]
        json: bool,
    },
    /// Unregister a local plugin without deleting its files
    #[command(alias = "uninstall")]
    Remove {
        id: String,
    },
}
#[derive(clap::Subcommand)]
enum DepsAction {
    List,
    Install { names: Vec<String> },
    Update { names: Vec<String> },
}

#[tokio::main]
async fn main() -> Result<()> {
    if std::env::args_os().len() == 1 {
        Args::command().print_help()?;
        return Ok(());
    }
    let args = Args::parse();
    tokio::select! {
        result=run(args)=>result,
        signal=tokio::signal::ctrl_c()=>{signal?; anyhow::bail!("cancelled")}
    }
}

async fn run(args: Args) -> Result<()> {
    if let Some(action) = args.command {
        match action {
            Action::Serve { port } => {
                let effective = match port {
                    Some(p) => p,
                    None => yoink_server::env_port()?
                        .or(yoink_server::configured_port()?)
                        .unwrap_or(7890),
                };
                yoink_server::serve(effective).await?
            }
            Action::Config { init } => {
                let path = queue::home()?.join("config.toml");
                if init {
                    std::fs::create_dir_all(queue::home()?)?;
                    use std::io::Write;
                    std::fs::File::create_new(&path)?
                        .write_all(toml::to_string_pretty(&Config::default())?.as_bytes())?;
                }
                eprintln!("{}", path.display());
                print!("{}", toml::to_string_pretty(&Config::load()?)?);
            }
            Action::History { json } => Queue::open()?.list(true, json)?,
            Action::Tasks(task) => {
                let q = Queue::open()?;
                match task {
                    Tasks::List { json } => q.list(false, json)?,
                    Tasks::Pause { id } => q.change(id, "paused")?,
                    Tasks::Cancel { id } => q.change(id, "cancelled")?,
                    Tasks::Run { jobs, json } => {
                        let registry = Registry::load()?;
                        let limit = concurrency(jobs, &Config::load()?)?;
                        let runner = q.runner()?;
                        let ids = q.pending()?.into_iter().enumerate().collect();
                        execute(&registry, &runner, ids, limit, json).await?;
                    }
                    Tasks::Resume { id, json } => {
                        let registry = Registry::load()?;
                        let runner = q.runner()?;
                        q.change(id, "queued")?;
                        execute(&registry, &runner, vec![(0, id)], 1, json).await?;
                    }
                }
            }
            Action::Plugin(PluginAction::List { json }) => {
                let registry = Registry::load()?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&registry.details())?);
                } else {
                    for id in registry.list() {
                        println!("{id}")
                    }
                }
            }
            Action::Plugin(PluginAction::Info { id, json }) => {
                let info = Registry::load()?
                    .detail(&id)
                    .ok_or_else(|| anyhow::anyhow!("unknown plugin: {id}"))?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&info)?);
                } else {
                    println!("id: {}", info.id);
                    println!("kind: {} ({})", info.kind, info.source);
                    println!("priority: {}", info.priority);
                    if !info.domains.is_empty() {
                        println!("domains: {}", info.domains.join(", "));
                    }
                    if let Some(dir) = info.dir {
                        println!("dir: {}", dir.display());
                    }
                }
            }
            Action::Plugin(PluginAction::Resolve { url }) => {
                println!("{}", Registry::load()?.route(&url, None)?)
            }
            Action::Plugin(PluginAction::Install { path, json }) => {
                let info = yoink_plugin::install(&path)?;
                if json {
                    println!("{}", serde_json::to_string_pretty(&info)?);
                } else {
                    println!(
                        "installed {} ({})",
                        info.id,
                        info.dir
                            .as_deref()
                            .map_or_else(String::new, |p| p.display().to_string())
                    );
                }
            }
            Action::Plugin(PluginAction::Remove { id }) => {
                let dir = yoink_plugin::remove(&id)?;
                println!("removed {id} (files kept at {})", dir.display());
            }
            Action::Deps(DepsAction::Install { names }) => tools::install(&names, false).await?,
            Action::Deps(DepsAction::Update { names }) => tools::install(&names, true).await?,
            Action::Doctor | Action::Deps(DepsAction::List) => {
                Downloader::new()?;
                println!("HTTP(S) client: ready");
                for name in tools::TOOLS {
                    println!(
                        "{name}: {}",
                        tools::find(name)
                            .map_or_else(|| "not found".to_owned(), |p| p.display().to_string())
                    );
                }
            }
        }
        return Ok(());
    }
    let registry = Registry::load()?;
    let urls = if let Some(path) = &args.input {
        std::fs::read_to_string(path)?
            .lines()
            .map(str::trim)
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
            .map(String::from)
            .collect()
    } else {
        args.url.iter().cloned().collect::<Vec<_>>()
    };
    ensure!(!urls.is_empty(), "no URLs supplied");
    let config = Config::load()?;
    let accounts = yoink_engine::accounts::AccountStore::load().unwrap_or_default();
    let limit = concurrency(args.jobs, &config)?;
    let directory = std::path::absolute(args.output.unwrap_or(config.directory))?;
    let quality = args.quality.unwrap_or(config.quality);
    let rate_limit = args
        .rate_limit_kbps
        .or(config.rate_limit_kbps)
        .filter(|&v| v > 0)
        .map(|kbps| kbps.saturating_mul(1024));
    let jobs: Vec<_> = urls
        .into_iter()
        .map(|url| {
            let platform_auth = accounts.auth_for_url(&url).or_else(|| {
                registry
                    .route(&url, args.plugin.as_deref())
                    .ok()
                    .and_then(|id| accounts.auth_for_platform(id))
            });
            Job {
                request: DownloadRequest {
                    url,
                    directory: directory.clone(),
                    sha256: args.sha256.clone(),
                    retries: args.retries.unwrap_or(config.retries),
                    proxy: config.proxy.clone(),
                    video_cookies: config.video_cookies.clone(),
                    gallery_config: config.gallery_config.clone(),
                    platform_auth,
                    rate_limit,
                    output_template: config.output_template.clone(),
                    audio_only: args.audio_only,
                    subtitles: args.subtitles,
                    thumbnail: args.thumbnail,
                },
                quality: quality.clone(),
                plugin: args.plugin.clone(),
            }
        })
        .collect();
    if args.info {
        let client = Downloader::new()?;
        let mut failed = 0;
        for (index, job) in jobs.iter().enumerate() {
            let result = process(&registry, &client, job, true, |_| {}).await;
            failed += report(index, None, result, args.json);
        }
        ensure!(failed == 0, "{failed} failed");
        return Ok(());
    }
    let mut invalid = 0;
    let mut valid = Vec::new();
    let mut indices = Vec::new();
    for (index, mut job) in jobs.into_iter().enumerate() {
        match registry.route(&job.request.url, job.plugin.as_deref()) {
            Ok(id) => {
                job.plugin = Some(id.to_owned());
                valid.push(job);
                indices.push(index);
            }
            Err(err) => invalid += report(index, None, Err(err), args.json),
        }
    }
    ensure!(!valid.is_empty(), "no valid download requests");
    let q = Queue::open()?;
    if args.enqueue {
        for (index, id) in indices.into_iter().zip(q.add(&valid)?) {
            if args.json {
                println!("{}", json!({"id":id,"index":index,"state":"queued"}))
            } else {
                println!("#{id} queued")
            }
        }
        ensure!(invalid == 0, "{invalid} invalid requests");
        return Ok(());
    }
    let runner = q.runner()?;
    let ids = indices.into_iter().zip(q.add(&valid)?).collect();
    execute(&registry, &runner, ids, limit, args.json).await?;
    ensure!(invalid == 0, "{invalid} invalid requests");
    Ok(())
}

fn concurrency(jobs: Option<usize>, config: &Config) -> Result<usize> {
    let n = jobs.unwrap_or(config.concurrency);
    ensure!((1..=32).contains(&n), "concurrency must be 1-32");
    Ok(n)
}

fn report(index: usize, id: Option<i64>, result: Result<Value>, json: bool) -> usize {
    match result {
        Ok(value) => {
            if json {
                println!("{value}")
            } else if let Some(path) = value["path"].as_str() {
                println!(
                    "{} ({} bytes)\nSHA-256 {}",
                    path,
                    value["bytes"],
                    value["sha256"].as_str().unwrap_or_default()
                )
            } else {
                println!("{value:#}")
            }
            0
        }
        Err(e) => {
            if json {
                println!("{}", json!({"index":index,"id":id,"error":e.to_string()}))
            } else {
                eprintln!("Item {}: {e:#}", index + 1)
            }
            1
        }
    }
}

async fn execute(
    registry: &Registry,
    runner: &Runner<'_>,
    ids: Vec<(usize, i64)>,
    limit: usize,
    json: bool,
) -> Result<()> {
    let scheduler = &Scheduler::new(runner)?;
    let bars = &MultiProgress::new();
    let batch = ids.len() > 1 || limit > 1 || ids.first().is_some_and(|(index, _)| *index != 0);
    let mut tasks = stream::iter(ids)
        .map(|(index, id)| async move {
            let bar = if json {
                ProgressBar::hidden()
            } else {
                bars.add(ProgressBar::new_spinner())
            };
            let result = scheduler
                .run(registry, id, |event| match event {
                    YoinkEvent::Running => {
                        if !json {
                            let _ = bars.println(format!("#{id} started"));
                        }
                    }
                    YoinkEvent::Started(total) => {
                        let template = if let Some(n) = total {
                            bar.set_length(n);
                            "{wide_bar} {bytes}/{total_bytes} {bytes_per_sec} ETA {eta}"
                        } else {
                            "{spinner} {bytes} {bytes_per_sec}"
                        };
                        bar.set_style(ProgressStyle::with_template(template).unwrap());
                        bar.reset();
                    }
                    YoinkEvent::Progress(n) => bar.set_position(n),
                    YoinkEvent::Retrying(n) => bar.println(format!("Retry {n}")),
                })
                .await;
            bar.finish_and_clear();
            let mut result = match result {
                Ok(None) => return Ok::<_, anyhow::Error>(0),
                Ok(Some(v)) => Ok(v),
                Err(e) => Err(e),
            };
            if json
                && batch
                && let Ok(value) = &mut result
            {
                value["index"] = json!(index);
                value["task_id"] = json!(id);
            }
            Ok(report(index, Some(id), result, json))
        })
        .buffer_unordered(limit);
    let mut failed = 0;
    while let Some(count) = tasks.next().await {
        failed += count?;
    }
    ensure!(failed == 0, "{failed} unsuccessful");
    Ok(())
}
