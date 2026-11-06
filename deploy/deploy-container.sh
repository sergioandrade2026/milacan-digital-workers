#!/usr/bin/env bash
set -euo pipefail
umask 077
revision="${1:?Commit SHA required}"
package="${2:?Image archive required}"
[[ "$revision" =~ ^[a-f0-9]{40}$ ]] || { echo 'Invalid commit SHA'; exit 1; }
root=/opt/apps/numamatsu
mkdir -p "$root"
exec 9>"$root/deploy.lock"
flock -w 600 9
test -s "$root/app.env" || { echo 'Missing /opt/apps/numamatsu/app.env (DATABASE_URL)'; exit 1; }
grep -q '^DATABASE_URL=postgres' "$root/app.env" || { echo 'DATABASE_URL not configured'; exit 1; }
test -f "$package"
previous=""
if [ -s "$root/deployed-revision" ] && [ -s "$root/.env" ]; then
    previous=$(cat "$root/.env")
fi
cp "$(dirname "$0")/compose.yaml" "$root/compose.yaml"
cd "$root"
sudo mkdir -p data/core data/portfolio
sudo chown -R 10001:10001 data
sudo chmod 700 data data/core data/portfolio
docker load -i "$package"
printf 'NUMAMATSU_IMAGE=numamatsu-platform:%s\n' "$revision" > .env.next
mv .env.next .env
rollback() {
    if [ -n "$previous" ]; then
        failed=$(cat "$root/.env")
        printf '%s\n' "$previous" > "$root/.env"
        # A newer migration may make the previous binary unsafe to restart.
        if docker compose run --rm --no-deps app /app/server migrate; then
            docker compose up -d --pull never
            echo 'Deployment failed; compatible previous image restored.'
        else
            printf '%s\n' "$failed" > "$root/.env"
            docker compose up -d --pull never || true
            echo 'Previous image is incompatible with the current schema; downgrade blocked.' >&2
        fi
    else
        echo 'First deployment failed; inspect docker compose logs app.' >&2
    fi
}
trap rollback ERR
docker compose run --rm --no-deps app /app/server migrate
docker compose up -d --pull never
ready=0
for attempt in $(seq 1 60); do
    container=$(docker compose ps -q app)
    if [ -n "$container" ] && [ "$(docker inspect -f '{{.State.Health.Status}}' "$container")" = healthy ]; then
        ready=1
        break
    fi
    sleep 3
done
test "$ready" = 1
curl --fail --silent --show-error --max-time 10 http://127.0.0.1:8080/ >/dev/null
# Optional proxy setup must never trigger an application/schema downgrade.
trap - ERR
if grep -q '^NUMAMATSU_CUSTOM_DOMAIN_TLS=1$' "$root/app.env"; then
    if ! bash "$(dirname "$0")/configure-custom-domains.sh"; then
        echo 'Custom-domain TLS setup failed; application kept on the current schema-compatible image.' >&2
        bash "$(dirname "$0")/recover-custom-domains.sh"
    fi
else
    bash "$(dirname "$0")/recover-custom-domains.sh"
fi
printf '%s\n' "$revision" > deployed-revision
rm -f -- "$package"
echo "Deployment healthy: $revision"
