#!/usr/bin/env bash
set -euo pipefail
# Incident recovery: restore the pre-custom-domain proxy without touching other sites.
command -v caddy >/dev/null || { echo 'Caddy unavailable; proxy recovery skipped.' >&2; exit 0; }
current=/etc/caddy/Caddyfile
if ! sudo test -f "$current"; then
    echo 'Caddyfile unavailable; proxy recovery skipped.' >&2
    exit 0
fi
if ! sudo grep -Eq 'numamatsu-domains\.caddy|ask http://127\.0\.0\.1:8080/api/v1/domains/allow-tls' "$current"; then
    sudo caddy validate --config "$current" --adapter caddyfile
    if ! sudo systemctl is-active --quiet caddy; then sudo systemctl start caddy; fi
    exit 0
fi
backup=""
while IFS= read -r candidate; do
    if ! sudo grep -Eq 'numamatsu-domains\.caddy|ask http://127\.0\.0\.1:8080/api/v1/domains/allow-tls' "$candidate"; then
        backup="$candidate"
        break
    fi
done < <(sudo find /etc/caddy -maxdepth 1 -type f -name 'Caddyfile.before-domains-*' | sort -r)
if [ -z "$backup" ]; then
    echo 'No pre-custom-domain backup found; existing proxy preserved.' >&2
    exit 0
fi
sudo caddy validate --config "$backup" --adapter caddyfile
recovery="/etc/caddy/Caddyfile.before-recovery-$(date -u +%Y%m%d-%H%M%S)"
sudo cp -p "$current" "$recovery"
sudo install -m 644 "$backup" "$current"
if sudo systemctl is-active --quiet caddy; then
    if ! sudo systemctl reload caddy; then
        sudo install -m 644 "$recovery" "$current"
        sudo systemctl reload caddy || true
        echo 'Proxy recovery failed; previous configuration restored.' >&2
        exit 1
    fi
else
    if ! sudo systemctl start caddy; then
        sudo install -m 644 "$recovery" "$current"
        echo 'Caddy could not start; previous configuration restored.' >&2
        exit 1
    fi
fi
echo "Pre-custom-domain Caddy configuration restored from $backup."
