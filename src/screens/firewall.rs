use std::process::Command;

use crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Row, Table, TableState, Wrap};
use ratatui::Frame;

use crate::app::Action;
use crate::ui::{theme, widgets};

pub const DIRECTIONS: &[&str] = &["Inbound", "Outbound"];
pub const ACTIONS: &[&str] = &["Allow", "Block"];
pub const PROTOCOLS: &[&str] = &["TCP", "UDP", "Any"];

const FIELD_COUNT: usize = 5;

pub struct FirewallRule {
    pub name: String,
    pub display_name: String,
    pub direction: String,
    pub action: String,
    pub enabled: String,
}

enum Mode {
    List,
    Add,
}

pub struct FirewallState {
    rules: Vec<FirewallRule>,
    selected: usize,
    mode: Mode,
    name: widgets::TextField,
    direction_idx: usize,
    action_idx: usize,
    protocol_idx: usize,
    port: widgets::TextField,
    focus: usize,
    status: String,
    error: Option<String>,
}

impl FirewallState {
    pub fn new() -> Self {
        let mut state = FirewallState {
            rules: Vec::new(),
            selected: 0,
            mode: Mode::List,
            name: widgets::TextField::new(),
            direction_idx: 0,
            action_idx: 0,
            protocol_idx: 0,
            port: widgets::TextField::new(),
            focus: 0,
            status: String::new(),
            error: None,
        };
        state.refresh();
        state
    }

    fn refresh(&mut self) {
        self.error = None;
        match query_rules() {
            Ok(rules) => {
                self.rules = rules;
                if self.selected >= self.rules.len() {
                    self.selected = self.rules.len().saturating_sub(1);
                }
                self.status = "Refreshed.".to_string();
            }
            Err(e) => {
                self.rules.clear();
                self.error = Some(format!("Rules: {e}"));
            }
        }
    }

    fn clear_form(&mut self) {
        self.name = widgets::TextField::new();
        self.direction_idx = 0;
        self.action_idx = 0;
        self.protocol_idx = 0;
        self.port = widgets::TextField::new();
        self.focus = 0;
    }
}

// ── Windows: PowerShell NetFirewall ─────────────────────────────

#[cfg(windows)]
#[allow(dead_code)] // kept for future rule-list queries; the env-var-based
                   // set_rule_enabled / add_rule paths inline their own
                   // Command::new("powershell") calls instead.
fn run_powershell(script: &str) -> Result<String, String> {
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Operation failed — this likely requires running Tsukuyomi OS as Administrator.".to_string()
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(windows)]
fn query_rules() -> Result<Vec<FirewallRule>, String> {
    let script = "Get-NetFirewallRule | ForEach-Object { \"$($_.Name)|$($_.DisplayName)|$($_.Direction)|$($_.Action)|$($_.Enabled)\" }";
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() { "Command failed.".to_string() } else { stderr });
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut rules = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        let mut parts = line.splitn(5, '|');
        rules.push(FirewallRule {
            name: parts.next().unwrap_or("").to_string(),
            display_name: parts.next().unwrap_or("").to_string(),
            direction: parts.next().unwrap_or("").to_string(),
            action: parts.next().unwrap_or("").to_string(),
            enabled: parts.next().unwrap_or("").to_string(),
        });
    }
    Ok(rules)
}

/// Validates a firewall-rule name (or display name) for the Windows path.
/// Allows `[A-Za-z0-9 _.-]` only, length 1..200, no leading `-`. Anything
/// else is rejected before it can reach a PowerShell command string —
/// prevents PowerShell injection via a crafted rule name.
#[cfg(windows)]
fn validate_rule_name(s: &str) -> Result<(), String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("Rule name is required.".into());
    }
    if s.starts_with('-') {
        return Err("Rule name must not start with '-'.".into());
    }
    if s.len() > 200 {
        return Err("Rule name too long.".into());
    }
    if !s.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_' || c == '-' || c == '.') {
        return Err("Rule name contains invalid characters (allowed: letters, digits, space, _, -, .).".into());
    }
    Ok(())
}

