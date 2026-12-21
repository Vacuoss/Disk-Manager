use crate::engine::db_path;
use notify::{EventKind, RecursiveMode, Watcher};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering::Relaxed},
        mpsc::*,
        Arc,
    },
    thread,
    time::{Duration, Instant},
};

fn internal(path: &Path, db: &Path) -> bool {
    let key = |p: &Path| {
        p.to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches("//?/")
            .to_lowercase()
    };
    let p = key(path);
    let d = key(db);
    p == d
        || p == key(&db.with_extension("scan.lock"))
        || ["-shm", "-wal", "-journal"]
            .iter()
            .any(|suffix| p.strip_prefix(&d) == Some(*suffix))
}
pub struct Monitor {
    pub root: PathBuf,
    dirty: Arc<AtomicBool>,
    _stop: Sender<()>,
    errors: Receiver<String>,
}
impl Monitor {
    pub fn start(root: PathBuf) -> Self {
        let (stop, rx) = channel();
        let (err, errors) = channel();
        let dirty = Arc::new(AtomicBool::new(false));
        let changed = dirty.clone();
        let dir = root.clone();
        thread::spawn(move || {
            let db = db_path();
            let failure = err.clone();
            let create =
                notify::recommended_watcher(move |ev: notify::Result<notify::Event>| match ev {
                    Ok(e)
                        if !matches!(e.kind, EventKind::Access(_))
                            && (e.paths.is_empty()
                                || e.paths.iter().any(|p| !internal(p, &db))) =>
                    {
                        changed.store(true, Relaxed)
                    }
                    Err(e) => {
                        let _ = failure.send(e.to_string());
                    }
                    _ => {}
                });
            match create.and_then(|mut w| {
                w.watch(&dir, RecursiveMode::Recursive)?;
                Ok(w)
            }) {
                Ok(_watcher) => {
                    let _ = rx.recv();
                }
                Err(e) => {
                    let _ = err.send(e.to_string());
                }
            }
        });
        Self {
            root,
            dirty,
            _stop: stop,
            errors,
        }
    }
    pub fn error(&self) -> Option<String> {
        self.errors.try_recv().ok()
    }
    pub fn clear(&self) {
        self.dirty.store(false, Relaxed)
    }
    pub fn due(&self, last: Instant) -> bool {
        last.elapsed() >= Duration::from_secs(30) && self.dirty.swap(false, Relaxed)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignore_sqlite() {
        let db = Path::new("C:/App/index-rust.sqlite3");
        for name in [
            "index-rust.sqlite3",
            "index-rust.sqlite3-wal",
            "index-rust.sqlite3-shm",
            "index-rust.scan.lock",
        ] {
            assert!(internal(&Path::new("c:/app").join(name), db))
        }
        assert!(!internal(Path::new("D:/docs/index-rust.sqlite3"), db));
    }
    #[test]
    fn real_changes_coalesce() {
        let root = std::env::temp_dir().join(format!("dm-watch-{}", std::process::id()));
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let m = Monitor::start(root.clone());
        let now = Instant::now();
        while !m.dirty.load(Relaxed) && now.elapsed() < Duration::from_secs(5) {
            std::fs::write(root.join("sub/test"), b"data").unwrap();
            thread::sleep(Duration::from_millis(40));
        }
        assert!(m.error().is_none());
        assert!(!m.due(Instant::now()));
        assert!(m.due(Instant::now() - Duration::from_secs(31)));
        drop(m);
        let _ = std::fs::remove_dir_all(root);
    }
}
