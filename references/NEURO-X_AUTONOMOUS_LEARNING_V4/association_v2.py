"""NX-MEMORY V2 experiment. Standard-library Python + numpy for signal checks.
Usage: python nx_scale.py; python nx_scale.py --read NX_MEMORY.nxm
No JSON. Offline replay of source texts; no network in this program."""
import re,struct,hashlib,time,sys,subprocess,random,zlib,gzip,resource
from collections import Counter
from pathlib import Path
import numpy as np
R=Path(__file__).resolve().parent
TOKEN=re.compile(r'[^\W_]+',re.UNICODE)
H=struct.Struct('<4sQ32s')
def vi(x):
    b=bytearray()
    while x>=128: b.append((x&127)|128); x>>=7
    b.append(x); return b
class Reader:
    def __init__(self,b): self.b=b; self.i=0
    def take(self,n):
        if n<0 or self.i+n>len(self.b): raise ValueError('truncated')
        p=self.i; self.i+=n; return self.b[p:self.i]
    def v(self):
        n=0
        for k in range(10):
            x=self.take(1)[0]; n|=(x&127)<<(k*7)
            if x<128:return n
        raise ValueError('varint overflow')
class Brain:
    def __init__(self):self.words=[];self.ids={};self.edges=[];self.docs={};self.tokens=0
    def word(self,w):
        if w not in self.ids:self.ids[w]=len(self.words);self.words.append(w);self.edges.append(Counter())
        return self.ids[w]
    def learn(self,name,raw):
        h=hashlib.sha256(raw).digest()
        if h in self.docs:return False
        for line in raw.decode('utf-8','replace').splitlines():
            ids=[self.word(w) for w in TOKEN.findall(line.casefold())];self.tokens+=len(ids)
            for a,b in zip(ids,ids[1:]):
                self.edges[a][2*b+1]+=1;self.edges[b][2*a]+=1
        self.docs[h]=name;return True
    def pack(self):
        p=bytearray();p+=vi(len(self.words));p+=vi(self.tokens);p+=vi(len(self.docs))
        for h,n in self.docs.items():
            b=n.encode();p+=h+vi(len(b))+b
        for w in self.words:
            b=w.encode();p+=vi(len(b))+b
        for es in self.edges:
            p+=vi(len(es));last=-1
            for k,v in sorted(es.items()):p+=vi(k-last)+vi(v);last=k
        return H.pack(b'NXM2',len(p),hashlib.sha256(p).digest())+p
    @classmethod
    def load(cls,raw):
        m,n,h=H.unpack_from(raw);p=raw[H.size:]
        if m!=b'NXM2' or n!=len(p) or hashlib.sha256(p).digest()!=h:raise ValueError('bad snapshot')
        r=Reader(p);b=cls();nw=r.v();b.tokens=r.v();nd=r.v()
        for _ in range(nd):
            h=r.take(32);b.docs[h]=r.take(r.v()).decode()
        for _ in range(nw):b.word(r.take(r.v()).decode())
        if len(b.words)!=nw:raise ValueError('duplicate word')
        for es in b.edges:
            last=-1
            for _ in range(r.v()):
                k=last+r.v();v=r.v()
                if k<=last or k>=2*nw or not v:raise ValueError('bad edge')
                es[k]=v;last=k
        if r.i!=len(p):raise ValueError('trailing bytes')
        return b
    def signature(self):
        return hashlib.sha256(self.pack()).hexdigest()
    def signal(self,w):
        # A context address defines a Fourier bin; amplitude derived from learned count.
        n=1<<(max(2*len(self.words)+2,2)-1).bit_length();v=np.zeros(n+1)
        es=self.edges[self.ids[w]]
        for k,c in es.items():v[k+1]=np.sqrt(c)
        norm=np.linalg.norm(v)
        if norm:v/=norm
        wave=np.fft.irfft(v,n=2*n);back=np.fft.rfft(wave).real
        # Pixels and pulses are views of the same state, not extra saved knowledge.
        pixels=np.rint(np.clip(v,0,1)*255).astype(np.uint8);pulses=(v>=.15).astype(np.uint8)
        return v,wave,back,pixels,pulses
    def neighbors(self,w):
        es=self.edges[self.ids[w]];return [(('L' if k%2==0 else 'R'),self.words[k//2],c) for k,c in es.most_common(5)]

def main():
    b=Brain();total=0; rows=[];raws=[];start=time.perf_counter()
    for f in sorted((R/'input').glob('*.txt')):
        raw=f.read_bytes();t=time.perf_counter();ok=b.learn(f.name,raw);dt=time.perf_counter()-t
        if not ok:continue
        raws.append((f.name,raw));total+=len(raw);p=b.pack();rows.append((f.name,len(raw),total,len(b.words),sum(map(len,b.edges)),len(p),round(dt*1000,2)))
    p=b.pack(); (R/'NX_MEMORY.nxm').write_bytes(p);assert Brain.load(p).pack()==p
    t=time.perf_counter(); loaded=Brain.load(p);loadtime=time.perf_counter()-t
    sig=subprocess.check_output([sys.executable,__file__,'--read',str(R/'NX_MEMORY.nxm')],text=True).strip();assert sig==b.signature()
    before=b.signature();t=time.perf_counter();dups=sum(not b.learn(n,raw) for _ in range(10) for n,raw in raws);dup_time=time.perf_counter()-t;assert b.signature()==before
    rng=random.Random(20261217);queries=[w for w in ['earth','python','water','http','alice','darcy','file','network'] if w in b.ids]; pool=[w for w,e in zip(b.words,b.edges) if e];queries+=rng.sample(pool,min(56,len(pool)))
    err=0;equal=0;t=time.perf_counter()
    for w in queries:
        v,wave,back,pix,pulse=b.signal(w);err=max(err,float(np.max(abs(v-back))));a=loaded.signal(w);equal+=int(np.array_equal(wave,a[1]) and np.array_equal(pix,a[3]) and np.array_equal(pulse,a[4]))
    sigtime=time.perf_counter()-t;assert equal==len(queries) and err<1e-10
    print('SOURCE\tBYTES\tTOTAL\tNEURONS\tDIRECTED_EDGES\tSNAPSHOT\tLEARN_MS')
    for row in rows:print(*row,sep='\t')
    print('TOTAL',total,'DOCS',len(raws),'TOKENS',b.tokens,'NEURONS',len(b.words),'EDGES',sum(map(len,b.edges)),'SNAPSHOT',len(p),'ZLIB_RAW',len(zlib.compress(b''.join(x[1] for x in raws),9)))
    print('DUPLICATES',dups,'REPLAY_BYTES',total*10,'GROWTH',len(b.pack())-len(p),'DUP_MS',round(dup_time*1000,2))
    print('SIGNALS',equal,'MAX_ERR',err,'MEAN_SIGNAL_PAIR_MS',sigtime*1000/len(queries),'LOAD_MS',loadtime*1000,'CROSS_PROCESS',sig==before,'PEAK_RSS_KIB',resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
    for w in queries[:8]:print('ASSOC',w,b.neighbors(w))
    print('ELAPSED',time.perf_counter()-start)
if __name__=='__main__':
    if len(sys.argv)>2 and sys.argv[1]=='--read': print(Brain.load(Path(sys.argv[2]).read_bytes()).signature())
    else:main()