#[cfg(windows)]
fn set_rule_enabled(name: &str, enable: bool) -> Result<(), String> {
    validate_rule_name(name)?;
    // Pass the name via an env var read by the script as `$env:TSUKUYOMI_RULE`,
    // instead of interpolating user/OS-provided text into the PowerShell
    // command string — eliminates the injection surface entirely.
    let script = if enable {
        "Enable-NetFirewallRule -Name $env:TSUKUYOMI_RULE -ErrorAction Stop"
    } else {
        "Disable-NetFirewallRule -Name $env:TSUKUYOMI_RULE -ErrorAction Stop"
    };
    Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .env("TSUKUYOMI_RULE", name)
        .output()
        .map_err(|e| e.to_string())
        .and_then(|out| {
            if out.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
            }
        })
}

#[cfg(windows)]
fn add_rule(name: &str, direction: &str, action: &str, protocol: &str, port: &str) -> Result<(), String> {
    validate_rule_name(name)?;
    // Validate `port` is a single u16 or a comma-separated list of u16s
    // (PowerShell's -LocalPort accepts `80,443`). Rejects option injection
    // via a port value like `80 -Enabled $false`.
    let port_trim = port.trim();
    let port_ok = port_trim.is_empty()
        || port_trim.split(',').all(|p| p.trim().parse::<u16>().is_ok());
    if !port_ok {
        return Err("Port must be a number 0-65535 or a comma-separated list (e.g. 80,443).".into());
    }
    // `direction`/`action`/`protocol` come from const arrays in this module
    // (`DIRECTIONS`/`ACTIONS`/`PROTOCOLS`) — they're safe to interpolate.
    let mut script = format!(
        "New-NetFirewallRule -DisplayName $env:TSUKUYOMI_RULE_NAME -Direction {direction} -Action {action} -ErrorAction Stop"
    );
    if protocol != "Any" {
        script.push_str(&format!(" -Protocol {protocol}"));
        if !port_trim.is_empty() {
            script.push_str(" -LocalPort $env:TSUKUYOMI_RULE_PORT");
        }
    }
    let mut cmd = Command::new("powershell");
    cmd.args(["-NoProfile", "-Command", &script])
        .env("TSUKUYOMI_RULE_NAME", name);
    if !port_trim.is_empty() {
        cmd.env("TSUKUYOMI_RULE_PORT", port_trim);
    }
    let out = cmd.output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

// ── Linux: ufw / iptables ───────────────────────────────────────

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn run_cmd(program: &str, args: &[&str]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            "Operation failed — this likely requires running Tsukuyomi OS as root/sudo.".to_string()
        } else {
            stderr
        });
    }
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

#[cfg(target_os = "linux")]
fn has_ufw() -> bool {
    Command::new("which")
        .arg("ufw")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

#[cfg(target_os = "linux")]
fn query_rules() -> Result<Vec<FirewallRule>, String> {
    if has_ufw() {
        let output = Command::new("ufw")
            .args(["status", "verbose"])
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            // ufw may require root — try with sudo
            let output = Command::new("sudo")
                .args(["ufw", "status", "verbose"])
                .output()
                .map_err(|e| e.to_string())?;
            if !output.status.success() {
                return Err("ufw status failed — run as root/sudo".to_string());
            }
            return parse_ufw_rules(&String::from_utf8_lossy(&output.stdout));
        }
        parse_ufw_rules(&String::from_utf8_lossy(&output.stdout))
    } else {
        // Fall back to iptables -L
        let output = Command::new("iptables")
            .args(["-L", "--line-numbers", "-n"])
            .output()
            .map_err(|e| e.to_string())?;
        if !output.status.success() {
            return Err("Neither ufw nor iptables accessible — install ufw or run as root".to_string());
        }
        parse_iptables_rules(&String::from_utf8_lossy(&output.stdout))
    }
}

