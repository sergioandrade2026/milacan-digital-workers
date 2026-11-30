#!/usr/bin/env bash
# Restore n8n's initial owner registration without deleting volumes or other apps.
set -euo pipefail
umask 077
command -v python3 >/dev/null
command -v docker >/dev/null
docker info >/dev/null 2>&1 || { echo 'Docker is not accessible to the deployment user.' >&2; exit 1; }
mapfile -t containers < <(docker ps --quiet --no-trunc)
((${#containers[@]})) || { echo 'No running Docker containers found.' >&2; exit 1; }
# Inspect locally. Only matching container IDs leave the parser, never environment values.
selected=$(docker inspect "${containers[@]}" | python3 -c '
import json,re,sys
from urllib.parse import urlsplit
expected="n8n.milacandigitalworkers.site"
found=[]
for c in json.load(sys.stdin):
    config=c.get("Config",{})
    if not re.search(r"(?:^|/)n8nio/n8n(?::|@|$)",config.get("Image","")):
        continue
    env=dict(x.split("=",1) for x in config.get("Env",[]) if "=" in x)
    matches=False
    for key in ("N8N_HOST","N8N_EDITOR_BASE_URL","WEBHOOK_URL"):
        value=env.get(key,"")
        try:
            host=urlsplit(value if "://" in value else "https://"+value).hostname
        except ValueError:
            continue
        matches |= host==expected
    for value in (config.get("Labels") or {}).values():
        matches |= bool(re.search(r"Host\([`\x27\"]n8n\.numamatsu\.site[`\x27\"]\)",value))
    if matches:
        found.append(c["Id"])
if len(found)!=1:
    sys.exit("Expected exactly one official n8n container configured for n8n.milacandigitalworkers.site; found "+str(len(found))+". Nothing was reset.")
print(found[0])
')
[[ "$selected" =~ ^[a-f0-9]{64}$ ]] || { echo 'Invalid container ID.' >&2; exit 1; }
echo 'Resetting initial owner registration for n8n.milacandigitalworkers.site.'
docker exec "$selected" n8n user-management:reset
docker restart "$selected" >/dev/null
# Verify locally rather than exposing the service or disabling TLS on the public site.
for attempt in $(seq 1 30); do
    if docker exec "$selected" node -e '
const http=require("http");
const base=(process.env.N8N_PATH||"/").replace(/\/$/,"");
const req=http.get({hostname:"127.0.0.1",port:process.env.N8N_PORT||5678,path:base+"/rest/settings",timeout:3000},res=>{
 let data="";res.on("data",chunk=>data+=chunk);res.on("end",()=>{
  try{const settings=JSON.parse(data);process.exit(res.statusCode===200&&settings.data?.userManagement?.showSetupOnFirstLoad===true?0:1)}catch{process.exit(1)}
 });
});req.on("error",()=>process.exit(1));req.on("timeout",()=>{req.destroy();process.exit(1)});
' >/dev/null 2>&1; then
        echo 'Verified: n8n is ready to register a new owner at https://n8n.milacandigitalworkers.site/setup'
        exit 0
    fi
    sleep 2
done
echo 'Reset command completed, but initial registration could not be verified. Inspect n8n on the server.' >&2
exit 1
