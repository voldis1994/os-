from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit,parse_qs
import threading, tempfile, ssl, subprocess, sys, hashlib, time
from browser import Browser,create_programs,GOALS,fetch,read_programs,ROOT
from nxvm import run,unpack
from planner import Planner,save,load
rows=[x.split('\t') for x in (ROOT/'catalog.tsv').read_text().splitlines()]
class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        u=urlsplit(self.path);p=u.path;ct='text/html; charset=utf-8';status=200
        if p=='/catalog':
            q=parse_qs(u.query).get('q',[''])[0];self.server.queries.append(q);body='\n'.join('\t'.join(r) for r in rows if r[2]==q);ct='text/plain; charset=utf-8'
        elif p=='/':body='<title>NX Test</title><h1>Hello World</h1><a href="/wiki">Wikipedia style link</a>'
        elif p=='/wiki':body='<title>Knowledge</title><p>Zeme ir planēta.</p><a href="/">Back</a>'
        elif p=='/redirect':self.send_response(302);self.send_header('Location','/wiki');self.end_headers();return
        elif p=='/js':body='<title>Dynamic application</title><div id="root"></div><script>document.getElementById("root").textContent="Dynamic content";</script>'
        elif p=='/mixed':body='<title>Mixed page</title><p>Visible HTML</p><script>document.write("Dynamic content")</script>'
        elif p=='/css':body='<title>Styled page</title><style>p {color:red}</style><p>Styled text</p>'
        elif p=='/forbidden':status=403;body='Forbidden'
        elif p=='/image':ct='image/png';body=b'\x89PNG\r\n\x1a\n'
        else:status=404;body='Not found'
        if isinstance(body,str):body=body.encode()
        self.send_response(status);self.send_header('Content-Type',ct);self.send_header('Content-Length',str(len(body)));self.end_headers();self.wfile.write(body)
    def log_message(self,*a):pass

def server(context=None):
    s=ThreadingHTTPServer(('127.0.0.1',0),Handler);s.queries=[]
    if context:s.socket=context.wrap_socket(s.socket,server_side=True)
    threading.Thread(target=s.serve_forever,daemon=True).start();return s

