use std::{io::{Read, Write}, path::PathBuf, sync::mpsc::{self, Receiver}, time::Duration};
use reqwest::blocking::Client;
use semver::Version;
use serde::Deserialize;
use sha2::{Digest, Sha256};

const REPO: &str = "orbitzxofc123/rust-notepad";
const ASSET: &str = "Notepad-Setup.exe";
const MAX_SIZE: u64 = 200 * 1024 * 1024;

#[derive(Deserialize)]
struct Release { tag_name: String, draft: bool, prerelease: bool, assets: Vec<Asset> }
#[derive(Deserialize)]
struct Asset { name: String, browser_download_url: String, digest: Option<String>, size: u64 }
#[derive(Clone)]
pub struct Update { pub version: String, url: String, digest: String, size: u64 }

fn client() -> Result<Client, String> {
    Client::builder().user_agent("Rust-Notepad-Updater")
        .https_only(true).timeout(Duration::from_secs(180))
        .connect_timeout(Duration::from_secs(10)).build().map_err(|e| e.to_string())
}

fn check() -> Result<Option<Update>, String> {
    let response = client()?.get(format!("https://api.github.com/repos/{REPO}/releases/latest"))
        .header("Accept", "application/vnd.github+json").send().map_err(|e| e.to_string())?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Err("No public release found yet. Publish the first release on GitHub.".into());
    }
    let release: Release = response.error_for_status().map_err(|e| e.to_string())?.json().map_err(|e| e.to_string())?;
    if release.draft || release.prerelease { return Ok(None); }
    let version = Version::parse(release.tag_name.trim_start_matches('v')).map_err(|e| e.to_string())?;
    let current = Version::parse(env!("CARGO_PKG_VERSION")).map_err(|e| e.to_string())?;
    if version <= current || !version.pre.is_empty() { return Ok(None); }
    let asset = release.assets.into_iter().find(|a| a.name == ASSET).ok_or("Release has no Windows installer")?;
    let expected_url = format!("https://github.com/{REPO}/releases/download/{}/{ASSET}", release.tag_name);
    if asset.browser_download_url != expected_url || asset.size == 0 || asset.size > MAX_SIZE {
        return Err("Unexpected installer URL or size".into());
    }
    let digest = asset.digest.as_deref().and_then(|s| s.strip_prefix("sha256:")).ok_or("Release has no SHA-256 digest")?;
    if digest.len() != 64 || !digest.bytes().all(|b| b.is_ascii_hexdigit()) { return Err("Invalid release digest".into()); }
    Ok(Some(Update { version: version.to_string(), url: expected_url, digest: digest.to_ascii_lowercase(), size: asset.size }))
}

fn download(update: Update) -> Result<PathBuf, String> {
    let dir = tempfile::Builder::new().prefix("rust-notepad-update-").tempdir().map_err(|e| e.to_string())?;
    let path = dir.path().join(ASSET);
    let mut response = client()?.get(&update.url).send().map_err(|e| e.to_string())?.error_for_status().map_err(|e| e.to_string())?;
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
    let mut hash = Sha256::new();
    let mut total = 0u64;
    let mut buffer = [0u8; 65536];
    loop {
        let n = response.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 { break; }
        total += n as u64;
        if total > update.size || total > MAX_SIZE { return Err("Installer exceeds expected size".into()); }
        hash.update(&buffer[..n]);
        file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
    }
    if total != update.size || format!("{:x}", hash.finalize()) != update.digest {
        return Err("Installer verification failed. Nothing was installed.".into());
    }
    file.sync_all().map_err(|e| e.to_string())?;
    drop(file);
    let _ = dir.keep();
    Ok(path)
}

pub enum Event { Checked(Result<Option<Update>, String>), Downloaded(Result<PathBuf, String>) }
fn worker(ctx: &eframe::egui::Context, f: impl FnOnce() -> Event + Send + 'static) -> Receiver<Event> {
    let (tx, rx) = mpsc::channel();
    let ctx = ctx.clone();
    std::thread::spawn(move || { let _ = tx.send(f()); ctx.request_repaint(); });
    rx
}
pub fn check_async(ctx: &eframe::egui::Context) -> Receiver<Event> { worker(ctx, || Event::Checked(check())) }
pub fn download_async(ctx: &eframe::egui::Context, update: Update) -> Receiver<Event> { worker(ctx, || Event::Downloaded(download(update))) }