#[cfg(target_os = "linux")]
fn parse_ufw_rules(stdout: &str) -> Result<Vec<FirewallRule>, String> {
    let mut rules = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        // Skip headers and blank lines
        if line.is_empty() || line.starts_with("Status:") || line.starts_with("Logging") || line.contains("Default:") {
            continue;
        }
        // Parse lines like: "22/tcp                     ALLOW IN    Anywhere"
        // or "80/tcp (v6)                DENY IN     Anywhere (v6)"
        if line.contains("ALLOW") || line.contains("DENY") || line.contains("LIMIT") {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                let port_proto = parts.get(0).unwrap_or(&"").to_string();
                let action_str = parts.get(1).unwrap_or(&"").to_string();
                let direction = if line.contains("IN") { "Inbound" }
                    else if line.contains("OUT") { "Outbound" }
                    else { "Inbound" };
                let action = if action_str.contains("ALLOW") || action_str.contains("LIMIT") { "Allow" }
                    else { "Block" };
                let enabled = if line.contains("(deny)") || line.contains("(reject)") { "False" }
                    else { "True" };
                rules.push(FirewallRule {
                    name: port_proto.clone(),
                    display_name: port_proto,
                    direction: direction.to_string(),
                    action: action.to_string(),
                    enabled: enabled.to_string(),
                });
            }
        }
    }
    Ok(rules)
}

#[cfg(target_os = "linux")]
fn parse_iptables_rules(stdout: &str) -> Result<Vec<FirewallRule>, String> {
    let mut rules = Vec::new();
    let mut current_chain = String::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.starts_with("Chain") {
            current_chain = line.split_whitespace().nth(1).unwrap_or("").to_string();
            continue;
        }
        if line.is_empty() || line.starts_with("num") || line.starts_with("target") {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 3 {
            let target = parts.get(1).unwrap_or(&"").to_string();
            let action = if target == "ACCEPT" { "Allow" } else if target == "DROP" || target == "REJECT" { "Block" } else { "Allow" };
            let direction = match current_chain.as_str() {
                "INPUT" => "Inbound",
                "OUTPUT" => "Outbound",
                "FORWARD" => "Forward",
                _ => "Inbound",
            };
            rules.push(FirewallRule {
                name: format!("{}-{}", current_chain, parts.get(0).unwrap_or(&"?")),
                display_name: format!("{} rule #{}", current_chain, parts.get(0).unwrap_or(&"?")),
                direction: direction.to_string(),
                action: action.to_string(),
                enabled: "True".to_string(),
            });
        }
    }
    Ok(rules)
}

#[cfg(target_os = "linux")]
fn set_rule_enabled(_name: &str, enable: bool) -> Result<(), String> {
    // UFW: delete + re-add or toggle. For simplicity, we use ufw delete
    if has_ufw() {
        let action = if enable { "enable" } else { "disable" };
        // Can't easily toggle individual rules in ufw — would need to delete/recreate
        Err(format!("Toggling individual rules is not supported with ufw. Use 'ufw {action}' to toggle the firewall itself."))
    } else {
        Err("Toggling individual rules requires ufw. Install with: apt install ufw".to_string())
    }
}

#[cfg(target_os = "linux")]
fn add_rule(_name: &str, direction: &str, action: &str, protocol: &str, port: &str) -> Result<(), String> {
    if !has_ufw() {
        return Err("ufw is required to add firewall rules. Install with: apt install ufw".to_string());
    }

    let port_val = port.trim();
    let proto_lower = protocol.to_lowercase();

    // Build ufw command: ufw allow/deny in/out proto port
    let ufw_action = if action == "Allow" { "allow" } else { "deny" };
    let ufw_dir = if direction == "Inbound" { "in" } else { "out" };

    let mut args: Vec<String> = vec![ufw_action.to_string(), ufw_dir.to_string()];

    if protocol != "Any" && !port_val.is_empty() {
        args.push("proto".to_string());
        args.push(proto_lower.to_string());
        args.push("to".to_string());
        args.push("any".to_string());
        args.push("port".to_string());
        args.push(port_val.to_string());
    } else if !port_val.is_empty() {
        args.push(port_val.to_string());
    }

    // Use sudo if not root
    let (cmd, prefix): (&str, Vec<String>) = if std::env::var("EUID").map(|e| e == "0").unwrap_or(false) {
        ("ufw", args)
    } else {
        let mut sudo_args = vec!["-n".to_string(), "ufw".to_string()];
        sudo_args.extend(args);
        ("sudo", sudo_args)
    };

    let output = Command::new(cmd)
        .args(&prefix)
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(if stderr.is_empty() {
            format!("ufw rule creation failed — may require sudo/root access")
        } else {
            stderr
        });
    }
    Ok(())
}

