# Tsukuyomi OS

**Personal security-operations OS — one project, two components.**

- **Terminal shell** (repo root, Rust) — a cross-platform TUI desktop: login, app launcher,
  system health, patch tracker, backups, an encrypted credential vault, network diagnostics,
  a native VM sandbox (Windows Sandbox / Hyper-V / VirtualBox / VMware / QEMU) for isolated
  malware analysis, and an engagement → findings → report workflow for security consultants.
  Ships as a single static binary for Windows, Linux, and macOS.
- **Intel dashboard** (`dashboard/`, Next.js) — the project formerly known as **IRONSIGHT**:
  a real-time OSINT command center aggregating 50+ free sources — live intel feeds, Telegram
  channels with auto-translation, aircraft and naval tracking, missile alerts, strikes, defense
  and crypto markets, prediction markets, and satellite thermal detection — on an interactive
  theater map. No API keys, no backend: everything runs client-side.
- **Module viewer** (`viewer/`, Rust + Tauri's wry engine) — opens web modules (like the
  dashboard) in their own native frameless window. This is how Tsukuyomi OS grows: each new
  tool becomes a module entry in the desktop launcher.

## Repository map

```
src/                  terminal shell (Rust): TUI desktop, store, VM sandbox, screens
viewer/               native webview window host (Rust, wry) for web modules
dashboard/            intel dashboard (Next.js app router)
  docs/IRONSIGHT.md   the dashboard's original readme
  docs/screenshot.png dashboard screenshot
docs/SHELL.md         standalone copy of the shell documentation
install.sh            shell installer (Linux + macOS) → ~/.local/bin/tsukuyomi
uninstall.sh          shell uninstaller (--nuke / --keep-data)
scripts/              Windows installers (Install-Tsukuyomi.ps1 / .bat, Nuke-*)
setup.sh              one-command setup for both components
Dockerfile            multi-stage Next.js build for the dashboard (in dashboard/)
TERMS.md              terms of service
PRIVACY.md            privacy policy
LICENSE               MIT
```

## One-command setup

```bash
git clone https://github.com/BobbyCodes-dev/tsukuyomi-os.git
cd tsukuyomi-os
./setup.sh
```

`setup.sh` builds and installs the terminal shell (via `install.sh`) and installs + builds the
intel dashboard. Use `--shell` or `--dashboard` to set up just one component.

---

## Intel dashboard

Real-time OSINT command center (formerly IRONSIGHT). 20+ RSS feeds, 27 Telegram channels with
auto-translation, live aircraft/naval tracking, missile alerts, strike monitoring, defense and
crypto markets, Polymarket prediction markets, and NASA FIRMS thermal detection — on an
interactive Leaflet theater map.

```bash
cd dashboard
npm install
npm run dev          # http://localhost:3000
```

Production build and one-command deployment with Docker:

```bash
cd dashboard
docker compose up -d     # serves on http://localhost:3002
```

No API keys and no environment variables are required — every source is free and public, and
all rendering happens client-side. See [`dashboard/docs/IRONSIGHT.md`](dashboard/docs/IRONSIGHT.md)
for the full feature list.

![Intel dashboard](dashboard/docs/screenshot.png)

---

## Modules

