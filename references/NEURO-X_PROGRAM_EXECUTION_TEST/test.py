"""Separate test harness: expected results and random fixtures never sent to planner."""
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlparse,parse_qs
import urllib.request, threading, subprocess, sys, random, hashlib, zlib, tempfile, time, os, shutil
from collections import Counter
from planner import Planner,save,load,SOURCES
from nxvm import unpack,run
import io,contextlib
R=Path(__file__).resolve().parent
rows=[x.split('\t') for x in (R/'catalog.tsv').read_text().splitlines()]
class Handler(BaseHTTPRequestHandler):
    def do_GET(self):
        q=parse_qs(urlparse(self.path).query).get('q',[''])[0]
        b=('\n'.join('\t'.join(row) for row in rows if row[2]==q)).encode()
        self.send_response(200);self.send_header('Content-Type','text/plain');self.end_headers();self.wfile.write(b)
    def log_message(self,*a):pass

def tasks():
    return [('hello','stdout.text',{'text'}),('sum_squares','stdout.number',{'limit'}),('sort_positive','file.sorted',{'input.path','output.path'}),('word_report','file.report',{'input.path','output.path'}),('compress','file.compressed',{'input.path','output.path'}),('restore','file.restored',{'input.path','output.path'}),('checksum','file.digest',{'input.path','output.path'}),('unsupported','file.shortest_path',{'input.path','output.path'})]

