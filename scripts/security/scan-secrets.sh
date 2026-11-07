#!/usr/bin/env bash
set -euo pipefail
umask 077
scan_work=$(mktemp -d)
trap 'rm -rf -- "$scan_work"' EXIT
curl --fail --location --proto '=https' --tlsv1.2 --retry 3 --max-time 120 \
  -o "$scan_work/gitleaks.tar.gz" \
  https://github.com/gitleaks/gitleaks/releases/download/v8.24.3/gitleaks_8.24.3_linux_x64.tar.gz
printf '%s  %s\n' 9991e0b2903da4c8f6122b5c3186448b927a5da4deef1fe45271c3793f4ee29c "$scan_work/gitleaks.tar.gz" | sha256sum -c -
tar -xzf "$scan_work/gitleaks.tar.gz" -C "$scan_work" gitleaks
export NUMAMATSU_SCAN_ROOT="$scan_work/source"
python3 - <<'PY'
import os,pathlib,subprocess,shutil
root=pathlib.Path(subprocess.check_output(['git','rev-parse','--show-toplevel'],text=True).strip())
out=pathlib.Path(os.environ['NUMAMATSU_SCAN_ROOT']);out.mkdir()
files=subprocess.check_output(['git','ls-files','-z','--cached','--others','--exclude-standard'],cwd=root).split(b'\0')
for value in files:
    if not value:continue
    name=os.fsdecode(value);p=root/name
    if p.is_symlink() or not p.is_file():continue
    if not p.resolve().is_relative_to(root):raise SystemExit('File outside repository')
    dest=out/name;dest.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(p,dest)
PY
# Only version-controlled candidates are exported; never copy runtime data or external symlink targets.
"$scan_work/gitleaks" dir "$NUMAMATSU_SCAN_ROOT" --no-banner --redact
