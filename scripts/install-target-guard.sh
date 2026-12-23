#!/usr/bin/env bash
# install-target-guard.sh [--remove]: user timer that runs scripts/target-guard.sh every 10 minutes (systemd --user).
# The guard limits the Cargo build folders of this checkout and its worktrees; see the head of target-guard.sh.
set -euo pipefail
ROOT=$(cd "$(dirname "$0")/.." && pwd); U=$HOME/.config/systemd/user; N=upstream-target-guard
if [ "${1:-}" = "--remove" ]; then
  systemctl --user disable --now $N.timer 2>/dev/null || true; rm -f "$U/$N.service" "$U/$N.timer"; systemctl --user daemon-reload; exit 0
fi
mkdir -p "$U"
cat > "$U/$N.service" <<EOF
[Unit]
Description=Limit the Cargo build folders of Upstream and its worktrees
[Service]
Type=oneshot
Nice=15
Environment=PATH=$HOME/.cargo/bin:/usr/local/bin:/usr/bin:/bin
ExecStart=$ROOT/scripts/target-guard.sh
EOF
cat > "$U/$N.timer" <<EOF
[Unit]
Description=Run the Upstream build-folder guard every 10 minutes
[Timer]
OnBootSec=5min
OnUnitActiveSec=10min
[Install]
WantedBy=timers.target
EOF
systemctl --user daemon-reload; systemctl --user enable --now $N.timer
systemctl --user list-timers $N.timer --no-pager
