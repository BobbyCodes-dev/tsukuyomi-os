//! Built-in module launchers for Tsukuyomi OS.
//!
//! The Desktop app grid ([`crate::screens::desktop::APPS`]) is the user-facing
//! menu. App ids map either to in-shell screens (see `app.rs`) or to external
//! module launchers here — currently the OSINT dashboard, with REE stubbed
//! until its CLI integration lands.
//!
//! Adding a web module later = one `AppEntry` in `desktop.rs` + a launcher
//! function here + a `tsukuyomi-view` window (or any native host) pointed at
//! the module's URL.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{anyhow, bail, Context, Result};

/// REE (reverse-engineering engine) — stub until its CLI integration lands.
/// Engine repo: github.com/BobbyCodes-dev/REE
pub fn ree_stub() -> String {
    "REE module: CLI integration planned. Engine lives at github.com/BobbyCodes-dev/REE.".to_string()
}

pub mod osint {
    use super::*;

    pub const DEFAULT_PORT: u16 = 3178;
    pub const WINDOW_TITLE: &str = "TSUKUYOMI // OSINT Command Center";
    const STARTUP_TIMEOUT: Duration = Duration::from_secs(25);

    pub fn port() -> u16 {
        std::env::var("TSUKUYOMI_OSINT_PORT")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(DEFAULT_PORT)
    }

    pub fn dashboard_url() -> String {
        format!("http://127.0.0.1:{}", port())
    }

    /// Locate the dashboard source tree. Order:
    /// 1. $TSUKUYOMI_OSINT_DIR (must contain package.json)
    /// 2. ./dashboard relative to the current directory (repo dev layout)
    /// 3. ./dashboard relative to the binary, walking up (target/debug|release
    ///    -> repo root; ~/.local/bin -> ~ -> home)
    /// 4. ~/.local/share/TsukuyomiOS/dashboard (per-user install location)
    pub fn dashboard_dir() -> Result<PathBuf> {
        if let Ok(dir) = std::env::var("TSUKUYOMI_OSINT_DIR") {
            let p = PathBuf::from(dir);
            if p.join("package.json").exists() {
                return Ok(p);
            }
            bail!("TSUKUYOMI_OSINT_DIR={} has no package.json", p.display());
        }
        if let Ok(cwd) = std::env::current_dir() {
            let p = cwd.join("dashboard");
            if p.join("package.json").exists() {
                return Ok(p);
            }
        }
        if let Ok(exe) = std::env::current_exe() {
            let mut dir = exe.parent().map(Path::to_path_buf);
            for _ in 0..4 {
                if let Some(d) = dir {
                    let p = d.join("dashboard");
                    if p.join("package.json").exists() {
                        return Ok(p);
                    }
                    dir = d.parent().map(Path::to_path_buf);
                }
            }
        }
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        if let Some(home) = home {
            let p = home.join(".local/share/TsukuyomiOS/dashboard");
            if p.join("package.json").exists() {
                return Ok(p);
            }
        }
        bail!(
            "dashboard directory not found — set TSUKUYOMI_OSINT_DIR, or run \
             ./setup.sh --dashboard inside the tsukuyomi-os repo"
        )
    }

    /// Cheap localhost liveness check: TCP + raw HTTP/1.1 GET, expect " 200 ".
    fn http_ok(port: u16) -> bool {
        let mut stream = match TcpStream::connect(("127.0.0.1", port)) {
            Ok(s) => s,
            Err(_) => return false,
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(750)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(750)));
        let req = format!("GET / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
        if stream.write_all(req.as_bytes()).is_err() {
            return false;
        }
        let mut buf = [0u8; 64];
        match stream.read(&mut buf) {
            Ok(n) => n > 0 && String::from_utf8_lossy(&buf).contains(" 200 "),
            Err(_) => false,
        }
    }

    /// Spawn the Next.js production server detached, logging to a temp file.
    fn spawn_server(dir: &Path, port: u16) -> Result<std::process::Child> {
        if !dir.join("node_modules").exists() {
            bail!(
                "dashboard dependencies missing in {} — run: ./setup.sh --dashboard",
                dir.display()
            );
        }
        if !dir.join(".next/BUILD_ID").exists() {
            bail!(
                "dashboard production build missing in {} — run: ./setup.sh --dashboard",
                dir.display()
            );
        }
        let log_path = std::env::temp_dir().join("tsukuyomi-osint-server.log");
        let mut log = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log_path)
            .with_context(|| format!("open log {}", log_path.display()))?;
        let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(
            log,
            "[{timestamp}] starting dashboard (port {port}) from {}",
            dir.display()
        );
        let mut cmd = Command::new("npm");
        cmd.args(["start"])
            .current_dir(dir)
            .env("PORT", port.to_string())
            .stdin(std::process::Stdio::null())
            .stdout(log.try_clone()?)
            .stderr(log);
        detach(&mut cmd);
        cmd.spawn().context("spawn npm start (is Node.js installed and on PATH?)")
    }

    /// Spawn the native viewer window; falls back to the default browser if
    /// tsukuyomi-view is not installed next to the shell binary.
    fn spawn_viewer(url: &str, title: &str) -> Result<()> {
        let viewer = std::env::current_exe()?
            .parent()
            .map(|d| d.join("tsukuyomi-view"))
            .ok_or_else(|| anyhow!("could not resolve tsukuyomi-view next to the shell binary"))?;
        if !viewer.exists() {
            crate::launch_external::open_url(url);
            bail!(
                "tsukuyomi-view not found — opened {url} in the default browser instead \
                 (reinstall to get the native window)"
            );
        }
        let mut cmd = Command::new(&viewer);
        cmd.args(["--url", url, "--title", title]);
        detach(&mut cmd);
        cmd.spawn().context("spawn tsukuyomi-view")?;
        Ok(())
    }

    fn detach(cmd: &mut Command) {
        #[cfg(unix)]
        {
            use std::os::unix::process::CommandExt;
            cmd.process_group(0);
        }
        #[cfg(windows)]
        {
            const DETACHED_PROCESS: u32 = 0x0000_0008;
            const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP);
        }
    }

    pub enum Launch {
        /// Server was down and has been started; window opened.
        Started,
        /// Server was already up; window opened.
        AlreadyRunning,
    }

    /// Ensure the dashboard server is up, then open the native window.
    /// Safe to call repeatedly — reuses a running server.
    pub fn launch() -> Result<Launch> {
        let port = port();
        if http_ok(port) {
            spawn_viewer(&dashboard_url(), WINDOW_TITLE)?;
            return Ok(Launch::AlreadyRunning);
        }
        let dir = dashboard_dir()?;
        let _child = spawn_server(&dir, port)?;
        let deadline = Instant::now() + STARTUP_TIMEOUT;
        while Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(400));
            if http_ok(port) {
                spawn_viewer(&dashboard_url(), WINDOW_TITLE)?;
                return Ok(Launch::Started);
            }
        }
        bail!(
            "dashboard did not answer on port {port} within {}s — server log: {}",
            STARTUP_TIMEOUT.as_secs(),
            std::env::temp_dir()
                .join("tsukuyomi-osint-server.log")
                .display()
        );
    }
}
