pub use crate::config::{Config, home};
use anyhow::{Context, Result, ensure};
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::Duration};
use yoink_core::DownloadRequest;

#[derive(Serialize, Deserialize)]
pub struct Job {
    pub request: DownloadRequest,
    pub quality: String,
    pub plugin: Option<String>,
}

pub struct Queue {
    db: Connection,
    dir: PathBuf,
}
pub struct Runner<'a> {
    queue: &'a Queue,
    _lock: fs::File,
}
impl Drop for Runner<'_> {
    fn drop(&mut self) {
        let _ = self.queue.recover();
    }
}

impl Queue {
    pub fn open() -> Result<Self> {
        Self::open_at(home()?)
    }
    fn open_at(dir: PathBuf) -> Result<Self> {
        fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(false)
                .mode(0o600)
                .open(dir.join("tasks.sqlite3"))?;
        }
        let db = Connection::open(dir.join("tasks.sqlite3"))?;
        db.busy_timeout(Duration::from_secs(5))?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS tasks(
            id INTEGER PRIMARY KEY AUTOINCREMENT, state TEXT NOT NULL DEFAULT 'queued',
            host TEXT NOT NULL, job TEXT, result TEXT, updated INTEGER DEFAULT(unixepoch())
        ); CREATE INDEX IF NOT EXISTS by_state ON tasks(state,id);",
        )?;
        Ok(Self { db, dir })
    }
    fn recover(&self) -> Result<()> {
        self.db.execute(
            "UPDATE tasks SET state='queued',updated=unixepoch() WHERE state='running'",
            [],
        )?;
        Ok(())
    }
    pub fn runner(&self) -> Result<Runner<'_>> {
        let lock = fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.dir.join("runner.lock"))?;
        lock.try_lock()
            .context("another runner is active; use --enqueue and run tasks later")?;
        self.recover()?;
        Ok(Runner {
            queue: self,
            _lock: lock,
        })
    }
    pub fn add(&self, jobs: &[Job]) -> Result<Vec<i64>> {
        let tx = self.db.unchecked_transaction()?;
        let mut ids = Vec::new();
        for job in jobs {
            let parsed = url::Url::parse(&job.request.url)?;
            ensure!(
                matches!(parsed.scheme(), "http" | "https")
                    && parsed.username().is_empty()
                    && parsed.password().is_none(),
                "expected HTTP(S) URL without credentials"
            );
            let host = parsed.host_str().context("missing host")?;
            tx.execute(
                "INSERT INTO tasks(host,job) VALUES (?,?)",
                params![host, serde_json::to_string(job)?],
            )?;
            ids.push(tx.last_insert_rowid());
        }
        tx.commit()?;
        Ok(ids)
    }
    pub fn pending(&self) -> Result<Vec<i64>> {
        self.pending_limit(-1)
    }
    pub fn pending_limit(&self, limit: i64) -> Result<Vec<i64>> {
        let mut q = self
            .db
            .prepare("SELECT id FROM tasks WHERE state='queued' ORDER BY id LIMIT ?")?;
        Ok(q.query_map([limit], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?)
    }
    pub fn records(&self, id: Option<i64>, before: Option<i64>) -> Result<Vec<serde_json::Value>> {
        let mut stmt = self.db.prepare(
            "SELECT id,state,host,datetime(updated,'unixepoch'),result FROM tasks
             WHERE (?1 IS NULL OR id=?1) AND id<COALESCE(?2,9223372036854775807)
             ORDER BY id DESC LIMIT 100",
        )?;
        let mut rows = stmt.query(params![id, before])?;
        let mut items = Vec::new();
        while let Some(row) = rows.next()? {
            let result: Option<String> = row.get(4)?;
            items.push(serde_json::json!({
                "id":row.get::<_,i64>(0)?,"state":row.get::<_,String>(1)?,
                "host":row.get::<_,String>(2)?,"updated_utc":row.get::<_,String>(3)?,
                "result":result.as_deref().map(serde_json::from_str::<serde_json::Value>).transpose()?
            }));
        }
        Ok(items)
    }
    pub fn change(&self, id: i64, state: &str) -> Result<()> {
        let allowed = match state {
            "paused" => "state IN ('queued','running')",
            "cancelled" => "state IN ('queued','running','paused','failed')",
            "queued" => "state IN ('paused','failed')",
            _ => anyhow::bail!("invalid transition"),
        };
        let sql = format!(
            "UPDATE tasks SET state=?1,updated=unixepoch(),job=CASE WHEN ?1='cancelled' THEN NULL ELSE job END WHERE id=?2 AND {allowed}"
        );
        ensure!(
            self.db.execute(&sql, params![state, id])? == 1,
            "task {id} missing or invalid transition to {state}"
        );
        Ok(())
    }
    pub fn delete_record(&self, id: i64) -> Result<()> {
        let changed = self.db.execute(
            "DELETE FROM tasks WHERE id=?1 AND state IN ('completed','cancelled','failed')",
            [id],
        )?;
        ensure!(
            changed == 1,
            "task {id} missing or still active (cancel it before deleting)"
        );
        Ok(())
    }
    pub fn clear_history(&self) -> Result<usize> {
        Ok(self.db.execute(
            "DELETE FROM tasks WHERE state IN ('completed','cancelled','failed')",
            [],
        )?)
    }
    pub fn artifact_paths(&self, id: i64) -> Result<Vec<PathBuf>> {
        let raw: Option<String> = self
            .db
            .query_row(
                "SELECT result FROM tasks WHERE id=?1 AND state='completed'",
                [id],
                |r| r.get(0),
            )
            .optional()?
            .flatten();
        let Some(text) = raw else {
            return Ok(Vec::new());
        };
        let value: serde_json::Value = serde_json::from_str(&text)?;
        if let Some(p) = value["path"].as_str() {
            return Ok(vec![PathBuf::from(p)]);
        }
        let files = value["result"]["files"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(PathBuf::from))
            .collect();
        Ok(files)
    }
    pub fn artifact_path(&self, id: i64) -> Result<Option<PathBuf>> {
        Ok(self.artifact_paths(id)?.into_iter().next())
    }
    pub fn list(&self, history: bool, json: bool) -> Result<()> {
        let mut q=self.db.prepare("SELECT id,state,host,datetime(updated,'unixepoch'),result FROM tasks WHERE (state IN ('completed','cancelled','failed'))=? ORDER BY id DESC")?;
        let mut rows = q.query([history])?;
        while let Some(row) = rows.next()? {
            let (id, state, host, updated, result): (i64, String, String, String, Option<String>) = (
                row.get(0)?,
                row.get(1)?,
                row.get(2)?,
                row.get(3)?,
                row.get(4)?,
            );
            if json {
                println!(
                    "{}",
                    serde_json::json!({"id":id,"state":state,"host":host,"updated_utc":updated,"result":result.as_deref().map(serde_json::from_str::<serde_json::Value>).transpose()?})
                )
            } else {
                println!(
                    "#{id} {state:10} {updated} UTC  {host} {}",
                    result.unwrap_or_default()
                )
            }
        }
        Ok(())
    }
}

