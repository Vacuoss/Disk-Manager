use crate::rules::*;
use rusqlite::{params, Connection};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed},
        mpsc::*,
        Arc,
    },
    thread,
    time::UNIX_EPOCH,
};
pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[derive(Default)]
pub struct Job {
    phase: AtomicU8,
    pub committed: AtomicBool,

    pub count: AtomicU64,
    pub errors: AtomicU64,
    pub gen: AtomicU64,
}
const RUNNING: u8 = 0;
const STOPPED: u8 = 1;
const PUBLISHING: u8 = 2;
impl Job {
    pub fn cancel(&self) -> bool {
        self.phase
            .compare_exchange(RUNNING, STOPPED, Relaxed, Relaxed)
            .is_ok()
    }
    pub fn stopped(&self) -> bool {
        self.phase.load(Relaxed) == STOPPED
    }
    pub fn running(&self) -> bool {
        self.phase.load(Relaxed) == RUNNING
    }
    pub fn publishing(&self) -> bool {
        self.phase.load(Relaxed) == PUBLISHING
    }
    fn publish(&self) -> bool {
        self.phase
            .compare_exchange(RUNNING, PUBLISHING, Relaxed, Relaxed)
            .is_ok()
    }
}
pub struct Row {
    pub path: String,
    pub dir: bool,
    pub size: i64,
    pub modified: i64,
    pub cat: String,
}
enum Change {
    Add(String, bool, i64, i64),
    Size(String, i64),
}
struct Frame {
    dir: fs::ReadDir,
    path: String,
    time: i64,
    total: i64,
    errors: u64,
}
fn timestamp(m: &fs::Metadata) -> i64 {
    m.modified()
        .ok()
        .and_then(|x| x.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |t| t.as_secs() as i64)
}
fn skip(m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.is_dir() && m.file_attributes() & 1024 != 0 {
            return true;
        }
    }
    m.is_symlink()
}
// Iterative postorder keeps one open iterator per level. -1 pending, -2 incomplete.
fn walk(
    root: &Path,
    quick: bool,
    job: &Job,
    mut send: impl FnMut(Change) -> Result<()>,
) -> Result<()> {
    let mut stack = vec![Frame {
        dir: fs::read_dir(root)?,
        path: String::new(),
        time: 0,
        total: 0,
        errors: 0,
    }];
    while let Some(top) = stack.last_mut() {
        if job.stopped() {
            break;
        }
        let Some(entry) = top.dir.next() else {
            let done = stack.pop().unwrap();
            if let Some(parent) = stack.last_mut() {
                parent.total = parent.total.saturating_add(done.total);
                let n = if done.errors == job.errors.load(Relaxed) {
                    done.total
                } else {
                    -2
                };
                send(if quick {
                    Change::Size(done.path, n)
                } else {
                    Change::Add(done.path, true, n, done.time)
                })?;
            }
            continue;
        };
        let Ok((path, m)) = entry.and_then(|e| Ok((e.path(), e.metadata()?))) else {
            job.errors.fetch_add(1, Relaxed);
            continue;
        };
        if skip(&m) {
            continue;
        }
        let Some(raw) = path.to_str() else {
            job.errors.fetch_add(1, Relaxed);
            continue;
        };
        let s = raw.replace('\\', "/");
        let time = timestamp(&m);
        if m.is_dir() {
            if SKIP_DIR_NAMES.contains(&s.rsplit('/').next().unwrap().to_lowercase().as_str()) {
                continue;
            }
            match fs::read_dir(&path) {
                Ok(dir) => {
                    if quick {
                        send(Change::Add(s.clone(), true, -1, time))?
                    }
                    stack.push(Frame {
                        dir,
                        path: s,
                        time,
                        total: 0,
                        errors: job.errors.load(Relaxed),
                    })
                }
                Err(_) => {
                    job.errors.fetch_add(1, Relaxed);
                    send(Change::Add(s, true, -2, time))?
                }
            }
        } else if m.is_file() {
            let n = m.len() as i64;
            top.total = top.total.saturating_add(n);
            send(Change::Add(s, false, n, time))?
        }
    }
    Ok(())
}
pub fn db_path() -> PathBuf {
    std::env::var_os("DISK_MANAGER_RUST_DB")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(
                std::env::var_os("LOCALAPPDATA")
                    .or_else(|| std::env::var_os("HOME"))
                    .unwrap_or_default(),
            )
            .join("DiskManager/index-rust.sqlite3")
        })
}
pub fn init(db: &Path) -> Result<(u64, String, u64, bool)> {
    fs::create_dir_all(db.parent().unwrap())?;
    let c = Connection::open(db)?;
    c.execute_batch("PRAGMA journal_mode=WAL;
 CREATE TABLE IF NOT EXISTS snapshots(id INTEGER PRIMARY KEY AUTOINCREMENT,root TEXT,quick INTEGER DEFAULT 1,done INTEGER DEFAULT 0,errors INTEGER DEFAULT 0);
 CREATE TABLE IF NOT EXISTS items(id INTEGER PRIMARY KEY,g INTEGER,path TEXT,fold TEXT,name TEXT,dir INTEGER,size INTEGER,mtime INTEGER,cat TEXT);
 CREATE INDEX IF NOT EXISTS by_size ON items(g,size DESC,id);
 CREATE INDEX IF NOT EXISTS by_path ON items(g,path) WHERE dir=1;")?;
    let mut q = c.prepare(
        "SELECT id,root,errors,quick FROM snapshots WHERE done=1 ORDER BY id DESC LIMIT 1",
    )?;
    let row = q
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?
        .next()
        .transpose()?;
    Ok(row.unwrap_or_default())
}
pub fn scan(db: &Path, root: &Path, quick: bool, job: Arc<Job>) -> Result<()> {
    if job.stopped() {
        return Ok(());
    }
    let lock = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(db.with_extension("scan.lock"))?;
    fs2::FileExt::try_lock_exclusive(&lock).map_err(|_| "Another scan is running")?;
    let mut c = Connection::open(db)?;
    c.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA cache_size=-16384;")?;
    c.execute(
        "INSERT INTO snapshots(root,quick) VALUES(?,?)",
        params![root.to_string_lossy(), quick],
    )?;
    let g = c.last_insert_rowid() as u64;
    job.gen.store(g, Relaxed);
    let (tx, rx) = sync_channel(8);
    let path = root.to_owned();
    let j = job.clone();
    let reader = thread::spawn(move || -> Result<()> {
        let mut batch = Vec::with_capacity(1024);
        walk(&path, quick, &j, |ev| {
            batch.push(ev);
            if batch.len() == 1024 {
                tx.send(std::mem::take(&mut batch))
                    .map_err(|_| "writer closed")?
            }
            Ok(())
        })?;
        if !batch.is_empty() {
            tx.send(batch).map_err(|_| "writer closed")?
        }
        Ok(())
    });
    // A blocked filesystem call must not hold the writer or the scan lock.
    loop {
        if job.stopped() {
            return Ok(());
        }
        let batch = match rx.recv_timeout(std::time::Duration::from_millis(25)) {
            Ok(data) => data,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let t = c.transaction()?;
        let mut n = 0;
        {
            let mut add = t.prepare_cached(
                "INSERT INTO items(g,path,fold,name,dir,size,mtime,cat) VALUES(?,?,?,?,?,?,?,?)",
            )?;
            let mut size =
                t.prepare_cached("UPDATE items SET size=? WHERE g=? AND path=? AND dir=1")?;
            for ev in batch {
                if job.stopped() {
                    return Ok(());
                }
                match ev {
                    Change::Add(path, dir, s, m) => {
                        let fold = path.to_lowercase();
                        let name = fold.rsplit('/').next().unwrap();
                        add.execute(params![g, path, fold, name, dir, s, m, classify(&fold)])?;
                        n += 1
                    }
                    Change::Size(p, s) => {
                        size.execute(params![s, g, p])?;
                    }
                }
            }
        }
        t.commit()?;
        job.count.fetch_add(n, Relaxed);
    }
    reader.join().map_err(|_| "Scanner thread failed")??;
    if job.publish() {
        c.execute(
            "UPDATE snapshots SET done=1,errors=? WHERE id=?",
            params![job.errors.load(Relaxed), g],
        )?;
        job.committed.store(true, Relaxed);
    }
    Ok(())
}
// Called after Finish. Only generations at or below this job's ID are eligible.
// Never prune another writer's in-progress snapshot, even after rapid restarts.
pub fn prune(db: &Path, through: u64) -> Result<()> {
    if through == 0 {
        return Ok(());
    }
    let c = Connection::open(db)?;
    let old=c.prepare("SELECT id FROM snapshots WHERE id<=? AND id<>COALESCE((SELECT MAX(id) FROM snapshots WHERE done=1),0)")?
        .query_map([through],|r|r.get::<_,u64>(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
    for id in old {
        while c.execute(
            "DELETE FROM items WHERE id IN (SELECT id FROM items WHERE g=? LIMIT 512)",
            [id],
        )? > 0
        {
            thread::yield_now()
        }
        c.execute("DELETE FROM snapshots WHERE id=?", [id])?;
    }
    Ok(())
}
#[derive(Default, Clone, PartialEq)]
pub struct Query {
    pub g: u64,
    pub search: String,
    pub exclude: String,
    pub sort: usize,
    pub page: usize,
}
pub fn page(db: &Path, q: &Query) -> Result<(usize, Vec<Row>)> {
    let mut c = Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let t = c.transaction()?;
    let mut filter = "g=?".to_owned();
    let mut args = vec![q.g.to_string()];
    if !q.search.trim().is_empty() {
        filter.push_str(" AND instr(fold,?)>0");
        args.push(q.search.trim().replace('\\', "/").to_lowercase())
    }
    for word in q
        .exclude
        .split([',', ';'])
        .map(str::trim)
        .filter(|x| !x.is_empty())
    {
        filter.push_str(" AND instr(fold,?)=0");
        args.push(word.replace('\\', "/").to_lowercase())
    }
    let order = ["size DESC", "mtime DESC", "name", "dir,name", "cat,name"][q.sort];
    let total: usize = t.query_row(
        &format!("SELECT COUNT(*) FROM items WHERE {filter}"),
        rusqlite::params_from_iter(&args),
        |r| r.get(0),
    )?;
    let mut stmt=t.prepare(&format!("SELECT path,dir,size,mtime,cat FROM items WHERE {filter} ORDER BY {order},id LIMIT 250 OFFSET {}",q.page*250))?;
    let rows = stmt
        .query_map(rusqlite::params_from_iter(&args), |r| {
            Ok(Row {
                path: r.get(0)?,
                dir: r.get(1)?,
                size: r.get(2)?,
                modified: r.get(3)?,
                cat: r.get(4)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok((total, rows))
}
#[cfg(test)]
mod tests {
    use super::*;
    struct Sample {
        base: PathBuf,
        root: PathBuf,
        db: PathBuf,
    }
    impl Sample {
        fn new() -> Self {
            let base = std::env::temp_dir().join(format!(
                "dm-test-{}-{}",
                std::process::id(),
                std::thread::current().name().unwrap().replace(':', "_")
            ));
            let root = base.join("root");
            let db = base.join("test.db");
            fs::create_dir_all(root.join("日本語/nested")).unwrap();
            fs::write(root.join("日本語/nested/100%_A.txt"), b"abc").unwrap();
            fs::write(root.join("日本語/b.mp3"), b"12345").unwrap();
            fs::create_dir(root.join("$Recycle.Bin")).unwrap();
            fs::write(root.join("$Recycle.Bin/skipped"), b"skip").unwrap();
            init(&db).unwrap();
            Self { base, root, db }
        }
        fn run(&self, quick: bool) -> Query {
            let j = Arc::new(Job::default());
            scan(&self.db, &self.root, quick, j.clone()).unwrap();
            let (g, _, err, saved_mode) = init(&self.db).unwrap();
            assert_eq!(quick, saved_mode);
            assert_eq!(err, 0);
            assert_eq!(g, j.gen.load(Relaxed));
            Query {
                g,
                ..Default::default()
            }
        }
    }
    impl Drop for Sample {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }
    #[test]
    fn sizes_and_modes() {
        let s = Sample::new();
        for quick in [true, false] {
            let q = s.run(quick);
            let (n, rows) = page(&s.db, &q).unwrap();
            assert_eq!(n, 4);
            assert_eq!(rows[0].size, 8);
            assert_eq!(
                rows.iter()
                    .find(|r| r.path.ends_with("nested"))
                    .unwrap()
                    .size,
                3
            );
            assert!(rows.iter().all(|r| r.size >= 0));
        }
    }
    #[test]
    fn literal_search_and_exclude() {
        let s = Sample::new();
        let mut q = s.run(true);
        q.search = "100%_a".into();
        assert_eq!(page(&s.db, &q).unwrap().0, 1);
        q.search = "日本語".into();
        q.exclude = "nothing;NESTED".into();
        for sort in 0..5 {
            q.sort = sort;
            assert_eq!(page(&s.db, &q).unwrap().0, 2)
        }
    }
    #[test]
    fn cancel_preserves_commit() {
        let s = Sample::new();
        let q = s.run(false);
        let j = Arc::new(Job::default());
        assert!(j.cancel());
        scan(&s.db, &s.root, true, j).unwrap();
        assert_eq!(init(&s.db).unwrap().0, q.g);
        assert_eq!(page(&s.db, &q).unwrap().0, 4)
    }
    #[test]
    fn stop_and_publication_are_exclusive() {
        let j = Job::default();
        assert!(j.cancel());
        assert!(!j.publish());
        let j = Job::default();
        assert!(j.publish());
        assert!(!j.cancel());
    }
    #[test]
    fn stop_during_scan_and_restart() {
        let s = Sample::new();
        let prev = s.run(false);
        for i in 0..12000 {
            fs::write(s.root.join(format!("test{i}")), []).unwrap()
        }
        let job = Arc::new(Job::default());
        let j = job.clone();
        let db = s.db.clone();
        let root = s.root.clone();
        let worker = thread::spawn(move || scan(&db, &root, true, j));
        while job.count.load(Relaxed) == 0 && !worker.is_finished() {
            thread::yield_now()
        }
        assert!(job.cancel());
        worker.join().unwrap().unwrap();
        assert_eq!(init(&s.db).unwrap().0, prev.g);
        let fresh = s.run(false);
        prune(&s.db, job.gen.load(Relaxed)).unwrap();
        assert_eq!(page(&s.db, &fresh).unwrap().0, 12004);
    }
    #[test]
    fn batches_and_pages() {
        let s = Sample::new();
        for i in 0..2100 {
            fs::write(s.root.join(format!("file{i}")), []).unwrap()
        }
        let mut q = s.run(true);
        let (n, rows) = page(&s.db, &q).unwrap();
        assert_eq!((n, rows.len()), (2104, 250));
        q.page = 8;
        assert_eq!(page(&s.db, &q).unwrap().1.len(), 104);
    }
    #[test]
    fn missing_directory_does_not_replace_index() {
        let s = Sample::new();
        let q = s.run(true);
        assert!(scan(
            &s.db,
            &s.base.join("missing"),
            false,
            Arc::new(Job::default())
        )
        .is_err());
        assert_eq!(init(&s.db).unwrap().0, q.g);
    }
    #[test]
    fn classification() {
        for (p, c) in [
            ("c:/windows/temp/a.txt", "system"),
            ("d:/steamapps/common/x/game.exe", "game"),
            ("c:/epic games/launcher/x", "launcher"),
            ("d:/file.mp3", "media"),
        ] {
            assert_eq!(classify(p), c)
        }
    }
    #[cfg(unix)]
    #[test]
    fn cycle_skipped() {
        let s = Sample::new();
        std::os::unix::fs::symlink(&s.root, s.root.join("cycle")).unwrap();
        let q = s.run(false);
        assert_eq!(page(&s.db, &q).unwrap().0, 4)
    }
}
