#!/usr/bin/env bash
set -euo pipefail
umask 077
revision="${1:?Recovery image revision required}"
corrected_revision="${2:-}"
[[ "$revision" =~ ^[a-f0-9]{40}$ ]] || { echo 'Invalid image revision'; exit 1; }
source_dir=$(cd "$(dirname "$0")" && pwd)
root=/opt/apps/numamatsu
test -s "$root/app.env" && test -s "$root/compose.yaml"
exec 9>"$root/deploy.lock"
flock -w 180 9
bash "$source_dir/recover-custom-domains.sh"
cd "$root"
if [ -n "$corrected_revision" ] && [ -s deployed-revision ] && [ "$(cat deployed-revision)" = "$corrected_revision" ]; then
    echo 'Corrective deployment already completed; newer application preserved.'
elif docker image inspect "numamatsu-platform:$revision" >/dev/null 2>&1; then
    previous=$(cat .env)
    printf 'NUMAMATSU_IMAGE=numamatsu-platform:%s\n' "$revision" > .env.next
    mv .env.next .env
    if ! docker compose run --rm --no-deps app /app/server migrate; then
        printf '%s\n' "$previous" > .env
        echo 'Recovery image is incompatible with the database; existing app preserved.' >&2
        exit 1
    fi
    docker compose up -d --pull never
else
    echo 'Requested recovery image is not cached; restarting the currently selected image.' >&2
    docker compose up -d --pull never
fi
curl --fail --silent --show-error --retry 20 --retry-connrefused --retry-delay 2 --max-time 10 http://127.0.0.1:8080/ >/dev/null
curl --fail --silent --show-error --retry 5 --retry-delay 2 --max-time 15 https://milacandigitalworkers.site/ >/dev/null
echo 'Primary site responded successfully after recovery.'
