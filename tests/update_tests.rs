use std::fs;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::json;
use tempfile::TempDir;

struct Fixture {
    root: TempDir,
    binary: PathBuf,
    receipt: PathBuf,
}

impl Fixture {
    fn new(version: &str) -> Self {
        let root = tempfile::tempdir().unwrap();
        let install = root.path().join("install");
        let receipt = root.path().join("receipt");
        fs::create_dir_all(&install).unwrap();
        fs::create_dir_all(&receipt).unwrap();
        fs::create_dir_all(root.path().join("config/licens")).unwrap();
        let binary = install.join(if cfg!(windows) {
            "licens.exe"
        } else {
            "licens"
        });
        fs::copy(env!("CARGO_BIN_EXE_licens"), &binary).unwrap();
        let data = json!({
            "binaries": ["licens"],
            "install_prefix": install,
            "provider": {"source": "cargo-dist", "version": "0.34.0"},
            "source": {"app_name": "licens", "name": "licens", "owner": "owner", "release_type": "github"},
            "version": version
        });
        fs::write(receipt.join("licens-receipt.json"), data.to_string()).unwrap();
        Self {
            root,
            binary,
            receipt,
        }
    }

    fn command(&self, endpoint: &str, args: &[&str]) -> Output {
        Command::new(&self.binary)
            .args(args)
            .current_dir(self.root.path())
            .env("APPDATA", self.root.path().join("config"))
            .env("XDG_CONFIG_HOME", self.root.path().join("config"))
            .env("HOME", self.root.path().join("config"))
            .env("AXOUPDATER_CONFIG_PATH", &self.receipt)
            .env_remove("AXOUPDATER_CONFIG_WORKING_DIR")
            .env_remove("LICENS_INSTALLER_GITHUB_BASE_URL")
            .env("LICENS_INSTALLER_GHE_BASE_URL", endpoint)
            .env("LICENS_TEST_FIXTURE", env!("CARGO_BIN_EXE_licens"))
            .output()
            .unwrap()
    }
}

