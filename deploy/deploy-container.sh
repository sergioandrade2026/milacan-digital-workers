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
if [ "${NUMAMATSU_SETUP_N8N_CONTEXT:-false}" = true ] && ! bash "$(dirname "$0")/connect-n8n-context.sh"; then
    echo "::warning::n8n context network was not attached; use the HTTPS context API URL until configured."
fi
if [ "${NUMAMATSU_SETUP_CUSTOM_DOMAINS:-false}" != true ]; then
    echo 'Custom-domain provisioning is not enabled for this deployment target.'
elif NUMAMATSU_DEPLOY_LOCK_HELD=1 bash "$(dirname "$0")/activate-custom-domains.sh"; then
    :
else
    activation_result=$?
    if [ "$activation_result" = 2 ]; then
        echo "::warning::Application updated; custom-domain HTTPS remains disabled because Caddy is unavailable on EC2."
    else
        echo 'Custom-domain activation failed its checks; primary site preserved. Inspect the activation step.' >&2
        exit 1
    fi
fi
printf '%s\n' "$revision" > deployed-revision
rm -f -- "$package"
echo "Deployment healthy: $revision"
