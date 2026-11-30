import os
import pathlib
import subprocess
import unittest

SCRIPT = pathlib.Path(__file__).resolve().parents[1] / 'validate-ci-target.sh'


class DeploymentTargetTests(unittest.TestCase):
    def run_target(self, **changes):
        env = os.environ | {
            'EC2_HOST': 'new-server.example.test', 'EC2_USER': 'ubuntu',
            'EC2_SSH_KEY': 'fixture-secret-must-not-be-printed',
            'EC2_KNOWN_HOSTS': 'fixture-host-key-must-not-be-printed',
            'PUBLIC_ORIGIN': 'https://workers.example.test',
            'SETUP_N8N_CONTEXT': 'false', 'SETUP_CUSTOM_DOMAINS': 'false',
        } | changes
        result = subprocess.run(['bash', str(SCRIPT)], env=env, capture_output=True, text=True)
        self.assertNotIn('fixture-secret-must-not-be-printed', result.stdout + result.stderr)
        self.assertNotIn('fixture-host-key-must-not-be-printed', result.stdout + result.stderr)
        return result

    def test_new_target_configuration(self):
        self.assertEqual(self.run_target().returncode, 0)

    def test_missing_configuration(self):
        for key in ('EC2_HOST', 'EC2_USER', 'EC2_SSH_KEY', 'EC2_KNOWN_HOSTS', 'PUBLIC_ORIGIN'):
            with self.subTest(key=key):
                self.assertNotEqual(self.run_target(**{key: ''}).returncode, 0)

    def test_rejects_unsafe_ssh_destinations_and_origins(self):
        for changes in [
            {'EC2_HOST': '-oProxyCommand=bad'}, {'EC2_USER': "ubuntu';bad"},
            {'PUBLIC_ORIGIN': 'https://user:password@example.test'},
            {'PUBLIC_ORIGIN': 'https://example.test/path'},
            {'PUBLIC_ORIGIN': 'https://example.test?key=value'},
            {'PUBLIC_ORIGIN': 'https://example.test#fragment'},
            {'PUBLIC_ORIGIN': 'https://example.test:bad'},
            {'SETUP_CUSTOM_DOMAINS': "true';bad"},
        ]:
            with self.subTest(changes=changes):
                self.assertNotEqual(self.run_target(**changes).returncode, 0)


if __name__ == '__main__':
    unittest.main()