// ── macOS: pfctl (read-only listing; rule mutation not supported) ──
//
// macOS uses the BSD Packet Filter (`pfctl`) for firewall rules. Apple has
// progressively locked down programmatic pf modification (it requires root,
// rules live in `/etc/pf.conf` which is SIP-protected on recent macOS, and
// `pfctl -f` reloading the ruleset is genuinely dangerous to script). For
// the public release we support read-only listing of the active ruleset
// (via `sudo pfctl -sr`) and explicitly decline to add/toggle rules, pointing
// the user at manual editing of `/etc/pf.conf` instead. This is honest about
// the platform's constraints rather than shipping a half-working mutator
// that could leave the user's firewall in a broken state.

#[cfg(target_os = "macos")]
fn query_rules() -> Result<Vec<FirewallRule>, String> {
    // `pfctl -sr` lists the active ruleset. Requires root on macOS — try
    // without sudo first (works if the binary is already setuid, which it
    // isn't by default), fall back to `sudo pfctl -sr`.
    let output = Command::new("pfctl")
        .args(["-sr"])
        .output()
        .map_err(|e| e.to_string())?;
    let stdout = if output.status.success() {
        String::from_utf8_lossy(&output.stdout).to_string()
    } else {
        // Try with sudo
        let sudo_out = Command::new("sudo")
            .args(["-n", "pfctl", "-sr"])
            .output()
            .map_err(|e| e.to_string())?;
        if !sudo_out.status.success() {
            let stderr = String::from_utf8_lossy(&sudo_out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "pfctl -sr failed — reading the macOS firewall ruleset requires root/sudo".to_string()
            } else {
                stderr
            });
        }
        String::from_utf8_lossy(&sudo_out.stdout).to_string()
    };

    let mut rules = Vec::new();
    for line in stdout.lines() {
        let line = line.trim();
        if line.is_empty() { continue; }
        // pf rule lines look like:
        //   "block in on en0 all"
        //   "pass in quick on en0 inet proto tcp from any to any port = 22"
        //   "anchor "com.apple/*""
        // Map action verb → Allow/Block, direction keyword → Inbound/Outbound.
        let action = if line.starts_with("pass") { "Allow" }
            else if line.starts_with("block") { "Block" }
            else { "Other" };
        let direction = if line.contains(" in ") || line.starts_with("in ") { "Inbound" }
            else if line.contains(" out ") || line.starts_with("out ") { "Outbound" }
            else { "—" };
        // Use the rule text itself as both name and display name — pf rules
        // don't have stable identifiers, so the literal text is the most
        // useful label to show the user.
        rules.push(FirewallRule {
            name: line.to_string(),
            display_name: line.to_string(),
            direction: direction.to_string(),
            action: action.to_string(),
            enabled: "True".to_string(),
        });
    }
    Ok(rules)
}

#[cfg(target_os = "macos")]
fn set_rule_enabled(_name: &str, _enable: bool) -> Result<(), String> {
    Err("Toggling individual pf rules is not supported on macOS. Edit /etc/pf.conf manually and run `sudo pfctl -f /etc/pf.conf` to reload.".into())
}