def execute(name,code,i,root,rng):
    # Independent fixture and oracle per case; each action runs in a fresh directory.
    work=root/name/str(i);work.mkdir(parents=True,exist_ok=True)
    path=work/'program.nxb';path.write_bytes(code)
    inp={'input.path':'input.dat','output.path':'result.dat'};expect=None;stdout=''
    if name=='hello':
        s='Hello World' if i==0 else rng.choice(['Sveika, pasaule!','NEURO-X','Hello '+str(rng.randrange(10**6)),''])
        inp={'text':s};stdout=s+'\n'
    elif name=='sum_squares':
        n=rng.randrange(0,10000);inp={'limit':n};stdout=str(n*(n+1)*(2*n+1)//6)+'\n'
    elif name=='sort_positive':
        values=[rng.randrange(-1000,1001) for _ in range(rng.randrange(0,300))]
        (work/'input.dat').write_text('\n'.join(map(str,values)),encoding='utf-8')
        positive_values=[]
        for v in values:
            if v>0:positive_values.append(v)
        positive_values.sort();expect=(''.join(str(v)+'\n' for v in positive_values)).encode()
    elif name=='word_report':
        vocab=['Zeme','Saule','Mars','KAĶIS','runcis','python','Python','ūdens','neirons','ZEME'];words=[rng.choice(vocab) for _ in range(rng.randrange(0,1000))]
        (work/'input.dat').write_text(' '.join(words),encoding='utf-8');counts={}
        for word in words:counts[word.lower()]=counts.get(word.lower(),0)+1
        ranked=sorted(counts,key=lambda word:(-counts[word],word));expect=''.join(f'{word}\t{counts[word]}\n' for word in ranked).encode()
    elif name in ('compress','restore','checksum'):
        raw=rng.randbytes(rng.randrange(0,8000)) if i%2 else (b'NEURO-X\x00\xff'*rng.randrange(0,1000))
        (work/'input.dat').write_bytes(zlib.compress(raw) if name=='restore' else raw)
        expect=raw if name in ('compress','restore') else hashlib.sha256(raw).hexdigest().encode()
    original=(work/'input.dat').read_bytes() if (work/'input.dat').exists() else None
    # Actual NX execution, with real stdout/files. Same interpreter as separate-process CLI.
    # Only generated fixed-capability bytecode is executed; working directory contains test fixtures.
    cwd=Path.cwd();buf=io.StringIO();err='';status=0
    try:
        os.chdir(work)
        with contextlib.redirect_stdout(buf):run(path.read_bytes(),inp)
    except Exception as e:status=1;err=repr(e)
    finally:os.chdir(cwd)
    actual=(work/'result.dat').read_bytes() if (work/'result.dat').exists() else None
    if name=='compress' and actual is not None:
        try:actual=zlib.decompress(actual)
        except zlib.error:actual=None
    ok=status==0 and buf.getvalue()==stdout and actual==expect and (original is None or original==(work/'input.dat').read_bytes())
    if not ok:print('FAIL',name,i,err,repr(buf.getvalue()),flush=True)
    return ok,buf.getvalue()

def main():
    t=time.perf_counter();base=(R/'v8/NX_MEMORY_V8.nxm').read_bytes()
    try:
        with urllib.request.urlopen(SOURCES['functions'],timeout=5) as r:r.read(100)
        net='reachable (not used by planner; local curated catalog still used)'
    except Exception as e:net=repr(e)
    print('DIRECT INTERNET',net,flush=True)
    server=ThreadingHTTPServer(('127.0.0.1',0),Handler);threading.Thread(target=server.serve_forever,daemon=True).start()
    p=Planner('http://127.0.0.1:'+str(server.server_port)+'/search');programs={};gen=R/'generated';gen.mkdir(exist_ok=True)
    empty=Planner();print('EMPTY OFFLINE',sum(empty.build(g,i) is not None for _,g,i in tasks()),'/8',flush=True)
    for name,goal,inp in tasks():
        c=p.build(goal,inp)
        if c:
            programs[name]=c;(gen/(name+'.nxb')).write_bytes(c);(gen/(name+'.nx')).write_text('\n'.join(f'{"INPUT" if op==0 else "CALL"} {key}'+(f' {n}' if op else '') for op,key,n in unpack(c))+'\n')
        print('PLAN',name, 'UNKNOWN' if c is None else f'{len(unpack(c))} instructions, {len(c)} bytes',flush=True)
    print('SEARCH',len(p.trace),'HTTP queries;',len(p.records),'learned operation records',flush=True)
    (R/'TRACE.tsv').write_text('goal\thits\toperations\n'+''.join('\t'.join(map(str,x))+'\n' for x in p.trace))
    server.shutdown();server.server_close()
    raw=save(base,p.records,programs);(R/'NX_MEMORY_PROGRAMMING.nxm').write_bytes(raw)
    print('MEMORY',len(base),len(raw),'delta',len(raw)-len(base),flush=True)
    # Offline re-planning with new process; retained V8 bytes and original V8 results validated.
    print(subprocess.check_output([sys.executable,str(R/'reload.py')],text=True).strip(),flush=True)
    rng=random.Random(20261217);total=0;correct=0
    with tempfile.TemporaryDirectory(prefix='nx_exec_') as d:
        root=Path(d)
        for name,code in programs.items():
            scores=[]
            for i in range(40):
                ok,out=execute(name,code,i,root,rng);scores.append(ok)
                if name=='hello' and i==0:print('REAL STDOUT',repr(out),flush=True)
            total+=len(scores);correct+=sum(scores);print('EXEC',name,sum(scores),'/',len(scores),flush=True)
            sample=root/name/'0';sample_dest=R/'samples'/name;sample_dest.mkdir(parents=True,exist_ok=True)
            for f in sample.iterdir():
                if f.name!='program.nxb':shutil.copyfile(f,sample_dest/f.name)
    print('SEPARATE PROCESS STDOUT',repr(subprocess.check_output([sys.executable,str(R/'nxvm.py'),str(gen/'hello.nxb'),"text='Hello World'"],text=True)),flush=True)
    print('TOTAL',correct,'/',total,'elapsed',round(time.perf_counter()-t,3),'seconds',flush=True)
    assert correct==total and len(programs)==7 and 'unsupported' not in programs
if __name__=='__main__':main()
