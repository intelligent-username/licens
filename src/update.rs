use std::fs::{self, OpenOptions};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use axoupdater::AxoUpdater;

const CHECK_INTERVAL: u64 = 24 * 60 * 60;
const FAILURE_INTERVAL: u64 = 60 * 60;
const INSTALL_GUIDANCE: &str = "If installed with Cargo, run cargo install licens --force; if installed with npm, use npm update -g licens; if installed with Homebrew, use brew upgrade licens. Otherwise, use your original installer.";
pub const WORKER_ARG: &str = "--licens-internal-update-check";

fn cache_path() -> Option<PathBuf> {
    Some(
        crate::preferences::config_path()
            .ok()?
            .with_file_name("update-check.json"),
    )
}

fn now() -> Option<u64> {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .map(|v| v.as_secs())
}

fn updater() -> Result<AxoUpdater, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())?;
    let mut updater = AxoUpdater::new_for("licens");
    updater.set_client(client);
    updater
        .load_receipt()
        .map_err(|e| format!("{e} {INSTALL_GUIDANCE}"))?;
    if !updater
        .check_receipt_is_for_this_executable()
        .map_err(|e| e.to_string())?
    {
        return Err(format!(
            "This receipt does not match the current executable. {INSTALL_GUIDANCE}"
        ));
    }
    Ok(updater)
}

pub fn run() -> Result<(), String> {
    eprintln!("Checking for updates...");
    let mut updater = updater()?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("Update failed: {e}"))?;
    runtime.block_on(async {
        let version = updater
            .query_new_version()
            .await
            .map_err(|e| format!("Update failed: {e}"))?;
        if let Some(version) = version {
            eprintln!("Latest licens release: {version}.");
        }
        match updater
            .run()
            .await
            .map_err(|e| format!("Update failed: {e}"))?
        {
            Some(result) => println!("Updated licens to {}.", result.new_version),
            None => println!("licens is already up to date."),
        }
        Ok(())
    })
}

pub fn start_check() {
    let Some(path) = cache_path() else { return };
    let Some(current_time) = now() else { return };
    if let Ok(bytes) = fs::read(&path) {
        if let Ok(cache) = serde_json::from_slice::<serde_json::Value>(&bytes) {
            let interval = if cache["failed"].as_bool() == Some(true) {
                FAILURE_INTERVAL
            } else {
                CHECK_INTERVAL
            };
            let fresh = cache["version"].as_str() == Some(env!("CARGO_PKG_VERSION"))
                && cache["checked"].as_u64().is_some_and(|checked| {
                    current_time
                        .checked_sub(checked)
                        .is_some_and(|age| age < interval)
                });
            if fresh {
                if cache["available"].as_bool() == Some(true) {
                    eprintln!("A licens update is available. Run licens --update to install it.");
                }
                return;
            }
        }
    }
    let Some(parent) = path.parent() else { return };
    if fs::create_dir_all(parent).is_err() {
        return;
    }
    let lock = path.with_extension("lock");
    if fs::metadata(&lock)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|time| time.elapsed().ok())
        .is_some_and(|age| age > Duration::from_secs(CHECK_INTERVAL))
    {
        let _ = fs::remove_file(&lock);
    }
    if OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock)
        .is_err()
    {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        let _ = fs::remove_file(lock);
        return;
    };
    let mut command = Command::new(exe);
    command
        .arg(WORKER_ARG)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    if command.spawn().is_err() {
        let _ = fs::remove_file(lock);
    }
}

pub fn check_in_background() {
    let Some(path) = cache_path() else { return };
    let lock = path.with_extension("lock");
    let result = updater()
        .and_then(|mut updater| updater.is_update_needed_sync().map_err(|e| e.to_string()));
    if let Some(checked) = now() {
        let cache = serde_json::json!({
            "version": env!("CARGO_PKG_VERSION"),
            "checked": checked,
            "available": result.as_ref().copied().unwrap_or(false),
            "failed": result.is_err(),
        });
        let temporary = path.with_extension(format!("{}.tmp", std::process::id()));
        if fs::write(&temporary, cache.to_string()).is_ok() {
            #[cfg(windows)]
            let _ = fs::remove_file(&path);
            let _ = fs::rename(&temporary, &path);
        }
        let _ = fs::remove_file(temporary);
    }
    let _ = fs::remove_file(lock);
}
