"""Real local TLS issuance using Caddy's internal CA; no public DNS/ACME calls."""
import http.client
import http.server
import os
import pathlib
import socket
import ssl
import subprocess
import tempfile
import threading
import time
import unittest
from urllib.parse import parse_qs, urlsplit

CADDY = os.environ.get('CADDY_TEST_BIN', 'caddy')


class OnDemandHttpsTests(unittest.TestCase):
    def test_certificate_allowlist_and_existing_sites(self):
        allowed = set()
        asked = []

        class Backend(http.server.BaseHTTPRequestHandler):
            def do_GET(self):
                if self.path.startswith('/ask?'):
                    host = parse_qs(urlsplit(self.path).query).get('domain', [''])[0]
                    asked.append(host)
                    code, body = (200, b'allowed') if host in allowed else (403, b'denied')
                else:
                    host = self.headers.get('Host', '').split(':')[0]
                    code, body = (200, b'PORTFOLIO') if host in allowed else (404, b'unavailable')
                self.send_response(code)
                self.send_header('Content-Length', str(len(body)))
                self.end_headers()
                self.wfile.write(body)

            def log_message(self, *args):
                pass

        backend = http.server.ThreadingHTTPServer(('127.0.0.1', 0), Backend)
        thread = threading.Thread(target=backend.serve_forever, daemon=True)
        thread.start()
        port = backend.server_address[1]
        with socket.socket() as listener:
            listener.bind(('127.0.0.1', 0))
            tls_port = listener.getsockname()[1]
        with tempfile.TemporaryDirectory(prefix='numamatsu-local-tls-') as temp:
            root = pathlib.Path(temp)
            config = root / 'Caddyfile'
            config.write_text(f'''{{
 admin off
 auto_https disable_redirects
 skip_install_trust
 on_demand_tls {{
  ask http://127.0.0.1:{port}/ask
 }}
}}
https://milacandigitalworkers.site:{tls_port} {{
 tls internal
 respond "MAIN"
}}
https://n8n.milacandigitalworkers.site:{tls_port} {{
 tls internal
 respond "N8N"
}}
https://:{tls_port} {{
 tls {{
  issuer internal
  on_demand
 }}
 reverse_proxy 127.0.0.1:{port}
}}
''')
            env = os.environ | {'XDG_DATA_HOME': str(root / 'data'), 'XDG_CONFIG_HOME': str(root / 'config')}
            with (root / 'caddy.log').open('wb') as log:
                proc = subprocess.Popen([CADDY, 'run', '--config', str(config), '--adapter', 'caddyfile'], env=env, stdout=log, stderr=log)
                try:
                    certificate = root / 'data/caddy/pki/authorities/local/root.crt'
                    for _ in range(100):
                        if certificate.exists() or proc.poll() is not None:
                            break
                        time.sleep(0.1)
                    self.assertIsNone(proc.poll(), (root / 'caddy.log').read_text())
                    context = ssl.create_default_context(cafile=str(certificate))

                    def request(host):
                        with socket.create_connection(('127.0.0.1', tls_port), timeout=10) as raw:
                            with context.wrap_socket(raw, server_hostname=host) as tls:
                                cert = tls.getpeercert()
                                tls.sendall(f'GET / HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n'.encode())
                                response = http.client.HTTPResponse(tls)
                                response.begin()
                                return response.status, response.read(), cert

                    # The CA file is created before the asynchronous site certificates.
                    # Wait for both explicit sites before testing on-demand issuance.
                    for host, body in [('milacandigitalworkers.site', b'MAIN'), ('n8n.milacandigitalworkers.site', b'N8N')]:
                        deadline = time.monotonic() + 10
                        while True:
                            try:
                                response = request(host)
                                break
                            except (OSError, ssl.SSLError):
                                if time.monotonic() >= deadline:
                                    raise
                                time.sleep(0.1)
                        self.assertEqual(response[:2], (200, body))
                    with self.assertRaises(ssl.SSLError):
                        request('not-authorized.customer.test')
                    allowed.add('approved.customer.test')
                    status, body, cert = request('approved.customer.test')
                    self.assertEqual((status, body), (200, b'PORTFOLIO'))
                    self.assertIn(('DNS', 'approved.customer.test'), cert['subjectAltName'])
                    self.assertIn('not-authorized.customer.test', asked)
                    self.assertIn('approved.customer.test', asked)
                    self.assertNotIn('milacandigitalworkers.site', asked)
                    self.assertNotIn('n8n.milacandigitalworkers.site', asked)
                    allowed.clear()
                    self.assertEqual(request('approved.customer.test')[0], 404)
                    self.assertEqual(request('milacandigitalworkers.site')[:2], (200, b'MAIN'))
                    self.assertEqual(request('n8n.milacandigitalworkers.site')[:2], (200, b'N8N'))
                except Exception:
                    print((root / 'caddy.log').read_text())
                    raise
                finally:
                    proc.terminate()
                    try:
                        proc.wait(timeout=5)
                    except subprocess.TimeoutExpired:
                        proc.kill()
                        proc.wait()
                    backend.shutdown()
                    backend.server_close()


if __name__ == '__main__':
    unittest.main()