Tsukuyomi OS grows by adding modules. A module is an entry in the desktop launcher
(`src/screens/desktop.rs`, the `APPS` registry) that either opens an in-shell screen or
launches an external tool. Web-based modules open in a **native frameless window** via
`tsukuyomi-view` (Tauri's wry webview engine).

### OSINT Command Center (built in)

The intel dashboard is the first web module:

- **From the desktop launcher:** pick **OSINT Command Center** and press Enter. The shell
  starts the dashboard server if it is not already running, then opens the native window.
- **From any terminal:** `tsukuyomi osint` — same flow, no TUI login needed.
- The window is frameless: **ESC** or **Ctrl+Q** closes it; Alt+drag / Meta+drag moves it.
- The dashboard server keeps running in the background so the next launch is instant
  (reuses it on port `3178` by default).

Configuration (optional):
- `TSUKUYOMI_OSINT_DIR` — dashboard source directory (auto-detected otherwise)
- `TSUKUYOMI_OSINT_PORT` — server port (default `3178`)
- `tsukuyomi-view --bordered` — draw window decorations (default is frameless)

If `tsukuyomi-view` is not installed, the dashboard opens in your default browser instead.
On Linux the native window needs `libwebkit2gtk-4.1-dev` and `libgtk-3-dev` at build time
(`sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev`).

### REE — Reverse Engineering (stub)

The REE engine (binary patching for .NET/JAR/APK/ASAR) is listed in the launcher; its CLI
integration lands in a future release. Engine lives at
[`BobbyCodes-dev/REE`](https://github.com/BobbyCodes-dev/REE).

### Adding a module

1. Add an `AppEntry` to `APPS` in `src/screens/desktop.rs` (name, description, icon, category).
2. Add a match arm in `launch_selected` that starts your tool and, for web UIs, opens
   `tsukuyomi-view --url http://127.0.0.1:<port>` (see `src/modules.rs` for the pattern).
3. Rebuild. The launcher renders the new entry automatically — more tools, more options.

---

## Terminal shell

### Quick install (Linux / macOS)

```bash
git clone https://github.com/BobbyCodes-dev/tsukuyomi-os.git
cd tsukuyomi-os
./install.sh
```

The install script builds the binary with `cargo build --release`, installs it to
`~/.local/bin/tsukuyomi`, creates the data directories, adds `~/.local/bin` to your PATH if
needed, and checks for optional dependencies (`nmap`, `ufw`, `rsync`, `qemu`).

First launch creates your local account and data directory. There are no default credentials
on the Rust shell; the Python TUI heritage used `admin` / `changeme` — if you are migrating
from that version, create a fresh account on first run.

### Windows

1. Download `tsukuyomi.exe` from the release page.
2. Place it anywhere (for example, `C:\Tools`).
3. Double-click it, or run `tsukuyomi.exe` from a terminal.

First launch creates your local account and data directory (`%LOCALAPPDATA%\TsukuyomiOS`).

---

## What it does

Tsukuyomi OS gives security consultants and sysadmins one local interface for day-to-day tools, all behind a single login.

### Core
- Username/password login with a local SQLite database and Argon2 password hashing
- TUI desktop with a categorized app launcher
- Top bar showing OS name, username, role, and live clock/timezone
- Local settings stored in:
  - **Windows:** `%LOCALAPPDATA%\TsukuyomiOS\settings.json`
  - **Linux:** `~/.local/share/TsukuyomiOS/settings.json`
  - **macOS:** `~/Library/Application Support/TsukuyomiOS/settings.json`
- Terminal, browser, and file manager launchers (cross-platform: `xdg-open` on Linux, `open` on macOS, `cmd /C start` on Windows)

### System & Productivity
- **System Health** — CPU/RAM/disk usage and service start/stop/restart
  - Windows: Windows services via PowerShell
  - Linux: systemd services via `systemctl`, CPU from `/proc/stat`, RAM from `/proc/meminfo`
  - macOS: `launchd` services via `launchctl`, CPU from `top`, RAM from `sysctl`/`vm_stat`
- **Patch Tracker** — pending system updates
  - Windows: `PSWindowsUpdate` PowerShell module
  - Linux: `apt list --upgradable`, `dnf check-update`, or `pacman -Qu`
  - macOS: `softwareupdate --list` and `brew outdated` (Homebrew)
- **Backup Manager** — named backup jobs with on-demand runs and pass/fail history
  - Windows: `robocopy /MIR`
  - Linux & macOS: `rsync -a --delete`
- **Credential Vault** — encrypted local secrets (AES-256-GCM, key derived from your login password via Argon2)

### Network
- **Quick Connect** — saved SSH/RDP bookmarks, optionally backed by the Credential Vault
- **Asset Inventory** — track machines and run on-demand reachability checks
- **Network Diagnostics** — single-host ping, traceroute, port check, and interface stats
- **Remote Support** — launch consensual RustDesk sessions; host mode or connect-by-ID

### Security Workflow

These tools are hidden on the desktop launcher by default. Enable **Show Security Tools** in Settings to reveal them. When hidden, the desktop shows a hint reminding you where to enable them.

- **Tsukuyomi Sandbox** — launch VM environments:
  - Windows: Windows Sandbox, Hyper-V, VirtualBox, VMware
  - Linux: QEMU/KVM, VirtualBox, VMware (automated Alpine VM provisioning)
  - macOS: QEMU with Hypervisor.framework (`-accel hvf`), VirtualBox, VMware
- **Firewall Rule Manager** — view and manage firewall rules
  - Windows: Windows Defender Firewall via PowerShell (`Get-NetFirewallRule`, etc.)
  - Linux: `ufw` (preferred) or `iptables` fallback
  - macOS: `pfctl -sr` (read-only listing; mutation requires manual `/etc/pf.conf` editing — see the in-app message for details)
- **Engagement Tracker** — record client, scope, dates, status, and invoice reference
- **Scan Request Log** — log authorized scan requests tied to an engagement
- **OSINT Notes** — simple manual notes per engagement
- **Findings / Report Builder** — engagement-linked findings with severity/status, markdown preview, and file export
- **Evidence Vault** — text-only encrypted evidence entries using the same AES-GCM vault as credentials
- **CVE Lookup** — manual CVE entries with optional NVD API refresh; offline-first

## Install — Linux

### Quick install (from source)

```bash
git clone https://github.com/BobbyCodes-dev/tsukuyomi-os.git
cd tsukuyomi-os
./install.sh
```

The install script will:
1. Build the binary with `cargo build --release`
2. Install it to `~/.local/bin/tsukuyomi`
3. Create data directories (`~/.local/share/TsukuyomiOS`, `~/.config/TsukuyomiOS`)
4. Add `~/.local/bin` to your PATH if needed
5. Check for optional dependencies (nmap, ufw, rsync, qemu)

### Manual build

```bash
cargo build --release
# Binary is at target/release/tsukuyomi
cp target/release/tsukuyomi ~/.local/bin/
```

### Optional dependencies

| Tool | Purpose | Install |
|------|---------|---------|
| `curl` | Tool downloads (RustDesk) | `apt install curl` |
| `nmap` | Network scanning | `apt install nmap` |
| `ufw` | Firewall management | `apt install ufw` |
| `rsync` | Backup jobs | `apt install rsync` |
| `qemu-system-x86_64` | VM sandbox | `apt install qemu-system-x86` |

## Install — macOS

### Quick install (from source)

```bash
git clone https://github.com/BobbyCodes-dev/tsukuyomi-os.git
cd tsukuyomi-os
./install.sh
```

The same `install.sh` works on Linux and macOS — it detects the platform via `uname -s` and creates the correct data directories (`~/Library/Application Support/TsukuyomiOS` on macOS, `~/.local/share/TsukuyomiOS` on Linux).

Or build manually:

```bash
cargo build --release
cp target/release/tsukuyomi ~/.local/bin/   # or anywhere in your PATH
```

First launch creates your local account and data directory (`~/Library/Application Support/TsukuyomiOS`).

### Optional dependencies (macOS)

| Tool | Purpose | Install |
|------|---------|---------|
| `brew` | Update tracking (Homebrew) + installing the tools below | https://brew.sh |
| `rsync` | Backup jobs (macOS 13+ removed the bundled copy) | `brew install rsync` |
| `qemu-system-x86_64` | VM sandbox (HVF-accelerated on Intel Macs) | `brew install qemu` |
| `nmap` | Network scanning | `brew install nmap` |
| `curl` | RustDesk download (bundled by default) | — |

### macOS notes

- **Service control** uses `launchctl kickstart`/`bootout` against the user domain (`gui/$UID/`). System-wide daemons (`/Library/LaunchDaemons`) require `sudo` and the `system/` domain — the in-app error will tell you when that's the case.
- **Firewall** is read-only on macOS: `pfctl -sr` lists the active ruleset (requires root), but Tsukuyomi OS will not programmatically add or toggle pf rules. Edit `/etc/pf.conf` manually and run `sudo pfctl -f /etc/pf.conf` to apply changes — the app surfaces this guidance in the firewall screen.
- **VMs**: on Intel Macs, QEMU uses Apple's Hypervisor.framework (`-accel hvf`) for near-native speed. On Apple Silicon, x86_64 guests run under Rosetta 2 / TCG (slower); install UTM or use `qemu-system-aarch64` for native ARM VMs (not yet wired up here).
- **Terminal/SSH/RDP**: `open -a Terminal` / `open -a iTerm` for terminal, `osascript` to run `ssh` inside Terminal.app, and `open -a "Microsoft Remote Desktop"` for RDP (fall back to `xfreerdp`/`remmina` if installed via Homebrew).

## Install — Windows

1. Download `tsukuyomi.exe` from the release page.
2. Place it anywhere you want (for example, a `C:\Tools` folder).
3. Double-click it, or run it from a terminal:

```powershell
tsukuyomi.exe
```

First launch creates your local account and data directory. There are no default credentials.

## Uninstall

### Linux

```bash
./uninstall.sh           # prompts for data removal confirmation
./uninstall.sh --nuke    # removes everything without prompting
./uninstall.sh --keep-data  # removes binary, keeps data
```

Or manually:
```bash
rm ~/.local/bin/tsukuyomi
rm -rf ~/.local/share/TsukuyomiOS ~/.config/TsukuyomiOS ~/.cache/TsukuyomiOS
```

### macOS

```bash
./uninstall.sh           # prompts for data removal confirmation
./uninstall.sh --nuke    # removes everything without prompting
./uninstall.sh --keep-data  # removes binary, keeps data
```

Or manually:
```bash
rm ~/.local/bin/tsukuyomi   # or wherever you placed the binary
rm -rf ~/Library/Application\ Support/TsukuyomiOS ~/Library/Caches/TsukuyomiOS ~/Library/Preferences/TsukuyomiOS
```

### Windows

Delete `tsukuyomi.exe` and remove `%LOCALAPPDATA%\TsukuyomiOS` if you want to remove all local data, settings, and the database.

## Building from source

### Prerequisites
- Rust toolchain (stable): https://rustup.rs
- Cargo

### Build

```bash
# Debug build
cargo build

# Release build (optimized, stripped)
cargo build --release
```

### Cross-compilation

The `.cargo/config.toml` includes targets for Windows (MSVC static CRT), Linux (GNU), and macOS. Build natively on each platform for best results — cross-compiling between them is not supported.

## Security & Privacy Notes

- The Credential Vault encryption key is derived from your login password via Argon2 and held in memory only for the duration of your session. It is zeroized on exit and never written to disk.
- Firewall, service, and VM-management actions usually require elevated privileges:
  - Windows: Administrator elevation
  - Linux: root/sudo access
- **Authorization.** The security-workflow tools (Engagement Tracker, Scan Request Log, OSINT Notes, Findings/Report Builder, Evidence Vault, CVE Lookup) and the optional offensive-tool wrappers listed under "Security Workflow" below exist to support work you are **already authorized** to perform. Tsukuyomi OS is a convenience shell for security consultants and sysadmins, not an attack framework — you are responsible for obtaining written authorization before pointing any tool at a target.
- **Optional offensive-tool wrappers.** When the "Show Security Tools" setting is enabled, the desktop launcher also surfaces wrapper screens for several third-party CLIs (hashcat, hydra, John the Ripper, reconFTW, ParamSpider, Photon, PhoneInfoga, OnionShare, Fawkes, Canarytokens, VoidAccess, Netryx, AIMap, Crunch, HashID). These wrappers invoke the locally-installed tool binary on a target you supply — Tsukuyomi OS does not bundle the tools themselves. Use them only against systems you are authorized to test, and in jurisdictions where their use is legal.

## License

MIT. See the [`LICENSE`](LICENSE) file.
