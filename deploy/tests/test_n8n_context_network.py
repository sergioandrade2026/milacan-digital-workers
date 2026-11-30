import json
import os
import pathlib
import subprocess
import tempfile
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / 'connect-n8n-context.sh'


class ContextNetworkTests(unittest.TestCase):
    def run_script(self, containers):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            (root / 'containers.json').write_text(json.dumps(containers))
            (root / 'docker').write_text('''#!/usr/bin/env python3
import json,os,pathlib,sys
root=pathlib.Path(os.environ['CONTEXT_FIXTURE'])
args=sys.argv[1:]
if args[:2]==['network','inspect']:sys.exit(0)
if args[0]=='ps':
 print('\\n'.join(c['Id'] for c in json.loads((root/'containers.json').read_text())))
elif args[0]=='inspect':print((root/'containers.json').read_text())
elif args[:2]==['network','connect']:(root/'attached').write_text(' '.join(args))
else:sys.exit(1)
''')
            (root / 'docker').chmod(0o755)
            result = subprocess.run(['bash', str(SCRIPT)], env=os.environ | {
                'PATH': str(root) + ':' + os.environ['PATH'], 'CONTEXT_FIXTURE': str(root),
            }, capture_output=True, text=True)
            attached = (root / 'attached').read_text() if (root / 'attached').exists() else None
            return result, attached

    def container(self, identifier='a', image='n8nio/n8n:latest', host='n8n.milacandigitalworkers.site', connected=False):
        return {'Id': identifier * 64, 'Config': {'Image': image, 'Env': ['N8N_HOST=' + host, 'SECRET=must-not-be-printed']},
                'NetworkSettings': {'Networks': {'milacan-context': {}} if connected else {}}}

    def test_only_verified_n8n_is_attached_and_repeated_connection_is_unchanged(self):
        result, attached = self.run_script([self.container(), self.container('b', image='other/app')])
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(attached, 'network connect milacan-context ' + 'a' * 64)
        self.assertNotIn('must-not-be-printed', result.stdout + result.stderr)
        result, attached = self.run_script([self.container(connected=True)])
        self.assertEqual(result.returncode, 0)
        self.assertIsNone(attached)

    def test_missing_wrong_or_ambiguous_container_does_not_change_networks(self):
        for containers in [[], [self.container(host='other.example')], [self.container(), self.container('b')]]:
            with self.subTest(containers=len(containers)):
                result, attached = self.run_script(containers)
                self.assertNotEqual(result.returncode, 0)
                self.assertIsNone(attached)
