"""Runs a scripted live dictation in each kind of web field, one app at a time (needs focus)."""
import http.server, json, os, subprocess, sys, threading, time
here = os.path.dirname(os.path.abspath(__file__)); events = []
class H(http.server.BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def do_GET(self):
        self.send_response(200); self.send_header('Content-Type', 'text/html'); self.end_headers()
        self.wfile.write(open(here + '/fields.html', 'rb').read())
    def do_POST(self):
        events.append(json.loads(self.rfile.read(int(self.headers['Content-Length']))))
        self.send_response(204); self.end_headers()
s = http.server.ThreadingHTTPServer(('127.0.0.1', 0), H); port = s.server_port
threading.Thread(target=s.serve_forever, daemon=True).start()
WANT = 'The quick brown fox jumps over the lazy dog.'
for app in sys.argv[1].split(','):
    for f in sys.argv[2].split(','):
        want = '' if f == 'password' else WANT; del events[:]
        subprocess.run(['open', '-a', app, f'http://127.0.0.1:{port}/?f={f}&b={app.replace(" ", "")}'])
        end = time.time() + 6
        while time.time() < end and not any(e['e'] == 'focus' for e in events): time.sleep(.1)
        time.sleep(float(sys.argv[3]) if len(sys.argv) > 3 else .8)
        out = subprocess.run([here + '/../../../src-tauri/live-input/target/release/live-ctl', 'live', '200'], capture_output=True, text=True).stdout.split('\n')[-2]; time.sleep(.5)
        mine = [e for e in events if e['f'] == f]; last = mine[-1] if mine else {}
        seen = []
        for e in mine:
            if e['v'] and (not seen or seen[-1] != e['v']): seen.append(e['v'])
        blur = any(e['e'] == 'blur' for e in mine)
        print(f"{app:14} {f:11} {'PASS' if last.get('v', '') == want else 'FAIL'} blur={blur} {out} text={last.get('v')!r}")
        if last.get('v', '') != want: print('   seen:', seen[-6:])
