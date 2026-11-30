#!/usr/bin/env bash
set -euo pipefail
umask 077
command -v caddy >/dev/null || { echo 'Caddy is required for custom-domain HTTPS.' >&2; exit 1; }
source_dir=$(cd "$(dirname "$0")" && pwd)
staging_dir=$(mktemp -d)
candidate=""
cleanup() {
    if [ -n "$candidate" ]; then sudo unlink "$candidate" 2>/dev/null || true; fi
    find "$staging_dir" -mindepth 1 -maxdepth 1 -type f -delete
    rmdir "$staging_dir" 2>/dev/null || true
}
trap cleanup EXIT
current=/etc/caddy/Caddyfile
fragment=/etc/caddy/numamatsu-domains.caddy
changed=0
had_fragment=0
rollback() {
    trap - ERR INT TERM
    if [ "$changed" = 1 ]; then
        sudo install -o "$config_owner" -g "$config_group" -m "$config_mode" "$staging_dir/Caddyfile.original" "$current"
        if [ "$had_fragment" = 1 ]; then
            sudo install -o "$fragment_owner" -g "$fragment_group" -m "$fragment_mode" "$staging_dir/fragment.original" "$fragment"
        fi
        if ! sudo systemctl reload caddy; then
            echo 'Caddy recovery requires attention; configuration restored on disk.' >&2
            exit 1
        fi
        echo 'Custom-domain activation failed; previous Caddy configuration restored.' >&2
    fi
    exit 1
}
trap rollback ERR INT TERM
sudo systemctl is-active --quiet caddy
config_owner=$(sudo stat -c '%u' "$current")
config_group=$(sudo stat -c '%g' "$current")
config_mode=$(sudo stat -c '%a' "$current")
sudo cp "$current" "$staging_dir/Caddyfile.original"
if sudo test -f "$fragment"; then
    fragment_owner=$(sudo stat -c '%u' "$fragment")
    fragment_group=$(sudo stat -c '%g' "$fragment")
    fragment_mode=$(sudo stat -c '%a' "$fragment")
    sudo cp "$fragment" "$staging_dir/fragment.original"
    had_fragment=1
fi
sudo caddy adapt --config "$current" --adapter caddyfile --pretty > "$staging_dir/before.json"
# Validate against the staged fragment; do not change any live file yet.
cp "$source_dir/numamatsu-domains.caddy" "$staging_dir/fragment.caddy"
# Keep the candidate beside the live Caddyfile so existing relative imports resolve correctly.
candidate=$(sudo mktemp /etc/caddy/.Caddyfile.domains-check.XXXXXXXX)
sudo python3 "$source_dir/build-custom-domain-config.py" "$staging_dir/Caddyfile.original" "$candidate" "$staging_dir/fragment.caddy"
sudo python3 "$source_dir/build-custom-domain-config.py" "$staging_dir/Caddyfile.original" "$staging_dir/Caddyfile.next" "$fragment"
sudo caddy adapt --config "$candidate" --adapter caddyfile --pretty > "$staging_dir/after.json"
python3 "$source_dir/check-custom-domain-config.py" "$staging_dir/before.json" "$staging_dir/after.json" > "$staging_dir/hosts"
sudo caddy validate --config "$candidate" --adapter caddyfile
probe() {
    local host="$1"
    local code
    code=$(curl --silent --show-error --connect-timeout 5 --max-time 15 \
        --resolve "$host:443:127.0.0.1" --output /dev/null --write-out '%{http_code}' "https://$host/")
    if [ "$host" = milacandigitalworkers.site ]; then
        case "$code" in 2??|3??) ;; *) echo "Primary site is not healthy ($code)." >&2; return 1;; esac
    fi
    case "$code" in 2??|3??|401|403) printf '%s' "$code";; *) echo "Protected site check failed: $host ($code)" >&2; return 1;; esac
}
while IFS= read -r host; do
    probe "$host" > "$staging_dir/probe-$host"
done < "$staging_dir/hosts"
# An unknown name must never be authorized for certificate issuance.
code=$(curl --silent --show-error --max-time 10 --output /dev/null --write-out '%{http_code}' \
    'http://127.0.0.1:8080/api/v1/domains/allow-tls?domain=unregistered-preflight.invalid')
test "$code" = 403
sudo cp -p "$current" "/etc/caddy/Caddyfile.before-domains-$(date -u +%Y%m%d-%H%M%S)"
changed=1
sudo install -m 644 "$source_dir/numamatsu-domains.caddy" "$fragment"
sudo install -o "$config_owner" -g "$config_group" -m "$config_mode" "$staging_dir/Caddyfile.next" "$current"
sudo caddy validate --config "$current" --adapter caddyfile
sudo systemctl reload caddy
while IFS= read -r host; do
    code=$(probe "$host")
    test "$code" = "$(cat "$staging_dir/probe-$host")"
done < "$staging_dir/hosts"
changed=0
trap - ERR INT TERM
echo 'Custom-domain HTTPS activated; protected site routes, certificates and responses verified.'