fn server(version: &str, installer: bool) -> (String, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    listener.set_nonblocking(true).unwrap();
    let endpoint = format!("http://{}/", listener.local_addr().unwrap());
    let download = format!("{endpoint}installer");
    let release = json!({
        "tag_name": format!("v{version}"),
        "name": "test release",
        "url": endpoint,
        "assets": [{
            "url": download,
            "browser_download_url": download,
            "name": if cfg!(windows) { "licens-installer.ps1" } else { "licens-installer.sh" }
        }],
        "prerelease": false
    })
    .to_string();
    let handle = thread::spawn(move || {
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut served = 0;
        let expected = if installer { 2 } else { 1 };
        while served < expected && Instant::now() < deadline {
            match listener.accept() {
                Ok((mut stream, _)) => {
                    let mut request = [0; 4096];
                    let count = stream.read(&mut request).unwrap();
                    let request = String::from_utf8_lossy(&request[..count]);
                    let body = if request.starts_with("GET /installer ") {
                        if cfg!(windows) {
                            "Copy-Item -LiteralPath $env:LICENS_TEST_FIXTURE -Destination (Join-Path $env:LICENS_INSTALL_DIR 'licens.exe') -Force\r\n"
                        } else {
                            "#!/bin/sh\ncp \"$LICENS_TEST_FIXTURE\" \"$LICENS_INSTALL_DIR/licens.new\" && mv \"$LICENS_INSTALL_DIR/licens.new\" \"$LICENS_INSTALL_DIR/licens\"\n"
                        }
                    } else {
                        &release
                    };
                    write!(stream, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\nContent-Type: application/json\r\n\r\n{}", body.len(), body).unwrap();
                    served += 1;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(10))
                }
                Err(error) => panic!("{error}"),
            }
        }
        assert_eq!(served, expected);
    });
    (endpoint, handle)
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

fn exists(path: &Path) -> bool {
    path.is_file()
}

#[test]
fn update_available_is_installed() {
    let fixture = Fixture::new("0.1.0");
    let (endpoint, server) = server("9.0.0", true);
    let result = fixture.command(&endpoint, &["--update"]);
    server.join().unwrap();
    assert!(result.status.success(), "{}", text(&result.stderr));
    assert!(text(&result.stderr).contains("Latest licens release: 9.0.0"));
    assert!(text(&result.stdout).contains("Updated licens to 9.0.0"));
    assert!(exists(&fixture.binary));
    assert!(fixture.command(&endpoint, &["--version"]).status.success());
}

#[test]
fn explicit_update_reports_up_to_date() {
    let fixture = Fixture::new("0.3.0");
    fs::write(
        fixture.root.path().join("config/licens/update-check.json"),
        json!({"version": env!("CARGO_PKG_VERSION"), "checked": u64::MAX, "failed": true})
            .to_string(),
    )
    .unwrap();
    let (endpoint, server) = server("0.3.0", false);
    let result = fixture.command(&endpoint, &["--update"]);
    server.join().unwrap();
    assert!(result.status.success(), "{}", text(&result.stderr));
    assert!(text(&result.stdout).contains("already up to date"));
    assert!(text(&result.stderr).contains("Latest licens release: 0.3.0"));
}

#[test]
fn background_notification_does_not_interrupt_command() {
    let fixture = Fixture::new("0.1.0");
    let (endpoint, server) = server("9.0.0", false);
    let worker = fixture.command(&endpoint, &["--licens-internal-update-check"]);
    server.join().unwrap();
    assert!(worker.status.success());
    let cache: serde_json::Value = serde_json::from_slice(
        &fs::read(fixture.root.path().join("config/licens/update-check.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(cache["failed"], false);
    assert_eq!(cache["available"], true);
    let result = fixture.command(&endpoint, &["list"]);
    assert!(result.status.success());
    assert!(text(&result.stdout).contains("MIT"));
    assert!(text(&result.stderr).contains("--update"));
}

#[test]
fn background_failure_does_not_interrupt_command() {
    let fixture = Fixture::new("0.1.0");
    let endpoint = "http://127.0.0.1:1/";
    assert!(fixture
        .command(endpoint, &["--licens-internal-update-check"])
        .status
        .success());
    let cache_path = fixture.root.path().join("config/licens/update-check.json");
    let cache: serde_json::Value = serde_json::from_slice(&fs::read(&cache_path).unwrap()).unwrap();
    assert_eq!(cache["failed"], true);
    let result = fixture.command(endpoint, &["list"]);
    assert!(result.status.success());
    assert!(text(&result.stdout).contains("MIT"));
    assert!(!text(&result.stderr).contains("update"));
    assert!(!cache_path.with_extension("lock").exists());
    fs::remove_file(fixture.receipt.join("licens-receipt.json")).unwrap();
    fixture.command(endpoint, &["--licens-internal-update-check"]);
    let cache: serde_json::Value = serde_json::from_slice(&fs::read(&cache_path).unwrap()).unwrap();
    assert_eq!(cache["failed"], true);
    let result = fixture.command(endpoint, &["list"]);
    assert!(result.status.success());
    assert!(!cache_path.with_extension("lock").exists());
}

#[test]
fn explicit_update_failure_exits_nonzero() {
    let fixture = Fixture::new("0.1.0");
    let result = fixture.command("http://127.0.0.1:1/", &["--update", "list"]);
    assert!(!result.status.success());
    assert!(text(&result.stderr).contains("Update failed:"));
    assert!(result.stdout.is_empty());
    assert!(exists(&fixture.binary));
    fs::remove_file(fixture.receipt.join("licens-receipt.json")).unwrap();
    let result = fixture.command("http://127.0.0.1:1/", &["--update"]);
    let error = text(&result.stderr);
    assert!(error.contains("cargo install"));
    assert!(error.contains("npm update"));
    assert!(error.contains("brew upgrade"));
}
