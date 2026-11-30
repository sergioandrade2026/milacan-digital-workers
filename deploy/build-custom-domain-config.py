#!/usr/bin/env python3
"""Add the managed fallback without rewriting existing virtual hosts or policies."""
import pathlib
import re
import sys


def build(text: str, fragment: str) -> str:
    policy = 'on_demand_tls {\n        ask http://127.0.0.1:8080/api/v1/domains/allow-tls\n    }'
    active = re.sub(r'(?m)^\s*#.*$', '', text)
    if re.search(r'\bon_demand_tls\b', active):
        if 'ask http://127.0.0.1:8080/api/v1/domains/allow-tls' not in active:
            raise ValueError('Existing on-demand TLS policy belongs to another integration; configuration preserved.')
    else:
        offset = re.match(r'(?:\s|#[^\n]*(?:\n|$))*', text).end()
        if text[offset:].startswith('{'):
            text = text[:offset + 1] + '\n    ' + policy + '\n' + text[offset + 1:]
        else:
            text = '{\n    ' + policy + '\n}\n\n' + text
    managed = 'import /etc/caddy/numamatsu-domains.caddy'
    if re.search(r'(?m)^[ \t]*' + re.escape(managed) + r'[ \t]*$', text):
        text = re.sub(r'(?m)^[ \t]*' + re.escape(managed) + r'[ \t]*$', 'import ' + fragment, text)
    else:
        text += '\nimport ' + fragment + '\n'
    return text.replace('respond "Acesse https://milacandigitalworkers.site" 421', 'redir https://{host}{uri} 308')


if __name__ == '__main__':
    original, output, fragment = sys.argv[1:]
    pathlib.Path(output).write_text(build(pathlib.Path(original).read_text(), fragment))
