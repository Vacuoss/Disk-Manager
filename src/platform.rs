use crate::engine::Result;
use sha2::{Digest, Sha256};
use std::{io::Read, path::Path, process::Command, time::Duration};
pub type Drive = (String, u64, u64);
pub fn drives() -> Vec<Drive> {
    #[cfg(windows)]
    let paths = (b'A'..=b'Z').map(|x| format!("{}:/", x as char));
    #[cfg(not(windows))]
    let paths = ["/".to_owned()].into_iter();
    paths
        .filter_map(|p| {
            let total = fs2::total_space(&p).ok()?;
            let free = fs2::free_space(&p).ok()?;
            Some((p, total, free))
        })
        .collect()
}
pub fn reveal(path: &str, dir: bool) {
    #[cfg(windows)]
    {
        let p = path.replace('/', "\\");
        let _ = Command::new("explorer.exe")
            .arg(if dir { p } else { format!("/select,{p}") })
            .spawn();
    }
    #[cfg(not(windows))]
    {
        let p = Path::new(path);
        let _ = Command::new("xdg-open")
            .arg(if dir { p } else { p.parent().unwrap_or(p) })
            .spawn();
    }
}
pub fn browse() -> Option<String> {
    #[cfg(windows)]
    {
        rfd::FileDialog::new()
            .pick_folder()
            .map(|p| p.to_string_lossy().into_owned())
    }
    #[cfg(not(windows))]
    {
        let r = Command::new("zenity")
            .args(["--file-selection", "--directory"])
            .output()
            .ok()?;
        r.status
            .success()
            .then(|| String::from_utf8_lossy(&r.stdout).trim().to_owned())
    }
}
pub struct Update {
    pub version: String,
    pub notes: String,
    url: String,
    digest: String,
}
fn fetch(url: &str) -> Result<ureq::Response> {
    Ok(ureq::AgentBuilder::new()
        .https_only(true)
        .timeout(Duration::from_secs(60))
        .build()
        .get(url)
        .call()?)
}
pub fn check() -> Result<Option<Update>> {
    let data: serde_json::Value = serde_json::from_reader(
        fetch("https://raw.githubusercontent.com/Vacuoss/Disk-Manager/main/latest.json")?
            .into_reader()
            .take(65536),
    )?;
    let version = data["version"]
        .as_str()
        .ok_or("missing version")?
        .trim_start_matches('v');
    let parse = |s: &str| {
        s.split('.')
            .map(str::parse::<u32>)
            .collect::<std::result::Result<Vec<_>, _>>()
    };
    if parse(version)? <= parse(env!("CARGO_PKG_VERSION"))? {
        return Ok(None);
    }
    let digest = data["sha256"].as_str().unwrap_or_default().to_lowercase();
    let url = data["download_url"].as_str().unwrap_or_default();
    if digest.len() != 64
        || !digest.bytes().all(|x| x.is_ascii_hexdigit())
        || !url.starts_with("https://")
    {
        return Err("Invalid manifest".into());
    }
    Ok(Some(Update {
        version: version.into(),
        notes: data["notes"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(5000)
            .collect(),
        url: url.into(),
        digest,
    }))
}
pub fn download(u: Update, dest: &Path) -> Result<()> {
    use std::io::Write;
    let mut stream = fetch(&u.url)?.into_reader();
    let mut file = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dest)?;
    let result = (|| -> Result<()> {
        let mut hash = Sha256::new();
        let mut buf = [0; 65536];
        let mut len = 0;
        loop {
            let n = stream.read(&mut buf)?;
            if n == 0 {
                break;
            }
            len += n;
            if len > 1024 * 1024 * 1024 {
                return Err("File too large".into());
            }
            file.write_all(&buf[..n])?;
            hash.update(&buf[..n])
        }
        file.sync_all()?;
        if format!("{:x}", hash.finalize()) != u.digest {
            return Err("SHA-256 mismatch".into());
        }
        Ok(())
    })();
    drop(file);
    if result.is_err() {
        let _ = std::fs::remove_file(dest);
    }
    result
}
pub fn install(u: Update) -> Result<()> {
    #[cfg(windows)]
    {
        let exe = std::env::current_exe()?;
        let tmp = std::env::temp_dir().join(format!(
            "DiskManager-{}-{}.tmp",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_nanos()
        ));
        download(u, &tmp)?;
        let replaced = self_replace::self_replace(&tmp);
        let _ = std::fs::remove_file(tmp);
        replaced?;
        Command::new(exe).spawn()?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        download(u, &crate::engine::db_path().with_file_name("update.bin"))
    }
}
