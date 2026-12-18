"""V4: goal-driven retrieval over subject-indexed TSV HTTP, V3 native memory.
No answer table in the agent. Controlled language only; no LLM or JSON.
"""
from collections import deque, defaultdict
from urllib.parse import urlencode, urlparse, parse_qs
from urllib.request import urlopen
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from threading import Thread
from nx_logic import Logic, parse, TYPE, PROP, ALL, ORBIT

class FactServer:
    def __init__(self, rows):
        index=defaultdict(list)
        for source,group,text in rows:
            a,_,_,_=parse(text); index[a].append((source,group,text))
        class Handler(BaseHTTPRequestHandler):
            def do_GET(self):
                u=urlparse(self.path)
                if u.path!='/facts': self.send_error(404);return
                q=parse_qs(u.query).get('subject',[''])[0]
                payload=''.join('\t'.join(r)+'\n' for r in index.get(q,())).encode()
                self.send_response(200);self.send_header('Content-Type','text/tab-separated-values; charset=utf-8');self.send_header('Content-Length',str(len(payload)));self.end_headers();self.wfile.write(payload)
            def log_message(self,*args):pass
        self.http=ThreadingHTTPServer(('127.0.0.1',0),Handler)
        self.url=f'http://127.0.0.1:{self.http.server_port}/facts'
        self.thread=Thread(target=self.http.serve_forever,daemon=True)
    def __enter__(self):self.thread.start();return self
    def __exit__(self,*args):self.http.shutdown();self.http.server_close();self.thread.join()

class Explorer:
    def __init__(self,logic,url): self.logic=logic;self.url=url
    def fetch(self,subject):
        with urlopen(self.url+'?'+urlencode({'subject':subject}),timeout=3) as response:
            raw=response.read(1000001)
        if len(raw)>1000000:raise ValueError('response limit')
        out=[]
        for line in raw.decode().splitlines():
            source,group,text=line.split('\t');a,*_=parse(text)
            if a!=subject:raise ValueError('out-of-scope response')
            out.append((source,group,text))
        return out
    def solve(self,goal,budget=16):
        a,r,b,s=parse(goal);before=self.logic.query(goal)[0];trace=[]
        if before!='UNKNOWN':return before,trace
        queue=deque([a]);seen=set()
        while queue and len(seen)<budget:
            subject=queue.popleft()
            if subject in seen:continue
            seen.add(subject)
            try:rows=self.fetch(subject)
            except (OSError,ValueError) as e:
                trace.append((subject,0,0,'ERROR:'+type(e).__name__));continue
            changed=sum(self.logic.learn(text,source,group) for source,group,text in rows)
            trace.append((subject,len(rows),changed,'OK'))
            # Follow positive undisputed direct class links, including previously
            # known links. No hand-written map from goals to answers.
            # Read only requested subject's outgoing links, not full remote corpus.
            if r in (TYPE,PROP):
                sid=self.logic.brain.ids.get(subject)
                for x,rel,y,sign in sorted(self.logic.direct):
                    if x==sid and rel==TYPE and sign and (x,rel,y,0) not in self.logic.direct:
                        parent=self.logic.brain.words[y]
                        if parent not in seen:queue.append(parent)
        # No proof = unknown, never invent. Conflict is not resolved by voting.
        return self.logic.query(goal)[0],trace
