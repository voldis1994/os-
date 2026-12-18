import pathlib, threading, time, socket, random, subprocess, sys
from http.server import ThreadingHTTPServer,BaseHTTPRequestHandler
from urllib.parse import urlsplit,parse_qs
from nxweb import *
from browser import fetch
ROOT=pathlib.Path(__file__).resolve().parent
# Synthetic websites, NOT cached Google or actual public documents. Agent gets only goals and homepage.
PAGES={
'/png-start':('PNG overview','PNG signature consists of eight bytes.','<a href="/image/check">PNG CRC details</a><a href="/noise">Unrelated news</a>'),
'/image/check':('PNG CRC reference','PNG CRC protects the chunk type and chunk data.','<a href="/png-start">PNG overview</a>'),
'/http-start':('HTTP methods','HTTP GET requests retrieve a representation.','<a href="/protocol/status">HTTP status reference</a>'),
'/protocol/status':('HTTP status reference','HTTP status 404 indicates that the resource was not found.','<a href="/http-start">HTTP GET methods</a>'),
'/python-start':('Python lists','Python list append adds an item to the end.','<a href="/language/order">Python sort reference</a>'),
'/language/order':('Python sort reference','Python sort orders the elements of a list in place.',''),
'/noise':('News','Weather is cloudy on this simulated website.',''),
'/js':('Dynamic only','','<script>document.body.innerText="DYNAMIC_CONTENT"</script>'),
'/conflict-a':('Battery statement A','NX battery capacity is 100 units.',''),
'/conflict-b':('Battery statement B','NX battery capacity is 200 units.',''),
}
REQ=[]
class Site(BaseHTTPRequestHandler):
 def log_message(self,*a):pass
 def do_GET(self):
  u=urlsplit(self.path);REQ.append(self.path)
  status=200
  if u.path=='/':body='<h1>NX LAB SEARCH</h1><p>Controlled synthetic website index.</p><form action="/find" method="get"><input name="term" type="search"><input type="hidden" name="lang" value="en"><input type="submit"></form>'
  elif u.path=='/find':
   q=parse_qs(u.query).get('term',[''])[0];ts=tokens(q)
   # Search service index only exposes first pages; follow links to find details.
   roots=['/png-start','/http-start','/python-start','/noise']
   hits=sorted((p for p in roots if ts&tokens(PAGES[p][0]+' '+PAGES[p][1])),key=lambda p:len(ts&tokens(PAGES[p][0]+' '+PAGES[p][1])),reverse=True)
   body='<h1>Search results</h1>'+''.join(f'<p><a href="{p}">{PAGES[p][0]}</a></p>' for p in hits)
  elif u.path in PAGES:
   title,text,links=PAGES[u.path];body=f'<h1>{title}</h1>'+ (f'<p>{text}</p>' if text else '')+links
   if u.path=='/js':body=links
  else:status=404;body='<h1>Not found</h1>'
  self.send_response(status);self.send_header('Content-Type','text/html; charset=utf-8');self.end_headers();self.wfile.write(('<html><body>'+body+'</body></html>').encode())

