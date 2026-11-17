#!/usr/bin/env python3
"""Small repository-specific tripwires, not a replacement for a general SAST/secrets scanner."""
import hashlib,json,pathlib,re,subprocess,sys
ROOT=pathlib.Path(__file__).resolve().parents[2]
errors=[]
for path in (ROOT/'.github/workflows').glob('*.yml'):
    for line in path.read_text().splitlines():
        m=re.search(r'uses:\s*([^\s#]+)',line)
        if m and not re.fullmatch(r'[\w.-]+/[\w./-]+@[0-9a-f]{40}',m[1]):errors.append(f'{path.name}: Action must be pinned to a full commit')
# Existing test fixtures intentionally contain mock passwords; never blanket-ignore PEM blocks.
for name in subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard'],cwd=ROOT,text=True).splitlines():
    p=ROOT/name
    if not p.is_file() or name.startswith('vendor/') or p.stat().st_size>2_000_000:continue
    try:s=p.read_text()
    except (UnicodeError,OSError):continue
    if re.search(r'-----BEGIN (?:RSA |EC |OPENSSH )?PRIVATE KEY-----\s+[A-Za-z0-9+/=]{32,}',s):errors.append(f'{name}: private key material must not be committed')
    if re.search(r'AKIA[0-9A-Z]{16}',s):errors.append(f'{name}: possible AWS access key')
# Freeze the reviewed panic-safety backport. An intentional change requires a new review/hash.
s=(ROOT/'vendor/lru/src/lib.rs').read_text();a=s.index('    pub fn pop<Q>');b=s.index('\n    /// Removes and returns the key and the value',a)
actual=hashlib.sha256(s[a:b].encode()).hexdigest()
expected=(ROOT/'vendor/lru/pop.sha256').read_text().strip()
if actual!=expected:errors.append('lru: reviewed pop() backport changed')
# Freeze the stable-framework patch that removes chrono, including all source.
vendor=ROOT/'vendor/dioxus-server'
reviewed=json.loads((vendor/'source.sha256.json').read_text())
files=[vendor/'Cargo.toml',vendor/'LICENSE-MIT',vendor/'LICENSE-APACHE']+sorted((vendor/'src').rglob('*.rs'))
actual={str(p.relative_to(vendor)):hashlib.sha256(p.read_bytes()).hexdigest() for p in files}
if actual!=reviewed:errors.append('dioxus-server: reviewed time/cache patch changed')
if re.search(r'^name = "chrono"$',(ROOT/'Cargo.lock').read_text(),re.M):errors.append('chrono must not return to the dependency graph')
# Stable published migrations must retain their manifest checksums.
manifest=json.loads((ROOT/'scripts/security/migrations.json').read_text())
for name,expected in manifest.items():
    if hashlib.sha256((ROOT/name).read_bytes().replace(b'\r\n',b'\n')).hexdigest()!=expected:errors.append(f'{name}: immutable migration changed')
if errors:
    print('\n'.join(errors),file=sys.stderr);sys.exit(1)
print('Security policy: pinned Actions, secret tripwires, reviewed backport and immutable migrations verified.')
