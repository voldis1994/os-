"""Host-only loopback HTTP and duplicate/paraphrase tests; no bare-metal driver."""
from nx_scale import Brain,R
from http.server import HTTPServer,BaseHTTPRequestHandler
from urllib.request import urlopen
from threading import Thread
from hashlib import sha256
original=b'Earth circles the Sun.'
paraphrase=b'The Earth orbits the Sun.'
class Handler(BaseHTTPRequestHandler):
 def do_GET(self):
  body={'/one':original,'/two':paraphrase}.get(self.path,b'')
  self.send_response(200 if body else 404);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
 def log_message(self,*a):pass
b=Brain();server=HTTPServer(('127.0.0.1',0),Handler);thread=Thread(target=server.serve_forever,daemon=True);thread.start()
try:
 base=f'http://127.0.0.1:{server.server_port}'
 def get(path):
  with urlopen(base+path,timeout=5) as response:return b.learn(path,response.read(65536))
 assert get('/one'); first=len(b.pack());sig=b.signature();assert not get('/one');assert b.signature()==sig
 assert get('/two');second=len(b.pack());assert len(b.docs)==2
 print('LOOPBACK_HTTP PASS; exact duplicate ignored; paraphrase treated as new.')
 print('Memory after first sentence:',first,'bytes; after paraphrase:',second,'bytes')
 print('No semantic equivalence detection. No public-network connection tested by kernel.')
finally:server.shutdown();server.server_close()
