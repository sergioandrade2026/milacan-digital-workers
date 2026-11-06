#!/usr/bin/env bash
set -euo pipefail
umask 077
root=/opt/apps/numamatsu
source_dir=$(cd "$(dirname "$0")" && pwd)
sudo test -d "$root/data/core"
if [ "${NUMAMATSU_DEPLOY_LOCK_HELD:-0}" != 1 ]; then
    exec 9>"$root/deploy.lock"
    flock -w 180 9
fi
status=$(mktemp)
trap 'unlink "$status"' EXIT
if bash "$source_dir/configure-custom-domains.sh"; then
    enabled=true
else
    enabled=false
fi
python3 - "$status" "$enabled" <<'PY'
import json,sys,time
with open(sys.argv[1],'w') as output:
    json.dump({'enabled':sys.argv[2]=='true','checked_at':int(time.time())},output)
PY
sudo install -o 10001 -g 10001 -m 600 "$status" "$root/data/core/custom-domain-tls.json.next"
sudo mv "$root/data/core/custom-domain-tls.json.next" "$root/data/core/custom-domain-tls.json"
if [ "$enabled" != true ]; then
    echo 'Automatic HTTPS not activated; the previous proxy and current application were preserved.' >&2
    exit 1
fi
echo 'Automatic HTTPS is ready for verified portfolio domains.'
