use std::path::PathBuf;
use std::process::Command;

#[cfg(windows)]
use rand::RngCore;

const BROWSER_URL: &str = "https://duckduckgo.com";

fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        std::env::var_os("USERPROFILE").map(PathBuf::from)
    }
    #[cfg(unix)]
    {
        std::env::var_os("HOME").map(PathBuf::from)
    }
}

pub fn open_browser() {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", BROWSER_URL]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(BROWSER_URL).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(BROWSER_URL).spawn();
    }
}

pub fn open_url(url: &str) {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd").args(["/C", "start", "", url]).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("xdg-open").arg(url).spawn();
    }
}

pub fn open_terminal() {
    #[cfg(windows)]
    {
        let _ = Command::new("cmd")
            .args(["/C", "start", "Tsukuyomi OS - Terminal", "powershell.exe"])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        // On macOS: try iTerm2 first (if installed), then Terminal.app.
        // `open -a iTerm` opens a new window with the user's default profile;
        // `open -a Terminal` does the same for the built-in Terminal. Neither
        // takes a command argument directly — we open the app and let the
        // user's default shell start in it. (Spawning `$SHELL` directly with
        // no terminal emulator would background it with no window, which is
        // not what the "open terminal" action is for.)
        if Command::new("open")
            .args(["-a", "iTerm"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return;
        }
        let _ = Command::new("open").args(["-a", "Terminal"]).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        // Try common terminal emulators, falling back to $SHELL
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        for term in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm", "alacritty", "kitty"] {
            if Command::new("which").arg(term).output().map(|o| o.status.success()).unwrap_or(false) {
                let _ = Command::new(term)
                    .arg("--")
                    .arg(&shell)
                    .spawn();
                return;
            }
        }
        // Last resort: just spawn the shell directly
        let _ = Command::new(&shell).spawn();
    }
}

pub fn open_files() {
    if let Some(home) = home_dir() {
        #[cfg(windows)]
        {
            let _ = Command::new("explorer.exe").arg(home).spawn();
        }
        #[cfg(target_os = "macos")]
        {
            // `open <dir>` opens Finder at that directory on macOS.
            let _ = Command::new("open").arg(home).spawn();
        }
        #[cfg(target_os = "linux")]
        {
            let _ = Command::new("xdg-open").arg(home).spawn();
        }
    }
}

pub fn open_ssh(host: &str, port: u16, username: &str) {
    let target = if username.is_empty() {
        host.to_string()
    } else {
        format!("{username}@{host}")
    };

    #[cfg(windows)]
    {
        let title = format!("Tsukuyomi OS - SSH: {host}");
        let _ = Command::new("cmd")
            .args(["/C", "start", &title, "ssh", &target, "-p", &port.to_string()])
            .spawn();
    }
    #[cfg(target_os = "macos")]
    {
        // On macOS, open Terminal.app and run ssh inside it via osascript.
        // `osascript -e 'tell app "Terminal" to do script "ssh ..."'` opens
        // a new Terminal window with the command already running — the
        // closest equivalent to the Linux `gnome-terminal -- ssh ...` path.
        let cmd = format!("ssh {target} -p {port}");
        let script = format!("tell application \"Terminal\" to do script \"{cmd}\"");
        if Command::new("osascript")
            .args(["-e", &script])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            return;
        }
        // Fallback: just spawn ssh directly (no window, but at least runs).
        let _ = Command::new("ssh")
            .arg(&target)
            .arg("-p")
            .arg(port.to_string())
            .spawn();
    }
    #[cfg(target_os = "linux")]
    {
        // Try to open in a terminal emulator, otherwise just run ssh in the background
        for term in ["x-terminal-emulator", "gnome-terminal", "konsole", "xterm", "alacritty", "kitty"] {
            if Command::new("which").arg(term).output().map(|o| o.status.success()).unwrap_or(false) {
                let _ = Command::new(term)
                    .arg("--")
                    .arg("ssh")
                    .arg(&target)
                    .arg("-p")
                    .arg(port.to_string())
                    .spawn();
                return;
            }
        }
        let _ = Command::new("ssh")
            .arg(&target)
            .arg("-p")
            .arg(port.to_string())
            .spawn();
    }
}