impl Runner<'_> {
    pub fn claim(&self, id: i64) -> Result<Option<Job>> {
        let db = &self.queue.db;
        let job: Option<String> = db
            .query_row(
                "UPDATE tasks SET state='running',updated=unixepoch()
             WHERE id=? AND state='queued' RETURNING COALESCE(job,'')",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(data) = job else { return Ok(None) };
        match serde_json::from_str(&data) {
            Ok(job) => Ok(Some(job)),
            Err(e) => {
                self.finish(id, None)?;
                Err(e).with_context(|| format!("invalid stored request for task {id}"))
            }
        }
    }
    pub fn state(&self, id: i64) -> Result<String> {
        Ok(self
            .queue
            .db
            .query_row("SELECT state FROM tasks WHERE id=?", [id], |r| r.get(0))?)
    }
    pub fn finish(&self, id: i64, value: Option<&serde_json::Value>) -> Result<()> {
        let state = if value.is_some() {
            "completed"
        } else {
            "failed"
        };
        let changed = self.queue.db.execute(
            "UPDATE tasks SET state=?1, updated=unixepoch(), result=?2,
             job=CASE WHEN ?1='completed' THEN NULL ELSE job END
             WHERE id=?3 AND state='running'",
            params![state, value.map(ToString::to_string), id],
        )?;
        if changed == 0 && value.is_some() {
            anyhow::bail!(
                "task {id} was {} during completion; check output before retrying",
                self.state(id)?
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn late_success_does_not_undo_a_control_command() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let q = Queue::open_at(dir.path().to_owned())?;
        let runner = q.runner()?;
        for state in ["paused", "cancelled"] {
            q.db.execute(
                "INSERT INTO tasks(state,host) VALUES ('running','example.org')",
                [],
            )?;
            let id = q.db.last_insert_rowid();
            q.change(id, state)?;
            assert!(
                runner
                    .finish(id, Some(&serde_json::json!({"bytes":2})))
                    .is_err()
            );
            assert_eq!(runner.state(id)?, state);
        }
        Ok(())
    }

    #[test]
    fn history_deletion_and_artifact_lookup_respect_task_states() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let q = Queue::open_at(dir.path().to_owned())?;
        q.db.execute(
            "INSERT INTO tasks(state,host,result) VALUES ('queued','a.example',NULL)",
            [],
        )?;
        let active_id = q.db.last_insert_rowid();
        q.db.execute(
            "INSERT INTO tasks(state,host,result) VALUES ('completed','b.example','{\"path\":\"/tmp/direct.bin\"}')",
            [],
        )?;
        let direct_id = q.db.last_insert_rowid();
        q.db.execute(
            "INSERT INTO tasks(state,host,result) VALUES ('completed','c.example','{\"result\":{\"files\":[\"/tmp/video.mp4\"]}}')",
            [],
        )?;
        let plugin_id = q.db.last_insert_rowid();
        q.db.execute(
            "INSERT INTO tasks(state,host,result) VALUES ('failed','d.example',NULL)",
            [],
        )?;
        let failed_id = q.db.last_insert_rowid();

        assert_eq!(q.artifact_path(active_id)?, None);
        assert_eq!(
            q.artifact_path(direct_id)?,
            Some(PathBuf::from("/tmp/direct.bin"))
        );
        assert_eq!(
            q.artifact_path(plugin_id)?,
            Some(PathBuf::from("/tmp/video.mp4"))
        );
        assert!(q.delete_record(active_id).is_err());

        q.delete_record(failed_id)?;
        assert_eq!(q.clear_history()?, 2);
        assert_eq!(q.records(None, None)?.len(), 1);
        Ok(())
    }
}