def main():
 t=time.perf_counter();srv=ThreadingHTTPServer(('127.0.0.1',0),Site);threading.Thread(target=srv.serve_forever,daemon=True).start();home=f'http://127.0.0.1:{srv.server_port}/';m=Memory(BASE.read_bytes());d=TextDriver(ui=True);log=[];checks=[]
 def check(name,condition):checks.append((name,bool(condition)));assert condition,name
 goals=[Goal('Learn PNG signature and CRC',('png signature','png crc')),Goal('Learn HTTP GET and status',('http get','http status')),Goal('Learn Python list append and sort',('python append','python sort'))]
 try:
  for k,g in enumerate(goals):
   r=Research(d,m,home,trace=log);before=len(REQ);out=r.run(g,ROOT/'ACTUAL_GUI.png' if k==0 else None)
   check(g.question,not out['unresolved']);check('actual search form '+str(k),any('/find?lang=en&term=' in x for x in REQ[before:]));check('followed documentation link '+str(k),out['pages']>=3);check('closed tabs '+str(k),not d.b.tabs)
  before=len(REQ);size=len(m.encode());r=Research(d,m,home,trace=log)
  for i in range(10):
   for g in goals:check('memory reuse '+str(i)+' '+g.question,not r.run(g)['unresolved'])
  check('no extra requests on 30 repeated goals',len(REQ)==before);check('no memory growth',len(m.encode())==size)
  out=Research(d,m,home,trace=log).run(Goal('Learn PNG quantum teleportation',('png signature','quantum teleportation')));check('unknown not invented',out['unresolved']==['quantum teleportation'])
  i,p=d.open(urljoin(home,'/js'));check('JS limit detected',p.stage=='JS_LIMIT' and 'DYNAMIC_CONTENT' not in p.text);d.close(i)
  i,p=d.open(urljoin(home,'/absent'));check('HTTP 404 detected',p.stage=='HTTP_ERROR' and p.status==404);d.close(i)
  for name in ('/conflict-a','/conflict-b'):
   i,p=d.open(urljoin(home,name));m.learn(p);d.close(i)
  check('conflicting source claims retained',len(m.evidence('battery capacity'))==2)
  path=ROOT/'NX_MEMORY_WEB.nxm';m.save(path);reloaded=Memory.load(path);check('V10 bytes preserved',reloaded.base==BASE.read_bytes());check('all new records reload',reloaded.records==m.records);check('memory checksum identical',reloaded.encode()==m.encode())
  raw=bytearray(path.read_bytes());raw[-1]^=1;bad=ROOT/'bad.tmp';bad.write_bytes(raw)
  try:Memory.load(bad);valid=True
  except ValueError:valid=False
  bad.unlink();check('corruption rejected',not valid)
  # Stop actual HTTP server; separate process verifies persistent evidence offline.
  srv.shutdown();srv.server_close();before=len(REQ)
  cmd=[sys.executable,'-c',"from nxweb import *;m=Memory.load(ROOT/'NX_MEMORY_WEB.nxm');assert all(m.evidence(f) for f in ('png signature','png crc','http get','http status','python append','python sort'));print('6/6 offline facets')"]
  cp=subprocess.run(cmd,cwd=ROOT,capture_output=True,text=True,timeout=15);check('fresh process offline recall',cp.returncode==0 and '6/6' in cp.stdout);check('all tabs closed at end',not d.b.tabs)
 finally:d.stop()
 local_requests=len(REQ)
 # Public website diagnostics using normal text browser transport, no circumvention.
 public=[]
 for url in ['https://www.google.com/','https://www.facebook.com/','https://en.wikipedia.org/','https://www.bbc.co.uk/','https://github.com/','https://example.com/']:
  p=fetch(url,timeout=5);public.append((url,p.stage,str(p.status),p.detail))
 (ROOT/'PUBLIC_RESULTS.tsv').write_text('URL\tstage\tHTTP\tdetail\n'+'\n'.join('\t'.join(x) for x in public)+'\n')
 (ROOT/'TRACE.tsv').write_text('\n'.join('\t'.join(x) for x in log)+'\n');(ROOT/'CHECKS.tsv').write_text('\n'.join(f'{n}\t{"PASS" if ok else "FAIL"}' for n,ok in checks)+'\n')
 (ROOT/'HTTP_REQUESTS.txt').write_text('\n'.join(REQ)+'\n')
 summary=f'checks={sum(x[1] for x in checks)}/{len(checks)}\ninitial_goals=3/3\nfacets=6/6\nlocal_http_requests={local_requests}\nresearch_searches={sum(x[0]=="SEARCH" for x in log)}\nresearch_pages_opened={sum(x[0]=="OPEN" for x in log)}\nlearned_records={len(m.records)}\nunique_words_indexed={len(m.index)}\nbase_bytes={len(m.base)}\nmemory_bytes={len(m.encode())}\npublic_success={sum(x[1]=="OK" for x in public)}/{len(public)}\nseconds={time.perf_counter()-t:.3f}\n'
 (ROOT/'RESULTS.txt').write_text(summary);print(summary)
if __name__=='__main__':main()