pub fn open_rdp(host: &str, port: u16, username: &str, password: Option<&str>) {
    #[cfg(windows)]
    {
        let cred_target = format!("TERMSRV/{host}");
        if let Some(pass) = password {
            if !username.is_empty() {
                let _ = Command::new("cmdkey")
                    .args([
                        &format!("/generic:{cred_target}"),
                        &format!("/user:{username}"),
                        &format!("/pass:{pass}"),
                    ])
                    .status();
            }
        }

        let mut rdp_path = std::env::temp_dir();
        // Use a random suffix so the temp filename can't be predicted/symlinked
        // by a local attacker ahead of time (TOCTOU on a known path could
        // otherwise let them swap the .rdp file before mstsc reads it).
        let mut rand_buf = [0u8; 8];
        rand::rngs::OsRng.fill_bytes(&mut rand_buf);
        let suffix = rand_buf.iter().map(|b| format!("{b:02x}")).collect::<String>();
        rdp_path.push(format!("tsukuyomi-{suffix}.rdp"));
        let contents = format!(
            "full address:s:{host}:{port}\nusername:s:{username}\nprompt for credentials:i:0\n"
        );
        if std::fs::write(&rdp_path, contents).is_err() {
            return;
        }

        let child = Command::new("cmd")
            .args(["/C", "start", "/wait", "", "mstsc.exe"])
            .arg(&rdp_path)
            .spawn();

        match child {
            Ok(mut child) => {
                let cleanup_target = cred_target;
                let cleanup_path = rdp_path;
                std::thread::spawn(move || {
                    let _ = child.wait();
                    let _ = Command::new("cmdkey")
                        .arg(format!("/delete:{cleanup_target}"))
                        .status();
                    let _ = std::fs::remove_file(&cleanup_path);
                });
            }
            Err(_) => {
                let _ = std::fs::remove_file(&rdp_path);
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        // On macOS, the canonical RDP client is Microsoft Remote Desktop
        // (MRD). If installed, `open -a "Microsoft Remote Desktop"` launches
        // it; we can't pass the host/port directly via `open -a` (MRD's URL
        // scheme handling is limited and version-dependent), so we just open
        // the app and let the user pick the saved connection. If MRD isn't
        // installed, fall back to xfreerdp/remmina (some users install those
        // via Homebrew) — same path the Linux branch uses.
        if Command::new("open")
            .args(["-a", "Microsoft Remote Desktop"])
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            let _ = (host, port, username, password);
            return;
        }
        // Fall back to FreeRDP / Remmina if installed via Homebrew
        let target = format!("{host}:{port}");
        let user_arg = if username.is_empty() {
            String::new()
        } else {
            format!("/u:{username}")
        };
        if Command::new("which")
            .arg("xfreerdp")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            let mut args = vec!["/v:".to_string() + &target];
            if !user_arg.is_empty() {
                args.push(user_arg);
            }
            let _ = Command::new("xfreerdp").args(&args).spawn();
            return;
        }
        if Command::new("which")
            .arg("remmina")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            let _ = Command::new("remmina").spawn();
            return;
        }
        let _ = (host, port, username, password);
    }
    #[cfg(target_os = "linux")]
    {
        // Try FreeRDP (xfreerdp) or Remmina for RDP on Linux
        let target = format!("{host}:{port}");
        let user_arg = if username.is_empty() {
            String::new()
        } else {
            format!("/u:{username}")
        };

        // Try xfreerdp first
        if Command::new("which")
            .arg("xfreerdp")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            let mut args = vec!["/v:".to_string() + &target];
            if !user_arg.is_empty() {
                args.push(user_arg);
            }
            let _ = Command::new("xfreerdp").args(&args).spawn();
            return;
        }

        // Try remmina
        if Command::new("which")
            .arg("remmina")
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
        {
            let _ = Command::new("remmina").spawn();
            return;
        }

        // No RDP client available. Don't `eprintln!` here — this is a TUI app
        // using the alternate screen, and writing to stderr can corrupt the
        // rendered frame. The caller (Connect screen) is responsible for
        // surfacing this as a status message; it already detects "no client"
        // by checking tool availability itself. Returning silently here is
        // the safe choice.
        let _ = (host, port, username, password);
    }
}