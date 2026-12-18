"""NX logic layer on NXM2. No JSON, no LLM, no external network.
Controlled Latvian input; four-valued evidence, explicit universal rules.
"""
from collections import defaultdict, deque
from pathlib import Path
import re, struct, hashlib, os, sys, tempfile, math
from association_v2 import Brain, Reader, vi

ROOT=Path(__file__).resolve().parent
HEADER=struct.Struct('<4sQQ32s')
# Relation IDs are stable part of the native format.
TYPE, PROP, ALL, ORBIT = range(4)
RELATIONS=('ir','piemīt','visiem piemīt','riņķo ap')
PATTERNS=[(ALL,False,r'katram (.+?) nepiemīt (.+)'),(ALL,True,r'katram (.+?) piemīt (.+)'),
          (ORBIT,False,r'(.+?) neriņķo ap (.+)'),(ORBIT,True,r'(.+?) riņķo ap (.+)'),
          (PROP,False,r'(.+?) nepiemīt (.+)'),(PROP,True,r'(.+?) piemīt (.+)'),
          (TYPE,False,r'(.+?) nav (.+)'),(TYPE,True,r'(.+?) ir (.+)')]
TERM=re.compile(r'[^\W_]+(?:[ -][^\W_]+)*',re.UNICODE)
# Restricted grammar: reject compound clauses rather than guess.
STOP=set('un vai bet jo ka ja tomēr ne nav ir piemīt nepiemīt katram riņķo neriņķo ap'.split())
def parse(text):
    t=' '.join(text.strip().casefold().removesuffix('.').split())
    for rel,sign,p in PATTERNS:
        m=re.fullmatch(p,t)
        if m:
            a,b=m.groups()
            if all(TERM.fullmatch(x) and not (set(x.split()) & STOP) for x in (a,b)):
                return a,rel,b,sign
    raise ValueError('unsupported controlled sentence: '+text)

def string(s):
    b=s.encode('utf-8');return vi(len(b))+b

def readstr(r):return r.take(r.v()).decode('utf-8')

def insert_proof(bucket,p):
    # Keep minimal source-group sets; do not count duplicate/copy as corroboration.
    if any(q<=p for q in bucket):return False
    bucket.difference_update([q for q in bucket if p<q]);bucket.add(p);return True

