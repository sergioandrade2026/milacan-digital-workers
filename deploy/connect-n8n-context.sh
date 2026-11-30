#!/usr/bin/env bash
# Attach only the verified local n8n container; never change its credentials or restart it.
set -euo pipefail
network=milacan-context
docker network inspect "$network" >/dev/null 2>&1 || { echo 'Context network is not available; use the HTTPS API URL.' >&2; exit 1; }
mapfile -t containers < <(docker ps --quiet --no-trunc)
((${#containers[@]})) || { echo 'No running n8n container found; use the HTTPS API URL.' >&2; exit 1; }
selected=$(docker inspect "${containers[@]}" | python3 -c '
import json,re,sys
from urllib.parse import urlsplit
found=[]
for container in json.load(sys.stdin):
    config=container.get("Config",{})
    if not re.search(r"(?:^|/)n8nio/n8n(?::|@|$)",config.get("Image","")):
        continue
    env=dict(value.split("=",1) for value in config.get("Env",[]) if "=" in value)
    matches=False
    for key in ("N8N_HOST","N8N_EDITOR_BASE_URL","WEBHOOK_URL"):
        value=env.get(key,"")
        try:
            matches |= urlsplit(value if "://" in value else "https://"+value).hostname=="n8n.milacandigitalworkers.site"
        except ValueError:
            pass
    if matches:
        found.append(container)
if len(found)!=1:
    sys.exit("Expected one official n8n container for n8n.milacandigitalworkers.site. No network change was made.")
container=found[0]
if not re.fullmatch(r"[a-f0-9]{64}",container.get("Id","")):
    sys.exit("Invalid container ID.")
print(container["Id"] if "milacan-context" not in container.get("NetworkSettings",{}).get("Networks",{}) else "connected")
')
if [ "$selected" != connected ]; then
    docker network connect "$network" "$selected"
fi
echo 'n8n can reach the context API at http://milacan-platform:8080.'
