#!/usr/bin/env bash
set -euo pipefail
umask 077
root=/opt/apps/numamatsu
test -s "$root/app.env"
exec 9>"$root/deploy.lock"
flock -w 600 9
script=$(realpath "${1:?Recovery Python script required}")
test -f "$script"
# Credentials remain on the server and are never printed or sent to GitHub.
docker run --rm --network host --env-file "$root/app.env" \
  -v "$root/data/core:/recovery-output:rw" -v "$script:/recovery.py:ro" python:3.12-slim \
  sh -ec 'pip install --quiet --disable-pip-version-check "psycopg[binary]==3.2.13" "argon2-cffi==25.1.0" && python /recovery.py'
