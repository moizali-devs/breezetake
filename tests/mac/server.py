"""GitHub's releases as a test wants them: server.py <folder> <port> [<certificate> <key>].

Serves the folder's files by their names, whatever comes before them in the address, and writes each request to
`requests.log` there. The word in `mode` says what goes wrong:
  fine      nothing
  same      latest.json names the version in `old-version`
  newer     latest.json names version 99.0.0 for the same package
  tampered  one byte of the package or song is different
  wrongkey  the signature is made with another key, the one in `wrong.sig`
  cut       the package or song stops half way
  slow      the package or song takes about 12 seconds
  broken    a web page in place of latest.json
"""
import json
import ssl
import sys
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

folder = Path(sys.argv[1])


class Releases(BaseHTTPRequestHandler):
    def do_GET(self):
        name = self.path.split('?')[0].rsplit('/', 1)[-1]
        mode = (folder / 'mode').read_text().strip()
        with (folder / 'requests.log').open('a') as log:
            log.write(f'{mode} {self.path} | {self.headers["User-Agent"]}\n')
        file = folder / name
        if not file.is_file():
            self.send_error(404)
            return
        data = file.read_bytes()
        package = name.endswith(('.tar.gz', '.m4a'))
        if name == 'latest.json':
            news = json.loads(data)
            if mode == 'same':
                news['version'] = (folder / 'old-version').read_text().strip()
            if mode == 'newer':
                news['version'] = '99.0.0'
            if mode == 'wrongkey':
                for platform in news['platforms'].values():
                    platform['signature'] = (folder / 'wrong.sig').read_text().strip()
            data = b'<html>Something is wrong</html>' if mode == 'broken' else json.dumps(news).encode()
        if package and mode == 'tampered':
            middle = len(data) // 2
            data = data[:middle] + bytes([data[middle] ^ 1]) + data[middle + 1:]
        self.send_response(200)
        self.send_header('Content-Length', str(len(data)))
        self.end_headers()
        if package and mode == 'cut':
            data = data[:len(data) // 2]
        part = max(1, len(data) // 60) if package and mode == 'slow' else len(data)
        for at in range(0, len(data), part):
            self.wfile.write(data[at:at + part])
            if part < len(data):
                time.sleep(0.2)

    def log_message(self, *_):
        pass


server = ThreadingHTTPServer(('127.0.0.1', int(sys.argv[2])), Releases)
if len(sys.argv) > 3:
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.load_cert_chain(sys.argv[3], sys.argv[4])
    server.socket = context.wrap_socket(server.socket, server_side=True)
server.serve_forever()
