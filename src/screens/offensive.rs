//! Shared helpers for the optional offensive-security-tool screens.
//!
//! These screens wrap external CLI tools (hashcat, hydra, john, reconftw,
//! etc.) that the user installs separately. The wrappers pass a user-typed
//! `query` (a hash file path, target domain, phone number, etc. depending
//! on the tool) as a single argument to the tool binary via `Command::arg`,
//! which is shell-safe — but a `query` beginning with `-` could still be
//! parsed as a flag by the wrapped tool (argument injection at the tool
//! level, not at the shell). `validate_query` rejects that and a few other
//! obviously-bad inputs before the query reaches the tool.
//!
//! These screens are gated behind the "Show Security Tools" setting
//! (`show_security_tools`, default `false`) and exist for use against
//! systems you are already authorized to test. They do not bundle the
//! wrapped tools — they only invoke them when installed.

/// Maximum accepted query length. Long enough for real hash files / URLs /
/// phone numbers, short enough to reject obvious abuse.
pub const MAX_QUERY_LEN: usize = 4096;

/// Validates a user-typed query before it's passed as an argument to an
/// external tool. Returns `Ok(())` if the query is acceptable, or an error
/// message describing why it was rejected.
///
/// Rules:
/// - Non-empty, not longer than `MAX_QUERY_LEN`.
/// - Does not start with `-` (would be parsed as a flag by most CLIs).
/// - Does not contain NUL bytes or ASCII control chars other than `\t`
///   (paths with embedded newlines/bells/etc. are rejected).
///
/// This does NOT validate the query is a *legal* target for the specific
/// tool (that's the caller's job — e.g. hashcat wants a hash file path,
/// hydra wants a host). It only rejects the obvious injection/abuse
/// patterns. The caller should additionally use `Command::new(tool).arg("--")
/// .arg(query)` where the tool supports `--`, to force the query to be
/// treated as a positional rather than an option.
pub fn validate_query(query: &str) -> Result<(), String> {
    let q = query.trim();
    if q.is_empty() {
        return Err("Input is required.".into());
    }
    if q.len() > MAX_QUERY_LEN {
        return Err(format!("Input too long (max {MAX_QUERY_LEN} chars)."));
    }
    if q.starts_with('-') {
        return Err("Input must not start with '-' (would be parsed as a CLI flag).".into());
    }
    if q.chars().any(|c| c == '\0' || (c.is_ascii_control() && c != '\t')) {
        return Err("Input contains control characters.".into());
    }
    Ok(())
}