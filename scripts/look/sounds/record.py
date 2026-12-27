import http.server, sys, os, subprocess, tempfile, threading, shutil
js, out = sys.argv[1], sys.argv[2]; here = os.path.dirname(os.path.abspath(__file__)); over = threading.Event()
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        p = self.path.split('?')[0]; f = {'/': here + '/record.html', '/sound.js': js}.get(p)
        self.send_response(200 if f else 404); self.send_header('Content-Type', 'text/javascript' if p.endswith('.js') else 'text/html'); self.end_headers()
        if f: self.wfile.write(open(f, 'rb').read())
    def do_POST(self):
        d = self.rfile.read(int(self.headers['Content-Length'])); n = os.path.basename(self.path); self.send_response(200); self.end_headers()
        if n in ('done', 'failed'): print(n, d.decode()[:600]); over.set()
        else: open(f'{out}/{n}.f32', 'wb').write(d); print(n, len(d), flush=True)
s = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H); threading.Thread(target=s.serve_forever, daemon=True).start()
tmp = tempfile.mkdtemp()
b = shutil.which('chromium') or shutil.which('google-chrome-stable') or shutil.which('google-chrome')
p = subprocess.Popen([b, '--headless=new', '--disable-gpu', '--no-first-run', f'--user-data-dir={tmp}', f'http://127.0.0.1:{s.server_port}/'], stderr=subprocess.DEVNULL)
print('ended by itself' if over.wait(500) else 'TIME OUT'); p.terminate(); p.wait(); shutil.rmtree(tmp, ignore_errors=True)