#[cfg(target_os = "macos")]
fn add_rule(_name: &str, _direction: &str, _action: &str, _protocol: &str, _port: &str) -> Result<(), String> {
    Err("Adding pf rules programmatically is disabled on macOS to avoid corrupting the active ruleset. Add rules to /etc/pf.conf manually and run `sudo pfctl -f /etc/pf.conf`.".into())
}

// ── Cross-platform dispatch ─────────────────────────────────────

fn toggle_selected(state: &mut FirewallState, enable: bool) {
    let Some(rule) = state.rules.get(state.selected) else { return };
    let name = rule.name.clone();
    let display_name = rule.display_name.clone();
    match set_rule_enabled(&name, enable) {
        Ok(()) => {
            state.error = None;
            state.refresh();
            state.status = format!("{display_name}: {} succeeded.", if enable { "enable" } else { "disable" });
        }
        Err(e) => {
            state.error = Some(format!("{display_name}: {} failed — {e}", if enable { "enable" } else { "disable" }));
        }
    }
}

fn save_new_rule(state: &mut FirewallState) {
    if state.name.value.trim().is_empty() {
        state.status = "Name is required.".to_string();
        return;
    }
    let direction = DIRECTIONS[state.direction_idx];
    let action = ACTIONS[state.action_idx];
    let protocol = PROTOCOLS[state.protocol_idx];
    match add_rule(state.name.value.trim(), direction, action, protocol, &state.port.value) {
        Ok(()) => {
            state.status = "Rule created.".to_string();
            state.error = None;
            state.mode = Mode::List;
            state.refresh();
        }
        Err(e) => state.error = Some(format!("Add rule failed — {e}")),
    }
}

fn field_line(label: &str, value: String, focused: bool) -> Line<'static> {
    let prefix = if focused { "> " } else { "  " };
    let style = if focused { theme::focused_field_style() } else { Style::default() };
    Line::from(vec![Span::styled(format!("{prefix}{label}: "), style), Span::raw(value)])
}

pub fn draw(frame: &mut Frame, area: Rect, state: &FirewallState) {
    let rect = widgets::centered_fixed(100, area.height.min(32), area);
    let block = widgets::form_block("Firewall Rule Manager");
    let inner = block.inner(rect);
    frame.render_widget(block, rect);

    match state.mode {
        Mode::List => draw_list(frame, inner, state),
        Mode::Add => draw_form(frame, inner, state),
    }
}

fn draw_list(frame: &mut Frame, area: Rect, state: &FirewallState) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(5), Constraint::Length(3)])
        .split(area);

    let rows: Vec<Row> = state
        .rules
        .iter()
        .map(|r| {
            Row::new(vec![
                r.display_name.clone(),
                r.direction.clone(),
                r.action.clone(),
                r.enabled.clone(),
            ])
        })
        .collect();
    let table = Table::new(
        rows,
        [
            Constraint::Min(40),
            Constraint::Length(10),
            Constraint::Length(8),
            Constraint::Length(8),
        ],
    )
    .header(Row::new(vec!["Display Name", "Direction", "Action", "Enabled"]).style(theme::title_style()))
    .row_highlight_style(theme::focused_field_style())
    .highlight_symbol("> ")
    .block(widgets::form_block(""));
    let mut table_state = TableState::default()
        .with_selected(if state.rules.is_empty() { None } else { Some(state.selected) });
    frame.render_stateful_widget(table, chunks[0], &mut table_state);

    let mut lines = vec![Line::styled(
        "Up/Down: select  g: enable  x: disable  a: add rule  r: refresh  Esc: back",
        theme::hint_style(),
    )];
    if let Some(err) = &state.error {
        lines.push(Line::styled(err.clone(), theme::error_style()));
    }
    if !state.status.is_empty() {
        lines.push(Line::styled(state.status.clone(), theme::clock_style()));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), chunks[1]);
}

