#!/usr/bin/env bash
set -euo pipefail
# Preserve all existing virtual hosts, including n8n. Only add managed TLS policy.
command -v caddy >/dev/null || { echo 'Caddy is required for custom-domain HTTPS.' >&2; exit 1; }
source_dir=$(cd "$(dirname "$0")" && pwd)
staging_dir=$(mktemp -d)
trap 'rmdir "$staging_dir" 2>/dev/null || true' EXIT
sudo cp /etc/caddy/Caddyfile "$staging_dir/Caddyfile.original"
sudo chmod 644 "$staging_dir/Caddyfile.original"
python3 - "$staging_dir/Caddyfile.original" "$staging_dir/Caddyfile.next" <<'PY'
import pathlib,sys
text=pathlib.Path(sys.argv[1]).read_text()
policy='on_demand_tls {\n        ask http://127.0.0.1:8080/api/v1/domains/allow-tls\n    }'
if 'on_demand_tls' in text:
    if 'ask http://127.0.0.1:8080/api/v1/domains/allow-tls' not in text:
        raise SystemExit('Existing on-demand TLS policy requires manual review; configuration unchanged.')
else:
    # Global options block, when present, is the first non-comment token.
    lines=text.splitlines(keepends=True)
    offset=0
    for line in lines:
        if not line.strip() or line.lstrip().startswith('#'):
            offset+=len(line)
        else:
            break
    if text[offset:].startswith('{'):
        text=text[:offset+1]+'\n    '+policy+'\n'+text[offset+1:]
    else:
        text='{\n    '+policy+'\n}\n\n'+text
managed='import /etc/caddy/numamatsu-domains.caddy'
if managed not in text:
    text+='\n'+managed+'\n'
# Replace only the old Numamatsu catch-all HTTP rejection, preserving named sites.
text=text.replace('respond "Acesse https://numamatsu.site" 421','redir https://{host}{uri} 308')
pathlib.Path(sys.argv[2]).write_text(text)
PY
sudo install -m 644 "$source_dir/numamatsu-domains.caddy" /etc/caddy/numamatsu-domains.caddy
sudo caddy validate --config "$staging_dir/Caddyfile.next" --adapter caddyfile
sudo cp -p /etc/caddy/Caddyfile "/etc/caddy/Caddyfile.before-domains-$(date -u +%Y%m%d-%H%M%S)"
sudo install -m 644 "$staging_dir/Caddyfile.next" /etc/caddy/Caddyfile
if ! sudo systemctl reload caddy; then
    sudo install -m 644 "$staging_dir/Caddyfile.original" /etc/caddy/Caddyfile
    sudo systemctl reload caddy
    echo 'Caddy configuration restored after reload failure.' >&2
    exit 1
fi
echo 'Custom-domain HTTPS configured; existing virtual hosts preserved.'
