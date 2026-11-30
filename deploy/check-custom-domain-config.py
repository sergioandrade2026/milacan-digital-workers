#!/usr/bin/env python3
"""Check the adapted Caddy JSON without logging credentials or certificate paths."""
import json
import sys


def protected_routes(config):
    routes = []
    hosts = set()

    def visit(value):
        if isinstance(value, dict):
            matches = value.get('match', [])
            for match in matches if isinstance(matches, list) else []:
                names = match.get('host', [])
                protected = [name for name in names if name == 'milacandigitalworkers.site' or name.endswith('.milacandigitalworkers.site')]
                if protected:
                    hosts.update(protected)
                    routes.append(json.dumps(value, sort_keys=True))
            for child in value.values():
                visit(child)
        elif isinstance(value, list):
            for child in value:
                visit(child)
    visit(config.get('apps', {}).get('http', {}).get('servers', {}))
    return set(routes), hosts


def check(before, after):
    old_routes, hosts = protected_routes(before)
    new_routes, _ = protected_routes(after)
    if not old_routes.issubset(new_routes):
        raise ValueError('Existing platform virtual hosts changed; activation cancelled.')
    if 'milacandigitalworkers.site' not in hosts:
        raise ValueError('An explicit milacandigitalworkers.site virtual host is required before activation.')
    policies = after.get('apps', {}).get('tls', {}).get('automation', {}).get('policies', [])
    for host in hosts:
        for policy in policies:
            if host in policy.get('subjects', []):
                if policy.get('on_demand'):
                    raise ValueError('Platform certificate policy became on-demand; activation cancelled.')
                break
    expected = 'http://127.0.0.1:8080/api/v1/domains/allow-tls'
    on_demand = after.get('apps', {}).get('tls', {}).get('automation', {}).get('on_demand', {})
    ask = on_demand.get('ask')
    permission = on_demand.get('permission')
    if permission is not None:
        if ask or not isinstance(permission, dict) or permission.get('module') != 'http':
            raise ValueError('The custom-domain certificate authorization module is incorrect.')
        ask = permission.get('endpoint')
    if ask != expected:
        raise ValueError('The custom-domain certificate authorization endpoint is incorrect.')
    return sorted(host for host in hosts if '*' not in host)


if __name__ == '__main__':
    with open(sys.argv[1]) as source:
        before = json.load(source)
    with open(sys.argv[2]) as source:
        after = json.load(source)
    print('\n'.join(check(before, after)))
