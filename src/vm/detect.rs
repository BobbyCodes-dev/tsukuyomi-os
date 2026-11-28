use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct VMBackend {
    pub id: String,
    pub name: String,
    pub available: bool,
    pub reason: String,
}

fn which(name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for ext in ["", ".exe", ".cmd", ".bat"] {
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

// ── Windows-specific detection ──────────────────────────────────

#[cfg(windows)]
fn windows_edition() -> String {
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-WindowsEdition -Online).Edition"])
        .output();
    match output {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim().to_string(),
        Err(_) => String::new(),
    }
}

#[cfg(windows)]
fn has_feature(feature: &str) -> bool {
    let cmd = format!("(Get-WindowsOptionalFeature -FeatureName {feature} -Online).State");
    match Command::new("powershell").args(["-NoProfile", "-Command", &cmd]).output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).contains("Enabled"),
        Err(_) => false,
    }
}

#[cfg(windows)]
fn detect_windows_only_backends() -> Vec<VMBackend> {
    let edition = windows_edition();
    let pro_editions = matches!(edition.as_str(), "Professional" | "Enterprise" | "Education");

    let (sandbox_available, sandbox_reason) = if pro_editions {
        if which("WindowsSandbox.exe").is_some() {
            if has_feature("Containers-DisposableClientVM") {
                (true, "Available".to_string())
            } else {
                (false, "Windows Sandbox feature not enabled".to_string())
            }
        } else {
            (false, "Windows Sandbox executable not found".to_string())
        }
    } else {
        (false, format!("Windows {edition} does not include Windows Sandbox"))
    };

    let (hyperv_available, hyperv_reason) = if pro_editions {
        if has_feature("Microsoft-Hyper-V-All") {
            (true, "Available".to_string())
        } else {
            (false, "Hyper-V feature not enabled".to_string())
        }
    } else {
        (false, format!("Windows {edition} does not include Hyper-V"))
    };

    vec![
        VMBackend {
            id: "windows_sandbox".to_string(),
            name: "Windows Sandbox".to_string(),
            available: sandbox_available,
            reason: sandbox_reason,
        },
        VMBackend {
            id: "hyperv".to_string(),
            name: "Hyper-V".to_string(),
            available: hyperv_available,
            reason: hyperv_reason,
        },
    ]
}

// ── Linux-specific detection ────────────────────────────────────

#[cfg(target_os = "linux")]
fn has_kvm_support() -> (bool, String) {
    // Check for /dev/kvm
    if std::path::Path::new("/dev/kvm").exists() {
        // Check if KVM is actually usable
        if let Ok(output) = Command::new("lscpu").arg("--virt").output() {
            let virt = String::from_utf8_lossy(&output.stdout).trim().to_string();
            if virt.contains("KVM") || virt.contains("HVM") {
                return (true, "KVM acceleration available".to_string());
            }
        }
        return (true, "KVM device present (/dev/kvm)".to_string());
    }
    (false, "KVM not available — install qemu-kvm + enable virtualization in BIOS".to_string())
}

#[cfg(target_os = "linux")]
fn detect_linux_only_backends() -> Vec<VMBackend> {
    let (kvm_available, kvm_reason) = has_kvm_support();

    vec![
        VMBackend {
            id: "kvm".to_string(),
            name: "KVM/QEMU (native)".to_string(),
            available: kvm_available,
            reason: kvm_reason,
        },
    ]
}

/// macOS uses Apple's Hypervisor.framework (`-accel hvf` in QEMU) instead of
/// KVM. We detect it by checking whether the HVF entitlement is available —
/// in practice, just probe for `qemu-system-x86_64` (already done cross-
/// platform below) and report HVF support status separately so the user
/// knows whether QEMU will run accelerated or fall back to TCG.
#[cfg(target_os = "macos")]
fn detect_macos_only_backends() -> Vec<VMBackend> {
    // Hypervisor.framework is available on macOS 10.10+ on Intel Macs with
    // the HVF entitlement. Apple Silicon Macs don't support x86 HVF (they
    // use Rosetta 2 or ARM-native QEMU), so we just report status without
    // probing the framework directly (no clean CLI check exists).
    let hvf_available = std::path::Path::new("/System/Library/Frameworks/Hypervisor.framework").exists();
    let hvf_reason = if hvf_available {
        "Hypervisor.framework present — QEMU can use -accel hvf for native speed".to_string()
    } else {
        "Hypervisor.framework not found — QEMU will fall back to TCG (slower)".to_string()
    };
    vec![VMBackend {
        id: "hvf".to_string(),
        name: "Hypervisor.framework (QEMU HVF)".to_string(),
        available: hvf_available,
        reason: hvf_reason,
    }]
}