class Logic:
    def __init__(self,brain):
        self.brain=brain;self.sources=[];self.source_ids={};self.direct=defaultdict(set)
        self.proofs={};self.dirty=True
    def source(self,name,group):
        if not name or not group:raise ValueError('source/group missing')
        k=(name,group)
        if k not in self.source_ids:self.source_ids[k]=len(self.sources);self.sources.append(k)
        return self.source_ids[k]
    def learn(self,text,source,group):
        a,r,b,sign=parse(text);s=self.source(source,group)
        k=(self.brain.word(a),r,self.brain.word(b),int(sign))
        old=len(self.direct[k]);self.direct[k].add(s)
        changed=len(self.direct[k])!=old;self.dirty|=changed;return changed
    def infer(self):
        # Positive type links transitively combine. Universal properties only
        # propagate when explicitly marked universal. Negative type statements
        # are NOT automatically propagated. Contradictions do not imply everything.
        self.proofs=defaultdict(set);agenda=deque();by_subject=defaultdict(set);by_object=defaultdict(set)
        # Any explicitly disputed positive premise is ineligible for inference.
        # Negative universal rules are deliberately not applied in V3.
        blocked={(a,r,b,1) for a,r,b,s in self.direct if not s}
        def add(k,p):
            if insert_proof(self.proofs[k],p):
                if k[3] and k[1] in (TYPE,ALL) and k not in blocked:
                    by_subject[(k[1],k[0])].add(k)
                    if k[1]==TYPE:by_object[k[2]].add(k)
                agenda.append((k,p))
        for k,ss in self.direct.items():
            for s in ss:add(k,frozenset([self.sources[s][1]]))
        while agenda:
            k,p=agenda.popleft()
            if p not in self.proofs[k]:continue
            a,r,b,sign=k
            if not sign or k in blocked:continue
            if r==TYPE:
                for k2 in tuple(by_subject[(TYPE,b)]):
                    for q in tuple(self.proofs[k2]):
                        if a!=k2[2]:add((a,TYPE,k2[2],1),p|q)
                for k2 in tuple(by_object[a]):
                    for q in tuple(self.proofs[k2]):
                        if k2[0]!=b:add((k2[0],TYPE,b,1),p|q)
                for k2 in tuple(by_subject[(ALL,b)]):
                    for q in tuple(self.proofs[k2]):add((a,PROP,k2[2],1),p|q)
            elif r==ALL:
                for k2 in tuple(by_object[a]):
                    for q in tuple(self.proofs[k2]):add((k2[0],PROP,b,1),p|q)
        self.dirty=False
    def query(self,text):
        a,r,b,sign=parse(text);a=self.brain.ids.get(a);b=self.brain.ids.get(b)
        if self.dirty:self.infer()
        k=(a,r,b,int(sign));op=(a,r,b,1-int(sign));p=self.proofs.get(k,set());n=self.proofs.get(op,set())
        status=('CONFLICT' if n else 'SUPPORTED') if p else ('REFUTED' if n else 'UNKNOWN')
        groups=lambda k: sorted({self.sources[s][1] for s in self.direct.get(k,())})
        return status,sorted(map(sorted,p)),sorted(map(sorted,n)),groups(k),groups(op)
    def signal(self,text):
        # Orthogonal Walsh signatures, independent positive/negative channels.
        # The sign of a channel is not truth; amplitudes mark evidence existence.
        _,p,n,_,_=self.query(text);a,b=int(bool(p)),int(bool(n));N=16
        h1=[1 if (i&1)==0 else -1 for i in range(N)]
        h2=[1 if (i&2)==0 else -1 for i in range(N)]
        wave=tuple(a*x+b*y for x,y in zip(h1,h2))
        rec=(sum(x*y for x,y in zip(wave,h1))//N,sum(x*y for x,y in zip(wave,h2))//N)
        assert rec==(a,b)
        return wave,tuple(255*x for x in rec),rec # pixels, threshold pulses
    def pack(self):
        # All learned weights and association edges use the same shared dictionary.
        base=self.brain.pack();p=bytearray(vi(len(self.sources)))
        for n,g in self.sources:p+=string(n)+string(g)
        p+=vi(len(self.direct))
        for (a,r,b,s),src in sorted(self.direct.items()):
            p+=vi(a)+vi(r)+vi(b)+vi(s)+vi(len(src))
            for i in sorted(src):p+=vi(i)
        payload=base+p
        return HEADER.pack(b'NXL3',len(base),len(p),hashlib.sha256(payload).digest())+payload
    @classmethod
    def load(cls,raw):
        magic,nb,np,h=HEADER.unpack_from(raw);p=raw[HEADER.size:]
        if magic!=b'NXL3' or nb+np!=len(p) or hashlib.sha256(p).digest()!=h:raise ValueError('invalid snapshot')
        b=cls(Brain.load(p[:nb]));r=Reader(p[nb:]);ns=r.v()
        for _ in range(ns):b.source(readstr(r),readstr(r))
        if len(b.sources)!=ns:raise ValueError('duplicate source')
        nf=r.v()
        for _ in range(nf):
            a,rel,z,s=(r.v() for _ in range(4));k=(a,rel,z,s)
            if a>=len(b.brain.words) or z>=len(b.brain.words) or rel>=len(RELATIONS) or s>1 or k in b.direct:raise ValueError('invalid fact')
            count=r.v();ss={r.v() for _ in range(count)}
            if len(ss)!=count or not ss or max(ss)>=ns:raise ValueError('invalid source reference')
            b.direct[k]=ss
        if r.i!=len(r.b):raise ValueError('trailing bytes')
        return b
    def save(self,path):
        # Host adapter only: atomic file replacement, no raw-disk write.
        path=Path(path);tmp=path.with_suffix('.tmp')
        with tmp.open('wb') as f:f.write(self.pack());f.flush();os.fsync(f.fileno())
        os.replace(tmp,path)
        if hasattr(os,'O_DIRECTORY'):
            fd=os.open(path.parent,os.O_DIRECTORY)
            try:os.fsync(fd)
            finally:os.close(fd)

if __name__=='__main__':
    b=Logic.load(Path(sys.argv[1]).read_bytes());print(hashlib.sha256(b.pack()).hexdigest())
    for q in sys.argv[2:]:print(q,b.query(q),b.signal(q)[2],sep='\t')
