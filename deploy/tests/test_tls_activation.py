import os
import pathlib
import shutil
import subprocess
import tempfile
import unittest

DEPLOY = pathlib.Path(__file__).resolve().parents[1]
CADDY = os.environ.get('CADDY_TEST_BIN', shutil.which('caddy') or 'caddy')
ORIGINAL = 'milacandigitalworkers.site {\n reverse_proxy 127.0.0.1:8080\n}\nn8n.milacandigitalworkers.site {\n reverse_proxy 127.0.0.1:5678\n}\n'


class ActivationTests(unittest.TestCase):
    def fixture(self, fault=''):
        temp = tempfile.TemporaryDirectory(prefix='numamatsu-activation-test-')
        self.addCleanup(temp.cleanup)
        root = pathlib.Path(temp.name)
        proxy, scripts, binary = root / 'proxy', root / 'scripts', root / 'bin'
        for path in [proxy, scripts, binary]:
            path.mkdir()
        (proxy / 'Caddyfile').write_text(ORIGINAL)
        (proxy / 'numamatsu-domains.caddy').write_text('# original fragment, deliberately not imported\n')
        for name in ['configure-custom-domains.sh', 'build-custom-domain-config.py', 'check-custom-domain-config.py', 'numamatsu-domains.caddy']:
            text = (DEPLOY / name).read_text().replace('/etc/caddy', str(proxy))
            (scripts / name).write_text(text)
        (binary / 'sudo').write_text('''#!/usr/bin/env python3
import subprocess,sys
args=sys.argv[1:]
# Unit tests run without root; ownership is delegated to standard install in production.
if args[0]=='chown':sys.exit(0)
if args[0]=='install':
 # Reproduce hosts whose install requires a named owner (container UID is absent).
 if '-o' in args and args[args.index('-o')+1]=='10001':
  print("install: invalid user: '10001'",file=sys.stderr);sys.exit(1)
 result=[];i=0
 while i<len(args):
  if args[i] in ['-o','-g']:i+=2
  else:result.append(args[i]);i+=1
 args=result
sys.exit(subprocess.run(args).returncode)
''')
        (binary / 'caddy').write_text('#!/bin/sh\nexec "' + CADDY + '" "$@"\n')
        (binary / 'systemctl').write_text('''#!/usr/bin/env python3
import os,pathlib,sys
state=pathlib.Path(os.environ['ACTIVATION_TEST_ROOT'])/'reloads'
if sys.argv[1]=='reload':
 n=int(state.read_text())+1 if state.exists() else 1
 state.write_text(str(n))
 if os.environ.get('ACTIVATION_TEST_FAULT')=='reload' and n==1:sys.exit(1)
''')
        (binary / 'curl').write_text('''#!/usr/bin/env python3
import os,pathlib,sys
fault=os.environ.get('ACTIVATION_TEST_FAULT','')
reloaded=(pathlib.Path(os.environ['ACTIVATION_TEST_ROOT'])/'reloads').exists()
url=sys.argv[-1]
if 'allow-tls?' in url:print('200' if fault=='ask' else '403',end='')
elif (fault=='primary' and reloaded and url=='https://milacandigitalworkers.site/') or (fault=='n8n' and reloaded and url=='https://n8n.milacandigitalworkers.site/'):print('502',end='')
else:print('200',end='')
''')
        for path in binary.iterdir():
            path.chmod(0o755)
        env = os.environ | {'PATH': str(binary) + ':' + os.environ['PATH'], 'ACTIVATION_TEST_ROOT': str(root), 'ACTIVATION_TEST_FAULT': fault}
        return root, proxy, scripts, env

    def run_installer(self, scripts, env):
        return subprocess.run(['bash', str(scripts / 'configure-custom-domains.sh')], env=env, capture_output=True, text=True)

    def test_readiness_is_atomic_and_false_after_failed_validation(self):
        import json
        for fault in ['', 'ask']:
            with self.subTest(fault=fault):
                root, proxy, scripts, env = self.fixture(fault)
                data=root/'data/core'
                data.mkdir(parents=True)
                (data/'custom-domain-tls.json').write_text('{"enabled":true}')
                wrapper=(DEPLOY/'activate-custom-domains.sh').read_text().replace('/opt/apps/numamatsu',str(root))
                (scripts/'activate-custom-domains.sh').write_text(wrapper)
                result=subprocess.run(['bash',str(scripts/'activate-custom-domains.sh')],env=env,capture_output=True,text=True)
                self.assertEqual(result.returncode==0,not bool(fault),result.stderr)
                status=json.loads((data/'custom-domain-tls.json').read_text())
                self.assertEqual(status['enabled'],not bool(fault))
                self.assertGreater(status['checked_at'],0)
                self.assertEqual((data/'custom-domain-tls.json').stat().st_mode&0o777,0o600)
                self.assertFalse((data/'custom-domain-tls.json.next').exists())

    def test_existing_relative_imports_resolve_from_the_live_config_directory(self):
        root,proxy,scripts,env=self.fixture()
        (proxy/'Caddyfile').write_text('milacandigitalworkers.site {\n reverse_proxy 127.0.0.1:8080\n}\nimport n8n.caddy\n')
        (proxy/'n8n.caddy').write_text('n8n.milacandigitalworkers.site {\n reverse_proxy 127.0.0.1:5678\n}\n')
        result=self.run_installer(scripts,env)
        self.assertEqual(result.returncode,0,result.stderr)
        self.assertIn('import n8n.caddy',(proxy/'Caddyfile').read_text())
        self.assertFalse(list(proxy.glob('.Caddyfile.domains-check.*')))

    def test_validated_activation_is_repeatable(self):
        root, proxy, scripts, env = self.fixture()
        first = self.run_installer(scripts, env)
        self.assertEqual(first.returncode, 0, first.stderr)
        active = (proxy / 'Caddyfile').read_text()
        self.assertIn('on_demand_tls', active)
        self.assertIn('n8n.milacandigitalworkers.site', active)
        second = self.run_installer(scripts, env)
        self.assertEqual(second.returncode, 0, second.stderr)
        self.assertEqual((proxy / 'Caddyfile').read_text(), active)

    def test_primary_n8n_or_reload_failure_restores_both_files(self):
        for fault in ['primary', 'n8n', 'reload']:
            with self.subTest(fault=fault):
                root, proxy, scripts, env = self.fixture(fault)
                previous_fragment = (proxy / 'numamatsu-domains.caddy').read_bytes()
                result = self.run_installer(scripts, env)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual((proxy / 'Caddyfile').read_text(), ORIGINAL, result.stderr)
                self.assertEqual((proxy / 'numamatsu-domains.caddy').read_bytes(), previous_fragment)
                self.assertEqual((root / 'reloads').read_text(), '2')

    def test_invalid_authorization_or_candidate_never_changes_live_configuration(self):
        for fault in ['ask', 'invalid-config']:
            with self.subTest(fault=fault):
                root, proxy, scripts, env = self.fixture(fault)
                if fault == 'invalid-config':
                    (scripts / 'numamatsu-domains.caddy').write_text('invalid directive {\n definitely_wrong\n}\n')
                result = self.run_installer(scripts, env)
                self.assertNotEqual(result.returncode, 0)
                self.assertEqual((proxy / 'Caddyfile').read_text(), ORIGINAL)
                self.assertFalse((root / 'reloads').exists())


if __name__ == '__main__':
    unittest.main()
