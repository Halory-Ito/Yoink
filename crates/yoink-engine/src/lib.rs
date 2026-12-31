pub mod accounts;
pub mod config;
pub mod queue;
use anyhow::{Result, ensure};
use queue::{Job, Runner};
use serde_json::Value;
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc};
use tokio::sync::Mutex;
use yoink_core::YoinkEvent;
use yoink_download::Downloader;
use yoink_plugin::Registry;

type Locks = HashMap<(String, PathBuf), Rc<Mutex<()>>>;
pub struct Scheduler<'a> {
    runner: &'a Runner<'a>,
    client: Downloader,
    locks: RefCell<Locks>,
}
impl<'a> Scheduler<'a> {
    pub fn new(runner: &'a Runner<'a>) -> Result<Self> {
        Ok(Self {
            runner,
            client: Downloader::new()?,
            locks: RefCell::default(),
        })
    }
    pub async fn run(
        &self,
        registry: &Registry,
        id: i64,
        mut emit: impl FnMut(YoinkEvent),
    ) -> Result<Option<Value>> {
        let runner = self.runner;
        let locks = &self.locks;
        let Some(job) = runner.claim(id)? else {
            return Ok(None);
        };
        emit(YoinkEvent::Running);
        let key = (job.request.url.clone(), job.request.directory.clone());
        let lock = locks
            .borrow_mut()
            .entry(key.clone())
            .or_insert_with(|| std::rc::Rc::new(tokio::sync::Mutex::new(())))
            .clone();
        let result = {
            let work = async {
                let _guard = lock.lock().await;
                let state = runner.state(id)?;
                ensure!(state == "running", "#{id} {state}");
                process(registry, &self.client, &job, false, emit).await
            };
            tokio::pin!(work);
            loop {
                tokio::select! {
                    result=&mut work=>break result,
                    _=tokio::time::sleep(std::time::Duration::from_millis(200))=>{
                        let state=runner.state(id)?;
                        if state!="running"{break Err(anyhow::anyhow!("#{id} {state}"))}
                    }
                }
            }
        };
        // Only the map and this task still hold the lock when no waiter remains.
        if std::rc::Rc::strong_count(&lock) == 2 {
            locks.borrow_mut().remove(&key);
        }

        runner.finish(id, result.as_ref().ok())?;
        result.map(Some)
    }
}
pub async fn process(
    registry: &Registry,
    client: &Downloader,
    job: &Job,
    info: bool,
    emit: impl FnMut(YoinkEvent),
) -> Result<Value> {
    let req = &job.request;
    let id = registry.route(&req.url, job.plugin.as_deref())?;
    if id != "http" {
        return registry.run(id, req, info, &job.quality, emit).await;
    }
    ensure!(
        matches!(job.quality.as_str(), "best" | "original"),
        "HTTP only supports original quality"
    );
    let owned_client;
    let active = if req.proxy.is_some() {
        owned_client = Downloader::with_proxy(req.proxy.as_deref())?;
        &owned_client
    } else {
        client
    };
    if info {
        return Ok(serde_json::to_value(active.inspect(req).await?)?);
    }
    Ok(serde_json::to_value(active.download(req, emit).await?)?)
}
