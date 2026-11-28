#!/usr/bin/env bash
set -euo pipefail

# Tsukuyomi OS — cross-platform install script (Linux + macOS)
# Installs the binary to ~/.local/bin and sets up data directories.
# Data dir layout matches what the app itself uses (see src/store/mod.rs):
#   Linux:  ~/.local/share/TsukuyomiOS, ~/.config/TsukuyomiOS
#   macOS:   ~/Library/Application Support/TsukuyomiOS, ~/Library/Preferences/TsukuyomiOS

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BINARY_NAME="tsukuyomi"
INSTALL_DIR="${HOME}/.local/bin"

OS="$(uname -s)"
case "${OS}" in
    Linux*)
        DATA_DIR="${HOME}/.local/share/TsukuyomiOS"
        CONFIG_DIR="${HOME}/.config/TsukuyomiOS"
        PLATFORM_LABEL="Linux"
        ;;
    Darwin*)
        DATA_DIR="${HOME}/Library/Application Support/TsukuyomiOS"
        CONFIG_DIR="${HOME}/Library/Preferences/TsukuyomiOS"
        PLATFORM_LABEL="macOS"
        ;;
    *)
        echo "[✗] Unsupported OS: ${OS}. This installer is for Linux and macOS."
        echo "    On Windows, download tsukuyomi.exe from the release page and run it directly."
        exit 1
        ;;
esac

echo "=== Tsukuyomi OS — ${PLATFORM_LABEL} Installer ==="
echo ""

# Create directories
mkdir -p "${INSTALL_DIR}" "${DATA_DIR}/tools" "${DATA_DIR}/vm" "${CONFIG_DIR}"
echo "[✓] Created data directories:"
echo "    ${DATA_DIR}"
echo "    ${CONFIG_DIR}"

# Build if binary doesn't exist
BINARY_PATH="${SCRIPT_DIR}/target/release/${BINARY_NAME}"
VIEWER_PATH="${SCRIPT_DIR}/target/release/tsukuyomi-view"
if [[ ! -f "${BINARY_PATH}" || ! -f "${VIEWER_PATH}" ]]; then
    echo ""
    echo "[*] Binaries not found, building from source..."
    cd "${SCRIPT_DIR}"
    cargo build --release
fi

if [[ ! -f "${BINARY_PATH}" ]]; then
    echo "[✗] Build failed — binary not found at ${BINARY_PATH}"
    exit 1
fi

# Install binary
cp "${BINARY_PATH}" "${INSTALL_DIR}/${BINARY_NAME}"
chmod +x "${INSTALL_DIR}/${BINARY_NAME}"
echo "[✓] Installed binary to ${INSTALL_DIR}/${BINARY_NAME}"

# Install native viewer (web module windows, e.g. OSINT dashboard)
if [[ -f "${VIEWER_PATH}" ]]; then
    cp "${VIEWER_PATH}" "${INSTALL_DIR}/tsukuyomi-view"
    chmod +x "${INSTALL_DIR}/tsukuyomi-view"
    echo "[✓] Installed native viewer to ${INSTALL_DIR}/tsukuyomi-view"
else
    echo "[!] tsukuyomi-view was not built — web modules will open in the default browser."
    echo "    On Linux this needs: sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev"
fi

# Check PATH
case ":${PATH}:" in
    *":${INSTALL_DIR}:"*)
        echo "[✓] ${INSTALL_DIR} is already in PATH"
        ;;
    *)
        echo ""
        echo "[!] ${INSTALL_DIR} is NOT in your PATH"
        echo "    Add this line to your shell rc file (~/.bashrc, ~/.zshrc, or equivalent):"
        echo '    export PATH="$HOME/.local/bin:$PATH"'
        echo "    Then run 'source ~/.bashrc' (or your shell's equivalent) or restart your terminal."
        echo ""
        # NOTE: We deliberately do NOT auto-modify the user's shell rc file.
        # Silently appending to ~/.bashrc / ~/.zshrc is intrusive and some
        # users actively dislike it; the printed instruction above is enough.
        ;;
esac

# Check for optional dependencies
echo ""
echo "=== Optional Dependencies ==="

check_dep() {
    local dep="$1"
    local install_hint="$2"
    if command -v "${dep}" &>/dev/null; then
        echo "[✓] ${dep} — installed"
    else
        echo "[ ] ${dep} — not found (${install_hint})"
    fi
}

check_dep "curl" "required for tool downloads (bundled on macOS)"

if [[ "${PLATFORM_LABEL}" == "Linux" ]]; then
    check_dep "nmap" "for network scanning: apt install nmap"
    check_dep "ufw" "for firewall management: apt install ufw"
    check_dep "rsync" "for backups: apt install rsync"
    check_dep "qemu-system-x86_64" "for VM sandbox: apt install qemu-system-x86"
    check_dep "virsh" "for libvirt VM management: apt install libvirt-clients"
else
    # macOS — Homebrew hints. softwareupdate is bundled by default.
    check_dep "brew" "for Homebrew updates + installing the tools below: https://brew.sh"
    check_dep "nmap" "for network scanning: brew install nmap"
    check_dep "rsync" "for backups (macOS 13+ removed the bundled copy): brew install rsync"
    check_dep "qemu-system-x86_64" "for VM sandbox (HVF-accelerated on Intel Macs): brew install qemu"
fi

echo ""
echo "=== Installation Complete ==="
echo "Run 'tsukuyomi' to start Tsukuyomi OS"
echo ""