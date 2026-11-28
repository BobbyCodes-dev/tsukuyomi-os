use anyhow::Result;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::PathBuf;

pub struct UninstallArgs {
    pub keep_vms: bool,
    pub yes: bool,
}

#[cfg(windows)]
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("USERPROFILE").map(PathBuf::from)
}

#[cfg(unix)]
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn display_path(p: &std::path::Path) -> String {
    let s = p.display().to_string();
    #[cfg(windows)]
    { s.strip_prefix(r"\\?\").unwrap_or(&s).to_string() }
    #[cfg(unix)]
    { s }
}

pub fn nuke(args: UninstallArgs) -> Result<()> {
    // `data_dir()` may error if HOME/LOCALAPPDATA is unset; that's fine for
    // nuke — we just have fewer targets to remove. The Windows fallback
    // paths below cover the same data dir when `home_dir()` is available.
    let mut targets: Vec<PathBuf> = match crate::store::data_dir() {
        Ok(d) => vec![d],
        Err(_) => Vec::new(),
    };

    #[cfg(windows)]
    {
        if let Some(home) = home_dir() {
            targets.push(home.join("AppData").join("Local").join("TsukuyomiOS"));
            targets.push(home.join("AppData").join("Roaming").join("TsukuyomiOS"));
        }
    }

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = home_dir() {
            targets.push(home.join(".local").join("share").join("TsukuyomiOS"));
            targets.push(home.join(".config").join("TsukuyomiOS"));
            targets.push(home.join(".cache").join("TsukuyomiOS"));
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Some(home) = home_dir() {
            // macOS data lives under ~/Library/Application Support; cache
            // under ~/Library/Caches; preferences under ~/Library/Preferences.
            targets.push(home.join("Library").join("Application Support").join("TsukuyomiOS"));
            targets.push(home.join("Library").join("Caches").join("TsukuyomiOS"));
            targets.push(home.join("Library").join("Preferences").join("TsukuyomiOS"));
        }
    }

    let mut existing: BTreeSet<PathBuf> = BTreeSet::new();
    for t in &targets {
        if t.exists() {
            existing.insert(t.canonicalize().unwrap_or_else(|_| t.clone()));
        }
    }

    if existing.is_empty() {
        println!("Tsukuyomi OS data not found. Nothing to remove.");
        return Ok(());
    }

    println!("This will PERMANENTLY delete the following Tsukuyomi OS data:");
    for p in &existing {
        println!("  {}", display_path(p));
    }

    if !args.yes {
        print!("Type 'NUKE' to confirm: ");
        std::io::stdout().flush()?;
        let mut answer = String::new();
        std::io::stdin().read_line(&mut answer)?;
        if answer.trim() != "NUKE" {
            println!("Cancelled.");
            return Ok(());
        }
    }

    for p in &existing {
        if p.is_dir() {
            if args.keep_vms {
                let vm_dir = p.join("vm");
                if let Ok(entries) = std::fs::read_dir(p) {
                    for entry in entries.flatten() {
                        let entry_path = entry.path();
                        if entry_path == vm_dir {
                            continue;
                        }
                        if entry_path.is_dir() {
                            let _ = std::fs::remove_dir_all(&entry_path);
                        } else {
                            let _ = std::fs::remove_file(&entry_path);
                        }
                    }
                }
                if vm_dir.exists() {
                    println!("Removed: {} (preserved vm/)", display_path(p));
                } else {
                    let _ = std::fs::remove_dir_all(p);
                    println!("Removed: {}", display_path(p));
                }
                continue;
            }
            let _ = std::fs::remove_dir_all(p);
            println!("Removed: {}", display_path(p));
        } else {
            match std::fs::remove_file(p) {
                Ok(()) => println!("Removed: {}", display_path(p)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    println!("Removed: {}", display_path(p))
                }
                Err(e) => println!("Failed to remove {}: {e}", display_path(p)),
            }
        }
    }

    println!("Tsukuyomi OS has been removed from this machine.");
    Ok(())
}