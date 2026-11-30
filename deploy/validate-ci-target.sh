#!/usr/bin/env bash
# Validate configuration without connecting to a server or printing credentials.
set -euo pipefail
for name in EC2_HOST EC2_USER EC2_SSH_KEY EC2_KNOWN_HOSTS PUBLIC_ORIGIN; do
    test -n "${!name:-}" || { echo "Missing configuration: $name" >&2; exit 1; }
done
[[ "$EC2_HOST" =~ ^[A-Za-z0-9][A-Za-z0-9.-]*$ ]] || { echo 'Invalid EC2_HOST' >&2; exit 1; }
[[ "$EC2_USER" =~ ^[a-z_][a-z0-9_-]*$ ]] || { echo 'Invalid EC2_USER' >&2; exit 1; }
for name in SETUP_N8N_CONTEXT SETUP_CUSTOM_DOMAINS; do
    case "${!name:-false}" in true|false) ;; *) echo "Invalid flag: $name" >&2; exit 1;; esac
done
python3 - <<'PY'
import os
from urllib.parse import urlsplit
origin = os.environ['PUBLIC_ORIGIN']
try:
    url = urlsplit(origin)
    valid = (url.scheme in ('http', 'https') and bool(url.hostname)
             and url.username is None and url.password is None
             and url.path in ('', '/') and not url.query and not url.fragment
             and not any(character.isspace() or ord(character) < 32 for character in origin)
             and '\\' not in origin)
    _ = url.port
except ValueError:
    valid = False
if not valid:
    raise SystemExit('PUBLIC_ORIGIN must be an HTTP(S) origin, without credentials, path, query or fragment.')
PY
echo 'Deployment target configuration validated.'