fn draw_form(frame: &mut Frame, area: Rect, state: &FirewallState) {
    let mut lines = vec![
        Line::styled("New Firewall Rule", theme::title_style()),
        Line::raw(""),
        field_line("Name", state.name.display(), state.focus == 0),
        field_line("Direction", DIRECTIONS[state.direction_idx].to_string(), state.focus == 1),
        field_line("Action", ACTIONS[state.action_idx].to_string(), state.focus == 2),
        field_line("Protocol", PROTOCOLS[state.protocol_idx].to_string(), state.focus == 3),
        field_line("Local Port", state.port.display(), state.focus == 4),
        Line::raw(""),
        Line::styled(
            "Tab: move  Left/Right: change  Enter: save  Esc: cancel",
            theme::hint_style(),
        ),
    ];
    if let Some(err) = &state.error {
        lines.push(Line::styled(err.clone(), theme::error_style()));
    }
    if !state.status.is_empty() {
        lines.push(Line::styled(state.status.clone(), theme::clock_style()));
    }
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), area);
}

fn handle_list_key(state: &mut FirewallState, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Esc => Action::Back,
        KeyCode::Up => {
            if !state.rules.is_empty() {
                state.selected = if state.selected == 0 { state.rules.len() - 1 } else { state.selected - 1 };
            }
            Action::None
        }
        KeyCode::Down => {
            if !state.rules.is_empty() {
                state.selected = (state.selected + 1) % state.rules.len();
            }
            Action::None
        }
        KeyCode::Char('a') => {
            state.clear_form();
            state.mode = Mode::Add;
            state.status.clear();
            state.error = None;
            Action::None
        }
        KeyCode::Char('g') => {
            toggle_selected(state, true);
            Action::None
        }
        KeyCode::Char('x') => {
            toggle_selected(state, false);
            Action::None
        }
        KeyCode::Char('r') => {
            state.refresh();
            Action::None
        }
        _ => Action::None,
    }
}

fn handle_add_key(state: &mut FirewallState, key: KeyEvent) -> Action {
    match key.code {
        KeyCode::Esc => {
            state.mode = Mode::List;
            state.status.clear();
            state.error = None;
            Action::None
        }
        KeyCode::Tab | KeyCode::Down => {
            state.focus = (state.focus + 1) % FIELD_COUNT;
            Action::None
        }
        KeyCode::BackTab | KeyCode::Up => {
            state.focus = (state.focus + FIELD_COUNT - 1) % FIELD_COUNT;
            Action::None
        }
        KeyCode::Left if state.focus == 1 => {
            state.direction_idx = (state.direction_idx + DIRECTIONS.len() - 1) % DIRECTIONS.len();
            Action::None
        }
        KeyCode::Right if state.focus == 1 => {
            state.direction_idx = (state.direction_idx + 1) % DIRECTIONS.len();
            Action::None
        }
        KeyCode::Left if state.focus == 2 => {
            state.action_idx = (state.action_idx + ACTIONS.len() - 1) % ACTIONS.len();
            Action::None
        }
        KeyCode::Right if state.focus == 2 => {
            state.action_idx = (state.action_idx + 1) % ACTIONS.len();
            Action::None
        }
        KeyCode::Left if state.focus == 3 => {
            state.protocol_idx = (state.protocol_idx + PROTOCOLS.len() - 1) % PROTOCOLS.len();
            Action::None
        }
        KeyCode::Right if state.focus == 3 => {
            state.protocol_idx = (state.protocol_idx + 1) % PROTOCOLS.len();
            Action::None
        }
        KeyCode::Enter => {
            save_new_rule(state);
            Action::None
        }
        KeyCode::Backspace => {
            match state.focus {
                0 => state.name.backspace(),
                4 => state.port.backspace(),
                _ => {}
            }
            Action::None
        }
        KeyCode::Char(c) => {
            match state.focus {
                0 => state.name.push_char(c),
                4 => state.port.push_char(c),
                _ => {}
            }
            Action::None
        }
        _ => Action::None,
    }
}

pub fn handle_key(state: &mut FirewallState, key: KeyEvent) -> Action {
    match state.mode {
        Mode::List => handle_list_key(state, key),
        Mode::Add => handle_add_key(state, key),
    }
}