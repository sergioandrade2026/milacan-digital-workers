#!/usr/bin/env bash
# Match production's verified database TLS and container restrictions before deployment.
set -euo pipefail
umask 077
image="${1:?Runtime image required}"
work=$(mktemp -d)
suffix="${GITHUB_RUN_ID:-local}-$$"
network="numamatsu-smoke-$suffix"
db="numamatsu-smoke-db-$suffix"
app="numamatsu-smoke-app-$suffix"
port="${NUMAMATSU_SMOKE_PORT:-18080}"
smoke_origin="http://localhost:$port"
smoke_host="localhost:$port"
[[ "$port" =~ ^[0-9]+$ ]] && (( port > 0 && port <= 65535 ))
created_db=0
created_app=0
created_network=0
cleanup() {
    result=$?
    trap - EXIT
    if [ "$result" -ne 0 ]; then
        echo 'Runtime smoke test failed. Container status and logs follow:' >&2
        if [ "$created_app" = 1 ]; then
            docker inspect --format 'status={{.State.Status}} exit={{.State.ExitCode}} oom={{.State.OOMKilled}} error={{.State.Error}}' "$app" || true
            docker logs --tail 100 "$app" || true
        fi
        if [ "$created_db" = 1 ]; then docker logs --tail 40 "$db" || true; fi
    fi
    if [ "$created_app" = 1 ]; then docker rm -f "$app" >/dev/null 2>&1 || true; fi
    if [ "$created_db" = 1 ]; then docker rm -f "$db" >/dev/null 2>&1 || true; fi
    if [ "$created_network" = 1 ]; then docker network rm "$network" >/dev/null 2>&1 || true; fi
    # This directory contains only the temporary certificates generated below.
    find "$work" -maxdepth 1 -type f -delete
    rmdir "$work"
    exit "$result"
}
trap cleanup EXIT

openssl req -x509 -newkey rsa:2048 -nodes -days 1 \
    -subj '/CN=Numamatsu smoke test CA' \
    -keyout "$work/ca.key" -out "$work/ca.crt" >/dev/null 2>&1
openssl req -newkey rsa:2048 -nodes -subj '/CN=numamatsu-smoke-db' \
    -keyout "$work/server.key" -out "$work/server.csr" >/dev/null 2>&1
printf 'subjectAltName=DNS:numamatsu-smoke-db\nextendedKeyUsage=serverAuth\n' > "$work/server.ext"
openssl x509 -req -in "$work/server.csr" -CA "$work/ca.crt" -CAkey "$work/ca.key" \
    -CAcreateserial -days 1 -extfile "$work/server.ext" -out "$work/server.crt" >/dev/null 2>&1
chmod 644 "$work/ca.crt"

docker network create "$network" >/dev/null
created_network=1
docker run -d --name "$db" --network "$network" --network-alias numamatsu-smoke-db \
    --mount "type=bind,source=$work,target=/smoke-tls,readonly" \
    -e POSTGRES_PASSWORD=postgres --entrypoint bash postgres:17 -ec '
    install -o postgres -g postgres -m 600 /smoke-tls/server.key /tmp/smoke-server.key
    install -o postgres -g postgres -m 644 /smoke-tls/server.crt /tmp/smoke-server.crt
    exec docker-entrypoint.sh postgres -c ssl=on -c ssl_cert_file=/tmp/smoke-server.crt -c ssl_key_file=/tmp/smoke-server.key
    ' >/dev/null
created_db=1
ready=0
for attempt in $(seq 1 30); do
    if docker exec "$db" pg_isready -U postgres >/dev/null 2>&1; then ready=1; break; fi
    if [ "$(docker inspect -f '{{.State.Running}}' "$db")" != true ]; then break; fi
    sleep 2
done
[ "$ready" = 1 ] || { echo 'TLS PostgreSQL did not become ready.' >&2; exit 1; }

docker run -d --name "$app" --network "$network" \
    --read-only --cap-drop ALL --security-opt no-new-privileges:true \
    --pids-limit 256 --memory 1536m --cpus 2 \
    --tmpfs /tmp:rw,noexec,nosuid,size=64m \
    --tmpfs /data:rw,noexec,nosuid,uid=10001,gid=10001,mode=0700,size=64m \
    --mount "type=bind,source=$work/ca.crt,target=/run/smoke-ca.crt,readonly" \
    -p "127.0.0.1:$port:8080" \
    -e 'DATABASE_URL=postgresql://postgres:postgres@numamatsu-smoke-db:5432/postgres?sslmode=require' \
    -e SSL_CERT_FILE=/run/smoke-ca.crt \
    -e "NUMAMATSU_ORIGIN=$smoke_origin" "$image" >/dev/null
created_app=1
ready=0
for attempt in $(seq 1 30); do
    if curl --fail --silent --max-time 5 "http://127.0.0.1:$port/" >/dev/null; then ready=1; break; fi
    if [ "$(docker inspect -f '{{.State.Running}}' "$app")" != true ]; then break; fi
    sleep 2
done
[ "$ready" = 1 ] || { echo 'Runtime did not become ready.' >&2; exit 1; }
for page in / /entrar /cadastro; do
    curl --fail --silent --show-error --max-time 10 "http://127.0.0.1:$port$page" >/dev/null
done
curl --fail --silent --show-error --max-time 10 -H "Host: $smoke_host" "http://127.0.0.1:$port/" >/dev/null
# Unregistered domains must not be served as the platform's primary site.
[ "$(curl --silent --show-error --max-time 10 --output /dev/null --write-out '%{http_code}' -H 'Host: unknown-runtime-smoke.invalid' "http://127.0.0.1:$port/")" = 421 ]
# Confirm the application actually established an encrypted PostgreSQL session.
[ "$(docker exec "$db" psql -U postgres -tAc 'SELECT EXISTS(SELECT 1 FROM pg_stat_ssl WHERE ssl)')" = t ]
# Even an explicitly plaintext URL must not bypass the application's remote-TLS policy.
# No test CA is mounted here, so the disposable database certificate is untrusted.
if docker run --rm --network "$network" --read-only --cap-drop ALL \
    --security-opt no-new-privileges:true --pids-limit 256 --memory 1536m --cpus 2 \
    --tmpfs /tmp:rw,noexec,nosuid,size=64m \
    --tmpfs /data:rw,noexec,nosuid,uid=10001,gid=10001,mode=0700,size=64m \
    -e 'DATABASE_URL=postgresql://postgres:postgres@numamatsu-smoke-db:5432/postgres?sslmode=disable' \
    -e "NUMAMATSU_ORIGIN=http://localhost:$port" "$image" /app/server migrate >"$work/untrusted.log" 2>&1; then
    echo 'Unsafe database connection accepted without trusting the test CA.' >&2
    exit 1
else
    failure=$?
    [ "$failure" = 1 ] && grep -Eq 'PostgreSQL|TLS' "$work/untrusted.log" || {
        echo 'Certificate rejection probe failed for an unexpected reason.' >&2
        cat "$work/untrusted.log" >&2
        exit 1
    }
fi
echo 'Runtime smoke test passed: verified PostgreSQL TLS, untrusted CA rejected, restricted non-root container and public pages.'
