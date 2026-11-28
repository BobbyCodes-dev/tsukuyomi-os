use anyhow::{bail, Result};
use std::path::Path;
use std::process::{Command, Stdio};

/// Validates a user-supplied VM name. Allows `[A-Za-z0-9 _.-]` only, length
/// 1..100, no leading `-`. Rejects path separators and `..` so a crafted
/// name can't traverse out of the VM data dir when used to build a file
/// path (e.g. `vm_dir.join(format!("{name}.qcow2"))`) or reach a shell as a
/// flag. Call this at every entry point that takes a `vm_name` from the
/// sandbox screen before using it.
fn validate_vm_name(name: &str) -> Result<()> {
    let n = name.trim();
    if n.is_empty() {
        bail!("VM name is required.");
    }
    if n.starts_with('-') {
        bail!("VM name must not start with '-' (would be parsed as a CLI flag).");
    }
    if n.len() > 100 {
        bail!("VM name too long (max 100 chars).");
    }
    if n == ".." || n.contains('/') || n.contains('\\') || n.contains("..") {
        bail!("VM name must not contain path separators or '..'.");
    }
    if !n.chars().all(|c| c.is_ascii_alphanumeric() || c == ' ' || c == '_' || c == '-' || c == '.') {
        bail!("VM name contains invalid characters (allowed: letters, digits, space, _, -, .).");
    }
    Ok(())
}

// ── Windows Sandbox ─────────────────────────────────────────────

