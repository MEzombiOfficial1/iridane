use crate::device::Outcome;
use crate::http;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::PathBuf;

const RELEASE: &str = "/repos/MEzombiOfficial1/iridane/releases/latest";
const FILE: &str = "iridane-setup.exe";

#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub version: String,
    path: String,
    size: usize,
    digest: String,
}

fn number(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim_start_matches('v').split('.').map(|p| p.parse().ok());
    Some([parts.next()??, parts.next()??, parts.next()??])
}

fn choose(release: &Value, current: &str) -> Option<Update> {
    let version = release["tag_name"].as_str()?.trim_start_matches('v').to_string();
    if number(&version)? <= number(current)? {
        return None;
    }
    let asset = release["assets"].as_array()?.iter().find(|a| a["name"] == FILE)?;
    Some(Update {
        version,
        path: asset["browser_download_url"].as_str()?.strip_prefix("https://github.com")?.to_string(),
        size: asset["size"].as_u64()? as usize,
        digest: asset["digest"].as_str()?.strip_prefix("sha256:")?.to_lowercase(),
    })
}

pub fn supported() -> bool {
    #[cfg(feature = "demo")]
    if std::env::var_os("IRIDANE_FEED").is_some() {
        return true;
    }
    std::env::current_exe().is_ok_and(|exe| exe.with_file_name("Uninstall.exe").exists())
}

#[cfg(feature = "demo")]
fn rehearsed(size: usize, mut progress: impl FnMut(usize) -> bool) -> Option<Outcome<Vec<u8>>> {
    let folder = PathBuf::from(std::env::var_os("IRIDANE_FEED")?);
    for step in 1..=50 {
        progress(size * step / 50);
        std::thread::sleep(std::time::Duration::from_millis(40));
    }
    Some(std::fs::read(folder.join(FILE)).map_err(|e| e.to_string()))
}

pub fn check() -> Outcome<Option<Update>> {
    #[cfg(feature = "demo")]
    if let Some(folder) = std::env::var_os("IRIDANE_FEED") {
        let data = std::fs::read(PathBuf::from(folder).join("release.json")).map_err(|e| e.to_string())?;
        return Ok(choose(&serde_json::from_slice(&data).map_err(|e| e.to_string())?, env!("CARGO_PKG_VERSION")));
    }
    let data = http::secure("api.github.com", 443, RELEASE, false, |_| true)?;
    let release = serde_json::from_slice(&data).map_err(|e| e.to_string())?;
    Ok(choose(&release, env!("CARGO_PKG_VERSION")))
}

impl Update {
    fn matches(&self, data: &[u8]) -> bool {
        data.len() == self.size && Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect::<String>() == self.digest
    }

    pub fn download(&self, mut progress: impl FnMut(f32)) -> Outcome<PathBuf> {
        let folder = crate::config::folder().join("update");
        let file = folder.join(FILE);
        if std::fs::read(&file).is_ok_and(|kept| self.matches(&kept)) {
            return Ok(file);
        }
        let step = |have: usize| {
            progress(have as f32 / self.size.max(1) as f32);
            have <= self.size
        };
        #[cfg(feature = "demo")]
        let data = if std::env::var_os("IRIDANE_FEED").is_some() { rehearsed(self.size, step).unwrap()? } else { http::secure("github.com", 443, &self.path, false, step)? };
        #[cfg(not(feature = "demo"))]
        let data = http::secure("github.com", 443, &self.path, false, step)?;
        if !self.matches(&data) {
            return Err("the download did not match its checksum".into());
        }
        let partial = folder.join("iridane-setup.part");
        std::fs::create_dir_all(&folder).and_then(|_| std::fs::write(&partial, data)).and_then(|_| std::fs::rename(&partial, &file)).map_err(|e| e.to_string())?;
        Ok(file)
    }
}

#[test]
fn only_newer_releases_count() {
    let release = |tag: &str| {
        serde_json::json!({"tag_name": tag, "assets": [{"name": FILE, "size": 9, "digest": "sha256:AB", "browser_download_url": "https://github.com/x/y/z.exe"}]})
    };
    assert_eq!(choose(&release("v1.0.0"), "1.0.0"), None);
    assert_eq!(choose(&release("v1.0.9"), "1.1.0"), None);
    let update = choose(&release("v1.10.0"), "1.9.3").unwrap();
    assert_eq!((update.path.as_str(), update.digest.as_str()), ("/x/y/z.exe", "ab"));
    assert_eq!(choose(&serde_json::json!({"tag_name": "nightly"}), "1.0.0"), None);
}
