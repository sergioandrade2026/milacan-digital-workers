#!/usr/bin/env bash
set -euo pipefail

# Configure TLS first; switch the application only after HTTPS is reachable.
config="${1:-$HOME/Caddyfile}"
test -f "$config"
test -f "$HOME/projeto/platform.env"
if ! command -v caddy >/dev/null; then
    sudo apt-get update
    sudo apt-get install -y debian-keyring debian-archive-keyring apt-transport-https curl gnupg
    curl -fsSL https://dl.cloudsmith.io/public/caddy/stable/gpg.key | sudo gpg --dearmor --yes -o /usr/share/keyrings/caddy-stable-archive-keyring.gpg
    curl -fsSL https://dl.cloudsmith.io/public/caddy/stable/debian.deb.txt | sudo tee /etc/apt/sources.list.d/caddy-stable.list >/dev/null
    sudo chmod o+r /usr/share/keyrings/caddy-stable-archive-keyring.gpg /etc/apt/sources.list.d/caddy-stable.list
    sudo apt-get update
    sudo apt-get install -y caddy
fi
sudo install -m 644 "$(dirname "$0")/numamatsu-domains.caddy" /etc/caddy/numamatsu-domains.caddy
sudo caddy validate --config "$config" --adapter caddyfile
sudo cp -p /etc/caddy/Caddyfile "/etc/caddy/Caddyfile.before-numamatsu-$(date -u +%Y%m%d-%H%M%S)"
sudo install -m 644 "$config" /etc/caddy/Caddyfile
sudo systemctl enable --now caddy
sudo systemctl reload caddy
if sudo ufw status | grep -q '^Status: active'; then
    sudo ufw allow 80/tcp
    sudo ufw allow 443/tcp
fi
curl --fail --silent --show-error --retry 12 --retry-all-errors --retry-delay 5 --max-time 10 --output /dev/null https://milacandigitalworkers.site/
backup="$HOME/projeto/platform.env.before-https-$(date -u +%Y%m%d-%H%M%S)"
cp -p "$HOME/projeto/platform.env" "$backup"
python3 - <<'PY'
from pathlib import Path
path = Path.home() / 'projeto/platform.env'
values = {'IP': '127.0.0.1', 'PORT': '8080', 'NUMAMATSU_ORIGIN': 'https://milacandigitalworkers.site'}
lines = path.read_text().splitlines()
updated = []
for line in lines:
    key = line.split('=', 1)[0]
    updated.append(f'{key}={values.pop(key)}' if key in values else line)
updated.extend(f'{key}={value}' for key, value in values.items())
path.write_text('\n'.join(updated) + '\n')
PY
sudo systemctl restart numamatsu-direct
if ! curl --fail --silent --show-error --retry 5 --retry-connrefused --retry-delay 1 --max-time 10 --output /dev/null https://milacandigitalworkers.site/; then
    cp -p "$backup" "$HOME/projeto/platform.env"
    sudo systemctl restart numamatsu-direct
    echo 'Falha na verificacao; configuracao da aplicacao restaurada.' >&2
    exit 1
fi
sudo systemctl is-active numamatsu-direct caddy
printf 'HTTPS ativo: https://milacandigitalworkers.site; aplicacao restrita a 127.0.0.1:8080.\n'