#[cfg(windows)]
pub fn launch_windows_sandbox(mapped_folder: Option<&Path>) -> Result<()> {
    let wsb_path = crate::store::ensure_data_dir()?.join("tsukuyomi.wsb");
    let mapped = match mapped_folder {
        Some(folder) if folder.exists() => {
            // Escape the folder path for XML: replace `&`, `<`, `>` with
            // entity refs so a path containing those chars can't break out
            // of the <HostFolder> element and inject XML.
            let escaped = folder
                .display()
                .to_string()
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            format!(
                "\n    <MappedFolder>\n      <HostFolder>{escaped}</HostFolder>\n      <ReadOnly>false</ReadOnly>\n    </MappedFolder>",
            )
        }
        _ => String::new(),
    };
    let content = format!(
        "<Configuration>\n  <vGPU>Enable</vGPU>\n  <Networking>Enable</Networking>\n  <MemoryInMB>4096</MemoryInMB>\n  {mapped}\n</Configuration>"
    );
    std::fs::write(&wsb_path, content)?;
    Command::new("WindowsSandbox.exe")
        .arg(&wsb_path)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

// ── Hyper-V ─────────────────────────────────────────────────────

#[cfg(windows)]
pub fn launch_hyperv(vm_name: &str) -> Result<()> {
    validate_vm_name(vm_name)?;
    // Pass the name via env var instead of interpolating into the PowerShell
    // command string — eliminates the injection surface.
    let script = "Start-VM -Name $env:TSUKUYOMI_VM_NAME -ErrorAction Stop";
    let status = Command::new("powershell")
        .args(["-NoProfile", "-Command", script])
        .env("TSUKUYOMI_VM_NAME", vm_name)
        .status()?;
    if !status.success() {
        bail!("Start-VM failed for '{vm_name}'");
    }
    Ok(())
}

// ── VirtualBox (cross-platform) ─────────────────────────────────

pub fn launch_virtualbox(vm_name: &str) -> Result<()> {
    validate_vm_name(vm_name)?;
    Command::new("VBoxManage")
        .args(["startvm", vm_name, "--type", "gui"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

// ── QEMU/KVM (Linux) ─────────────────────────────────────────────

#[cfg(target_os = "linux")]
pub fn launch_qemu(vm_name: Option<&str>, disk_path: Option<&Path>) -> Result<()> {
    let name = vm_name.unwrap_or("TsukuyomiOS");
    validate_vm_name(name)?;
    let data_dir = crate::store::ensure_data_dir()?;
    let vm_dir = data_dir.join("vm");
    let default_disk = vm_dir.join(format!("{name}.qcow2"));
    let disk = disk_path
        .map(|p| p.to_path_buf())
        .unwrap_or(default_disk);

    if !disk.exists() {
        bail!("Disk image not found: {}. Build a VM first.", disk.display());
    }

    let disk_str = disk.to_string_lossy().to_string();
    let ram = "4096";
    let cpus = "2";

    // Check for KVM acceleration
    let has_kvm = std::path::Path::new("/dev/kvm").exists();
    let accel_args: Vec<&str> = if has_kvm {
        vec!["-enable-kvm"]
    } else {
        vec!["-accel", "tc"]
    };

    let mut args: Vec<String> = vec![
        "-name".to_string(), name.to_string(),
        "-machine".to_string(), "type=q35".to_string(),
        "-m".to_string(), ram.to_string(),
        "-smp".to_string(), format!("cpus={cpus}"),
        "-drive".to_string(), format!("file={disk_str},format=qcow2,if=virtio"),
        "-display".to_string(), "gtk".to_string(),
        "-serial".to_string(), "pty".to_string(),
    ];
    args.extend(accel_args.iter().map(|s| s.to_string()));

    Command::new("qemu-system-x86_64")
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

// ── QEMU/HVF (macOS) ────────────────────────────────────────────

#[cfg(target_os = "macos")]
pub fn launch_qemu(vm_name: Option<&str>, disk_path: Option<&Path>) -> Result<()> {
    let name = vm_name.unwrap_or("TsukuyomiOS");
    validate_vm_name(name)?;
    let data_dir = crate::store::ensure_data_dir()?;
    let vm_dir = data_dir.join("vm");
    let default_disk = vm_dir.join(format!("{name}.qcow2"));
    let disk = disk_path
        .map(|p| p.to_path_buf())
        .unwrap_or(default_disk);

    if !disk.exists() {
        bail!("Disk image not found: {}. Build a VM first.", disk.display());
    }

    let disk_str = disk.to_string_lossy().to_string();
    let ram = "4096";
    let cpus = "2";

    // Use Apple's Hypervisor.framework (`-accel hvf`) when present (Intel
    // Macs); fall back to TCG (software emulation) on Apple Silicon or
    // older Intel Macs without HVF. `qemu-system-aarch64` is the right
    // binary on Apple Silicon for native ARM VMs, but for cross-platform
    // x86 guests we still use `qemu-system-x86_64` (slower via Rosetta 2
    // on Apple Silicon, but works).
    let hvf_available = std::path::Path::new("/System/Library/Frameworks/Hypervisor.framework").exists();
    let accel_args: Vec<&str> = if hvf_available {
        vec!["-accel", "hvf"]
    } else {
        vec!["-accel", "tc"]
    };

    let mut args: Vec<String> = vec![
        "-name".to_string(), name.to_string(),
        "-machine".to_string(), "type=q35".to_string(),
        "-m".to_string(), ram.to_string(),
        "-smp".to_string(), format!("cpus={cpus}"),
        "-drive".to_string(), format!("file={disk_str},format=qcow2,if=virtio"),
        // `-display cocoa` opens a native macOS QEMU window (the GTK UI
        // doesn't exist on the macOS QEMU build). Falls back to the default
        // display backend if cocoa isn't compiled in.
        "-display".to_string(), "cocoa".to_string(),
        "-serial".to_string(), "pty".to_string(),
    ];
    args.extend(accel_args.iter().map(|s| s.to_string()));

    Command::new("qemu-system-x86_64")
        .args(&args)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
pub fn create_qemu_vm(vm_name: &str, disk_path: &Path) -> Result<()> {
    validate_vm_name(vm_name)?;
    if !disk_path.exists() {
        // Create a qcow2 disk image
        let disk_str = disk_path.to_string_lossy().to_string();
        let status = Command::new("qemu-img")
            .args(["create", "-f", "qcow2", &disk_str, "8G"])
            .status()?;
        if !status.success() {
            bail!("qemu-img create failed for {disk_str}");
        }
    }
    Ok(())
}

// ── VMware (cross-platform) ─────────────────────────────────────

pub fn launch_vmware(vm_name: Option<&str>) -> Result<()> {
    let name = vm_name.unwrap_or("TsukuyomiOS");
    validate_vm_name(name)?;
    if let Some(vmrun) = which_path("vmrun") {
        let status = Command::new(vmrun)
            .args(["start", &format!("{name}.vmx"), "gui"])
            .status()?;
        if !status.success() {
            bail!("vmrun start failed for '{name}'");
        }
        Ok(())
    } else {
        bail!("vmrun not found on PATH");
    }
}

fn which_path(name: &str) -> Option<std::path::PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for ext in ["", ".exe"] {
        let candidate_name = format!("{name}{ext}");
        for dir in std::env::split_paths(&path_var) {
            let candidate = dir.join(&candidate_name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

// ── VirtualBox VM creation (cross-platform) ─────────────────────

fn run_checked(program: &str, args: &[&str]) -> Result<()> {
    let status = Command::new(program).args(args).status()?;
    if !status.success() {
        bail!("{program} {args:?} failed");
    }
    Ok(())
}

pub fn create_virtualbox_vm(vm_name: &str, disk_path: &Path) -> Result<()> {
    if !disk_path.exists() {
        bail!("Disk image not found: {}", disk_path.display());
    }

    let already_registered = Command::new("VBoxManage")
        .args(["showvminfo", vm_name])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if already_registered {
        return Ok(());
    }

    run_checked("VBoxManage", &["createvm", "--name", vm_name, "--ostype", "Linux_64", "--register"])?;
    run_checked(
        "VBoxManage",
        &[
            "modifyvm", vm_name, "--memory", "4096", "--cpus", "2", "--nic1", "nat", "--boot1",
            "disk", "--boot2", "none",
        ],
    )?;
    run_checked(
        "VBoxManage",
        &["storagectl", vm_name, "--name", "SATA", "--add", "sata", "--controller", "IntelAhci"],
    )?;
    let disk_str = disk_path.to_string_lossy().to_string();
    run_checked(
        "VBoxManage",
        &[
            "storageattach", vm_name, "--storagectl", "SATA", "--port", "0", "--device", "0",
            "--type", "hdd", "--medium", &disk_str,
        ],
    )?;
    Ok(())
}

// ── Dispatch ────────────────────────────────────────────────────

pub fn launch_vm(backend_id: &str, vm_name: Option<&str>, _mapped_folder: Option<&Path>) -> Result<()> {
    match backend_id {
        #[cfg(windows)]
        "windows_sandbox" => launch_windows_sandbox(mapped_folder),
        #[cfg(windows)]
        "hyperv" => launch_hyperv(vm_name.unwrap_or("TsukuyomiOS")),
        "virtualbox" => launch_virtualbox(vm_name.unwrap_or("TsukuyomiOS")),
        "vmware" => launch_vmware(vm_name),
        #[cfg(target_os = "linux")]
        "qemu" | "kvm" => launch_qemu(vm_name, None),
        #[cfg(target_os = "macos")]
        "qemu" | "hvf" => launch_qemu(vm_name, None),
        other => bail!("Launch not implemented for backend: {other}"),
    }
}