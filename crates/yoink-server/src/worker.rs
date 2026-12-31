use crate::App;
use anyhow::Result;
use futures_util::{StreamExt, stream::FuturesUnordered};
use serde_json::json;
use std::{collections::HashSet, time::Duration};
use yoink_core::YoinkEvent;
use yoink_engine::{
    Scheduler,
    queue::{Queue, Runner},
};

pub(crate) async fn run(app: &App, q: &Queue, runner: &Runner<'_>) -> Result<()> {
    let engine = &Scheduler::new(runner)?;
    let mut jobs = FuturesUnordered::new();
    let mut active = HashSet::new();
    let mut tick = tokio::time::interval(Duration::from_millis(200));
    loop {
        tokio::select! {
            _ = tick.tick() => {},
            Some(id) = jobs.next(), if !jobs.is_empty() => {
                active.remove(&id);
                app.notify(id, &runner.state(id)?);
            }
        }
        let concurrency = app.config_snapshot().concurrency;
        if jobs.len() >= concurrency {
            continue;
        }
        // A rapid pause/resume may requeue an ID before its old future exits.
        for id in q.pending_limit(concurrency as i64)? {
            if jobs.len() >= concurrency {
                break;
            }
            if !active.insert(id) {
                continue;
            }
            let registry = app.registry_snapshot();
            jobs.push(async move {
                let mut last = None;
                let result = engine
                    .run(&registry, id, |event| {
                        let data = match event {
                            YoinkEvent::Running => json!({"id": id, "state": "running"}),
                            YoinkEvent::Started(total) => {
                                last = None;
                                json!({"id": id, "total": total})
                            }
                            YoinkEvent::Progress(bytes) => {
                                if last.is_some_and(|t: std::time::Instant| {
                                    t.elapsed() < Duration::from_millis(150)
                                }) {
                                    return;
                                }
                                last = Some(std::time::Instant::now());
                                json!({"id": id, "bytes": bytes})
                            }
                            YoinkEvent::Retrying(n) => json!({"id": id, "retry": n}),
                        };
                        let _ = app.events.send(data);
                    })
                    .await;
                if let Err(e) = result {
                    eprintln!("task {id}: {e}");
                }
                id
            });
        }
    }
}
