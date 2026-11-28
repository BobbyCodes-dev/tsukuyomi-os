#!/usr/bin/env bash
set -euo pipefail

# Tsukuyomi OS — one-command setup for both components.
#
#   ./setup.sh              build + install everything (shell + dashboard)
#   ./setup.sh --shell      terminal shell only
#   ./setup.sh --dashboard  intel dashboard only
#
# - Shell:     cargo build --release, binary installed to ~/.local/bin/tsukuyomi
# - Dashboard: npm install + production build in dashboard/ (node 18+ required)

SHELL=1
DASHBOARD=1

for arg in "$@"; do
  case "$arg" in
    --shell)    SHELL=1;    DASHBOARD=0 ;;
    --dashboard) SHELL=0;   DASHBOARD=1 ;;
    -h|--help)
      grep '^#' "$0" | sed 's/^# \{0,1\}//'
      exit 0
      ;;
    *)
      echo "unknown option: $arg (try --help)" >&2
      exit 1
      ;;
  esac
done

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

if [ "$SHELL" -eq 1 ]; then
  echo "==> [1/2] Terminal shell (Rust)"
  (cd "$ROOT_DIR" && ./install.sh)
fi

if [ "$DASHBOARD" -eq 1 ]; then
  echo "==> [2/2] Intel dashboard (Next.js)"
  if ! command -v node >/dev/null 2>&1; then
    echo "ERROR: node not found. Install Node.js 18+ (https://nodejs.org) and re-run." >&2
    exit 1
  fi
  (cd "$ROOT_DIR/dashboard" && npm install && npm run build)
  echo "    Dashboard built. Launch it with 'tsukuyomi osint' or the OSINT entry in the shell's app menu."
fi

echo "==> Setup complete."
