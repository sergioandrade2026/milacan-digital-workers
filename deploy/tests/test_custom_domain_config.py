import importlib.util
import json
import pathlib
import subprocess
import tempfile
import unittest
import os

DEPLOY = pathlib.Path(__file__).resolve().parents[1]


def module(name, filename):
    spec = importlib.util.spec_from_file_location(name, DEPLOY / filename)
    result = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(result)
    return result


builder = module('domain_builder', 'build-custom-domain-config.py')
checker = module('domain_checker', 'check-custom-domain-config.py')
CADDY = os.environ.get('CADDY_TEST_BIN', 'caddy')
HOSTS = 'milacandigitalworkers.site {\n reverse_proxy 127.0.0.1:8080\n}\nn8n.milacandigitalworkers.site {\n reverse_proxy 127.0.0.1:5678\n}\n'


class ConfigurationTests(unittest.TestCase):
    def adapt(self, text, root):
        config = root / 'Caddyfile'
        config.write_text(text)
        return json.loads(subprocess.check_output([CADDY, 'adapt', '--config', str(config), '--adapter', 'caddyfile'], stderr=subprocess.DEVNULL))

    def test_existing_sites_issuers_and_options_survive_and_update_is_idempotent(self):
        for initial in [HOSTS, '# preserved\n  {\n email admin@example.com\n}\n' + HOSTS]:
            with self.subTest(initial=initial), tempfile.TemporaryDirectory() as temp:
                root = pathlib.Path(temp)
                fragment = root / 'domains.caddy'
                fragment.write_text((DEPLOY / 'numamatsu-domains.caddy').read_text())
                original = self.adapt(initial, root)
                patched = builder.build(initial, '/etc/caddy/numamatsu-domains.caddy')
                self.assertEqual(builder.build(patched, '/etc/caddy/numamatsu-domains.caddy'), patched)
                adapted = self.adapt(patched.replace('/etc/caddy/numamatsu-domains.caddy', str(fragment)), root)
                self.assertEqual(checker.check(original, adapted), ['milacandigitalworkers.site', 'n8n.milacandigitalworkers.site'])
                for host in ['milacandigitalworkers.site', 'n8n.milacandigitalworkers.site']:
                    policies = adapted['apps']['tls']['automation']['policies']
                    policy = next(p for p in policies if host in p.get('subjects', []))
                    self.assertFalse(policy.get('on_demand', False))

    def test_foreign_certificate_policy_is_not_overwritten(self):
        with self.assertRaises(ValueError):
            builder.build('{\n on_demand_tls {\n ask https://another-provider.com/ask\n }\n}\n' + HOSTS, '/etc/caddy/numamatsu-domains.caddy')

    def test_legacy_and_current_http_permission_formats(self):
        before = {'apps': {'http': {'servers': {'main': {'routes': [{'match': [{'host': ['milacandigitalworkers.site']}]}]}}}}}
        expected = 'http://127.0.0.1:8080/api/v1/domains/allow-tls'
        for permission in [{'ask': expected}, {'permission': {'module': 'http', 'endpoint': expected}}]:
            with self.subTest(permission=permission):
                after = json.loads(json.dumps(before))
                after['apps']['tls'] = {'automation': {'on_demand': permission}}
                self.assertEqual(checker.check(before, after), ['milacandigitalworkers.site'])

    def test_unauthorized_permission_modules_and_endpoints_fail_closed(self):
        before = {'apps': {'http': {'servers': {'main': {'routes': [{'match': [{'host': ['milacandigitalworkers.site']}]}]}}}}}
        expected = 'http://127.0.0.1:8080/api/v1/domains/allow-tls'
        for permission in [
            {},
            {'ask': 'https://other.example/ask'},
            {'permission': {'module': 'http', 'endpoint': 'https://other.example/ask'}},
            {'permission': {'module': 'other', 'endpoint': expected}},
            {'permission': {'module': 'http'}},
            {'permission': 'invalid'},
            {'ask': expected, 'permission': {'module': 'http', 'endpoint': expected}},
        ]:
            with self.subTest(permission=permission):
                after = json.loads(json.dumps(before))
                after['apps']['tls'] = {'automation': {'on_demand': permission}}
                with self.assertRaises(ValueError):
                    checker.check(before, after)

    def test_route_change_and_missing_primary_site_fail_closed(self):
        before = {'apps': {'http': {'servers': {'main': {'routes': [{'match': [{'host': ['milacandigitalworkers.site']}], 'handle': [{'handler': 'static_response', 'body': 'original'}]}]}}}}}
        after = json.loads(json.dumps(before))
        after['apps']['http']['servers']['main']['routes'][0]['handle'][0]['body'] = 'changed'
        with self.assertRaises(ValueError):
            checker.check(before, after)
        with self.assertRaises(ValueError):
            checker.check({}, {})


if __name__ == '__main__':
    unittest.main()
