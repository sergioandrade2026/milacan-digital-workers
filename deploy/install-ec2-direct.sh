#!/usr/bin/env bash
set -euo pipefail

# First installation or update; preserves databases and uploaded images.
package="${1:-$HOME/numamatsu-linux.tar.gz}"
origin="${2:-https://milacandigitalworkers.site}"
bind_ip=0.0.0.0
if [[ "$origin" == https://* ]]; then
    bind_ip=127.0.0.1
fi
root="$HOME/projeto"
release="$root/releases/$(date -u +%Y%m%d-%H%M%S)"
test -f "$package"
mkdir -p "$release" "$root/data/core" "$root/data/portfolio"
chmod 700 "$root/data" "$root/data/core" "$root/data/portfolio"
tar -xzf "$package" -C "$release"
chmod +x "$release/server"
test -x "$release/server"

if [ ! -f "$root/platform.env" ]; then
    umask 077
    cat > "$root/platform.env" <<EOF
IP=$bind_ip
PORT=8080
NUMAMATSU_ORIGIN=$origin
NUMAMATSU_DATA_DIR=$root/data/core
NUMAMATSU_PORTFOLIO_DATA_DIR=$root/data/portfolio
NUMAMATSU_DEMO_BILLING=1
NUMAMATSU_LOCAL_MAIL=0
NUMAMATSU_REQUIRE_EMAIL_VERIFICATION=0
EOF
fi

sudo systemctl stop numamatsu-direct.service 2>/dev/null || true
ln -sfn "$release" "$root/current"
sudo tee /etc/systemd/system/numamatsu-direct.service >/dev/null <<EOF
[Unit]
Description=Numamatsu direct web server
After=network.target

[Service]
Type=simple
User=$(id -un)
Group=$(id -gn)
WorkingDirectory=$root/current
EnvironmentFile=$root/platform.env
ExecStart=$root/current/server
Restart=on-failure
RestartSec=5
UMask=0077
NoNewPrivileges=true
PrivateTmp=true
ProtectSystem=strict
ReadWritePaths=$root/data

[Install]
WantedBy=multi-user.target
EOF
sudo systemctl daemon-reload
sudo systemctl enable --now numamatsu-direct.service
sleep 2
sudo systemctl is-active numamatsu-direct.service
curl --fail --silent --output /dev/null http://127.0.0.1:8080/
printf 'Numamatsu instalada em %s\n' "$release"
