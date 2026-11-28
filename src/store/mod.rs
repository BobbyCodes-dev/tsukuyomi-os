pub mod ai;
pub mod ai_client;
pub mod ai_tools;
pub mod aimap;
pub mod assets;
pub mod backups;
pub mod connections;
pub mod cve;
pub mod engagements;
pub mod evidence;
pub mod findings;
pub mod netryx;
pub mod reports;
pub mod osint_notes;
pub mod remote_support;
pub mod scan_requests;
pub mod settings;
pub mod users;
pub mod vault;
pub mod voidaccess;
pub mod phoneinfoga;
pub mod fawkes;
pub mod paramspider;
pub mod photon;
pub mod onionshare;
pub mod privacy_removal;
pub mod reconftw;
pub mod canarytokens;
pub mod john;
pub mod hashcat;
pub mod hydra;
pub mod hashid;
pub mod crunch;

use std::path::PathBuf;

/// Returns the per-user data directory for Tsukuyomi OS.
///
/// On Windows: `%LOCALAPPDATA%\TsukuyomiOS`.
/// On Linux: `$XDG_DATA_HOME/TsukuyomiOS` if set, otherwise
/// `$HOME/.local/share/TsukuyomiOS`.
///
/// Returns an error (rather than silently falling back to `/tmp/TsukuyomiOS`)
/// if neither `XDG_DATA_HOME` nor `HOME` is set on Unix, or if `LOCALAPPDATA`
/// is unset on Windows. Writing password hashes, vault ciphertext, and
/// per-user secrets to a world-readable temp dir would be a real security
/// regression, so we refuse to start instead of guessing a bad location.
pub fn data_dir() -> anyhow::Result<PathBuf> {
    #[cfg(windows)]
    {
        let local_app_data = std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| anyhow::anyhow!(
                "LOCALAPPDATA environment variable is not set. Tsukuyomi OS needs a valid user profile to store its data securely."
            ))?;
        Ok(PathBuf::from(local_app_data).join("TsukuyomiOS"))
    }
    #[cfg(unix)]
    {
        // macOS follows Apple's convention: data goes under
        // `~/Library/Application Support/`. Linux follows XDG:
        // `$XDG_DATA_HOME` or `~/.local/share/`.
        #[cfg(target_os = "macos")]
        {
            if let Some(home) = std::env::var_os("HOME") {
                if !home.is_empty() {
                    return Ok(PathBuf::from(home)
                        .join("Library")
                        .join("Application Support")
                        .join("TsukuyomiOS"));
                }
            }
            Err(anyhow::anyhow!(
                "HOME is not set. Tsukuyomi OS needs a valid user data directory (~/Library/Application Support/TsukuyomiOS) to store its data securely; refusing to fall back to /tmp."
            ))
        }
        #[cfg(target_os = "linux")]
        {
            if let Ok(xdg_data) = std::env::var("XDG_DATA_HOME") {
                if !xdg_data.is_empty() {
                    return Ok(PathBuf::from(xdg_data).join("TsukuyomiOS"));
                }
            }
            if let Some(home) = std::env::var_os("HOME") {
                if !home.is_empty() {
                    return Ok(PathBuf::from(home).join(".local").join("share").join("TsukuyomiOS"));
                }
            }
            Err(anyhow::anyhow!(
                "Neither XDG_DATA_HOME nor HOME is set. Tsukuyomi OS needs a valid user data directory to store its data securely; refusing to fall back to /tmp."
            ))
        }
    }
}

pub fn ensure_data_dir() -> anyhow::Result<PathBuf> {
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir)?;
    Ok(dir)
}

#[cfg(test)]
pub fn set_data_dir_for_tests(dir: &std::path::Path) {
    crate::store::ai::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::engagements::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::findings::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::evidence::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::cve::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::scan_requests::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::osint_notes::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::voidaccess::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::aimap::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::netryx::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::phoneinfoga::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::fawkes::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::paramspider::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::photon::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::onionshare::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::reconftw::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::canarytokens::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::privacy_removal::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::john::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::hashcat::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::hydra::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::hashid::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
    crate::store::crunch::TEST_DB_DIR.with(|d| *d.borrow_mut() = Some(dir.to_path_buf()));
}