def main():
    results=[];t=time.perf_counter()
    def check(name,ok,detail=''):
        results.append((name,bool(ok),str(detail)));print(('PASS' if ok else 'FAIL'),name,detail,flush=True)
    s=server();url=f'http://127.0.0.1:{s.server_port}';
    try:
        p,programs=create_programs(url+'/catalog');check('cold planner no catalog',all(Planner().build(g,i) is None for g,i in GOALS.values()));check('generated programs',len(programs)==3,f'{len(programs)}/3; catalog requests={len(s.queries)}')
        (ROOT/'generated').mkdir(exist_ok=True)
        for name,code in programs.items():
            (ROOT/'generated'/f'{name}.nxb').write_bytes(code);(ROOT/'generated'/f'{name}.nx').write_text('\n'.join(f'INPUT {n}' if op==0 else f'CALL {n} {a}' for op,n,a in unpack(code))+'\n')
        base=(ROOT/'BASE_V9.nxm').read_bytes();raw=save(base,p.records,programs);(ROOT/'NX_MEMORY_BROWSER.nxm').write_bytes(raw);b0,records,p2=load(raw);check('previous memory byte exact',b0==base,f'{len(base)} -> {len(raw)} bytes');check('offline replanning',all(Planner(records=records).build(g,i)==programs[n] for n,(g,i) in GOALS.items()))
        b=Browser();
        def op(u):return run(p2['open'],{'browser':b,'address':u})
        def close(i):return run(p2['close'],{'browser':b,'tab.id':i})
        a=op(url);page=b.tabs[a];check('HTTP HTML',page.stage=='OK' and page.title=='NX Test' and 'Hello World' in page.text and page.links[0][1]==url+'/wiki',page.title)
        j=op(url+'/wiki');check('two independent tabs',len(b.tabs)==2 and b.tabs[j].title=='Knowledge' and b.tabs[a]==page)
        run(p2['navigate'],{'browser':b,'tab.id':a,'address':page.links[0][1]});check('link navigation',b.tabs[a].title=='Knowledge' and 'Zeme ir planēta.' in b.tabs[a].text)
        check('close independent tab',close(a) and a not in b.tabs and j in b.tabs);check('close last tab',close(j) and not b.tabs);check('close nonexistent tab',not close(j))
        for path,stage,status in [('/redirect','OK',200),('/js','JS_LIMIT',200),('/mixed','OK',200),('/css','OK',200),('/forbidden','HTTP_ERROR',403),('/missing','HTTP_ERROR',404),('/image','UNSUPPORTED_CONTENT',200)]:
            i=op(url+path);x=b.tabs[i];ok=x.stage==stage and x.status==status
            if path=='/redirect':ok=ok and bool(x.redirects) and x.title=='Knowledge'
            if path=='/js':ok=ok and x.scripts==1 and 'Dynamic content' not in x.text
            if path=='/mixed':ok=ok and x.scripts==1 and 'Visible HTML' in x.text and 'Dynamic content' not in x.text
            check(path,ok,f'{x.stage} HTTP={x.status}; {x.detail}');close(i)
        ok=0
        for i in range(50):
            a=op(url);j=op(url+'/wiki');ok+=close(a) and close(j) and not b.tabs
        check('50 repeated two-tab cycles',ok==50,f'{ok}/50, 100 opens + 100 closes')
        with tempfile.TemporaryDirectory() as tmp:
            crt=Path(tmp)/'test.crt';key=Path(tmp)/'test.key'
            subprocess.run(['openssl','req','-x509','-newkey','rsa:2048','-nodes','-keyout',str(key),'-out',str(crt),'-days','1','-subj','/CN=localhost','-addext','subjectAltName=DNS:localhost,IP:127.0.0.1'],check=True,capture_output=True)
            ctx=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER);ctx.load_cert_chain(crt,key);ss=server(ctx);https=f'https://127.0.0.1:{ss.server_port}/'
            try:
                x=fetch(https);check('HTTPS untrusted certificate rejected',x.stage=='TLS',x.detail)
                trusted=Browser(ssl.create_default_context(cafile=str(crt)));i=run(p2['open'],{'browser':trusted,'address':https});x=trusted.tabs[i];check('HTTPS trusted local certificate',x.stage=='OK' and x.title=='NX Test',f'{x.stage} HTTP={x.status}')
            finally:ss.shutdown();ss.server_close()
        # GUI test with real Tk widgets on a virtual display. No browser engine external to NX.
        try:
            import tkinter as tk
            from gui import UI
            root=tk.Tk();ui=UI(root,Browser(),p2);ui.url.set(url);i=ui.open();root.update();ui.url.set(url+'/wiki');j=ui.open();root.update();check('GUI two tabs rendered',len(ui.nb.tabs())==2 and ui.b.tabs[j].title=='Knowledge');ui.url.set(url);ui.navigate();root.update();check('GUI navigate',ui.b.tabs[j].title=='NX Test');ui.close();root.update();check('GUI close',len(ui.nb.tabs())==1 and i in ui.b.tabs);root.destroy()
        except Exception as e:check('GUI test',False,repr(e))
        # Actual public requests through the same generated open program.
        sites=['https://example.com','https://www.google.com','https://www.facebook.com','https://www.wikipedia.org','https://en.wikipedia.org/wiki/Earth','https://www.bbc.co.uk','https://www.youtube.com','https://github.com']
        from concurrent.futures import ThreadPoolExecutor
        def probe(u):
            bb=Browser();i=run(p2['open'],{'browser':bb,'address':u});x=bb.tabs[i];run(p2['close'],{'browser':bb,'tab.id':i});return (u,x)
        with ThreadPoolExecutor(max_workers=8) as pool:live=list(pool.map(probe,sites))
        lines=['URL\tSTAGE\tHTTP\tMS\tDETAIL']
        for u,x in live:lines.append(f'{u}\t{x.stage}\t{x.status}\t{x.elapsed_ms:.2f}\t{x.detail.replace(chr(9)," ")}');print('PUBLIC',lines[-1],flush=True)
        (ROOT/'PUBLIC_RESULTS.tsv').write_text('\n'.join(lines)+'\n')
        summary=f'LOCAL CHECKS: {sum(x[1] for x in results)}/{len(results)}\nPUBLIC OK: {sum(x.stage=="OK" for _,x in live)}/{len(live)}\nELAPSED: {time.perf_counter()-t:.3f}s\n'
        (ROOT/'RESULTS.txt').write_text(summary+'\n'+'\n'.join(f'{"PASS" if ok else "FAIL"}\t{n}\t{d}' for n,ok,d in results)+'\n');print(summary)
        return 0 if all(x[1] for x in results) else 1
    finally:s.shutdown();s.server_close()
if __name__=='__main__':sys.exit(main())