// ── Cross-platform detection ────────────────────────────────────

pub fn detect_backends() -> Vec<VMBackend> {
    let mut backends: Vec<VMBackend> = Vec::new();

    #[cfg(windows)]
    {
        backends.extend(detect_windows_only_backends());
    }

    #[cfg(target_os = "linux")]
    {
        backends.extend(detect_linux_only_backends());
    }

    #[cfg(target_os = "macos")]
    {
        backends.extend(detect_macos_only_backends());
    }

    // VirtualBox — cross-platform
    let vbox_available = which("VBoxManage").is_some();
    let vbox_reason = if vbox_available {
        "VirtualBox found"
    } else {
        "VirtualBox not installed (download from virtualbox.org)"
    }
    .to_string();
    backends.push(VMBackend {
        id: "virtualbox".to_string(),
        name: "VirtualBox".to_string(),
        available: vbox_available,
        reason: vbox_reason,
    });

    // VMware — cross-platform
    let vmware_available = which("vmrun").is_some() || which("vmplayer").is_some();
    let vmware_reason = if vmware_available { "VMware found" } else { "VMware not installed" }.to_string();
    backends.push(VMBackend {
        id: "vmware".to_string(),
        name: "VMware".to_string(),
        available: vmware_available,
        reason: vmware_reason,
    });

    // QEMU — cross-platform (on Linux without KVM / macOS without HVF it
    // still works via TCG, just slower). Name reflects the platform's
    // preferred accelerator.
    let qemu_available = which("qemu-system-x86_64").is_some();
    #[cfg(target_os = "linux")]
    let qemu_name = "QEMU/KVM";
    #[cfg(target_os = "macos")]
    let qemu_name = "QEMU/HVF";
    #[cfg(windows)]
    let qemu_name = "QEMU (TCG)";
    let qemu_reason = if qemu_available { "QEMU found".to_string() } else { "QEMU not installed".to_string() };
    backends.push(VMBackend {
        id: "qemu".to_string(),
        name: qemu_name.to_string(),
        available: qemu_available,
        reason: qemu_reason,
    });

    backends
}

pub fn choose_backend(backends: &[VMBackend], prefer: Option<&str>) -> Option<VMBackend> {
    let mut order: Vec<&str> = Vec::new();
    if let Some(p) = prefer {
        order.push(p);
    }

    #[cfg(windows)]
    {
        order.extend(["windows_sandbox", "hyperv", "kvm", "virtualbox", "vmware", "qemu"]);
    }
    #[cfg(target_os = "linux")]
    {
        order.extend(["kvm", "virtualbox", "vmware", "qemu"]);
    }
    #[cfg(target_os = "macos")]
    {
        // On macOS prefer HVF-accelerated QEMU, then VirtualBox/VMware,
        // then plain QEMU (TCG).
        order.extend(["hvf", "virtualbox", "vmware", "qemu"]);
    }

    for id in order {
        if let Some(b) = backends.iter().find(|b| b.id == id) {
            if b.available {
                return Some(b.clone());
            }
        }
    }
    None
}

pub fn suggest_action(backends: &[VMBackend]) -> String {
    #[cfg(windows)]
    {
        let edition = windows_edition();
    }

    if let Some(chosen) = choose_backend(backends, None) {
        return format!("Best available backend: {}. Press Enter to launch.", chosen.name);
    }

    #[cfg(windows)]
    {
        if edition == "Home" {
            return "Windows Home detected. Install VirtualBox (virtualbox.org) to run Tsukuyomi OS in a sandboxed VM.".to_string();
        }
        return "No VM backend found. Install VirtualBox, VMware, or QEMU, or enable Windows Sandbox/Hyper-V.".to_string();
    }

    #[cfg(target_os = "linux")]
    {
        "No VM backend found. Install qemu-kvm + libvirt, VirtualBox, or VMware for VM sandbox functionality.".to_string()
    }

    #[cfg(target_os = "macos")]
    {
        "No VM backend found. Install QEMU (`brew install qemu`), VirtualBox, or VMware Fusion for VM sandbox functionality.".to_string()
    }
}