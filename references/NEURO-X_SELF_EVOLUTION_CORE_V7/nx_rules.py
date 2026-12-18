"""V5 rule induction, controlled binary relations, no LLM/JSON. Host prototype."""
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
import hashlib,struct,os
from nx_logic import Logic
from association_v2 import vi,Reader
H=struct.Struct('<4sQQ32s')
# Hypothesis language, not learned: implication, reversal, conjunction, chain.
# All relation IDs, directions, target signs and combinations are discovered.
@dataclass(frozen=True,order=True)
class Rule:
    kind:int; p:int; q:int; head:int; sign:int
    def body(self,g):
        a=g.get(self.p,set()); b=g.get(self.q,set())
        if self.kind==0:return a
        if self.kind==1:return {(y,x) for x,y in a}
        if self.kind==2:return a&b
        idx=defaultdict(set)
        for y,z in b:idx[y].add(z)
        return {(x,z) for x,y in a for z in idx[y] if x!=z}

def graph(facts):
    fs=set(facts);g=defaultdict(set)
    for a,r,b,s in fs:
        if s and (a,r,b,0) not in fs:g[r].add((a,b))
    return g

def discover(train,labels,valid,vlabels,min_train=8,min_valid=5):
    tg,vg=graph(train),graph(valid);rels=sorted(tg);head=sorted({r for a,r,b,s in labels});
    def index(rows):
        d=defaultdict(set)
        for a,r,b,s in rows:d[r,s].add((a,b))
        return d
    tl,vl=index(labels),index(vlabels); accepted=[]; pre=0; examined=0
    for k in range(4):
        for p in rels:
            for q in ([p] if k<2 else rels):
                if k==2 and p>=q:continue
                body=Rule(k,p,q,0,1);t=body.body(tg)
                if not t:continue
                v=body.body(vg)
                for h in head:
                    if k==0 and p==h:continue # tautology
                    if k==2 and h in (p,q):continue
                    for s in (0,1):
                        examined+=1
                        nt=len(t&tl[h,s]); bad=len(t&tl[h,1-s]);
                        if nt<min_train or bad:continue
                        pre+=1
                        nv=len(v&vl[h,s]);bad2=len(v&vl[h,1-s]);
                        if nv>=min_valid and not bad2:accepted.append((Rule(k,p,q,h,s),nt,nv))
    # A conjunction is redundant when a simpler validated implication suffices.
    validated=len(accepted)
    simple={(r.p,r.head,r.sign) for r,_,_ in accepted if r.kind==0}
    accepted=[(r,nt,nv) for r,nt,nv in accepted if not (r.kind==2 and ((r.p,r.head,r.sign) in simple or (r.q,r.head,r.sign) in simple))]
    return sorted(accepted),examined,pre,validated

def predict(facts,rules,rounds=8):
    # Recompute each round; conflicted premise links never enter the body graph.
    # If cyclic conflict causes nonconvergence, report error, not certainty.
    direct=set(facts);now=direct.copy();seen=set()
    for _ in range(rounds):
        g=graph(now);new=direct|{(a,r.head,b,r.sign) for r,_,_ in rules for a,b in r.body(g)}
        if new==now:return now
        key=frozenset(new)
        if key in seen:raise ValueError('nonconvergent rule cycle')
        seen.add(key);now=new
    raise ValueError('inference round limit')

def status(fs,a,r,b):
    p=(a,r,b,1) in fs;n=(a,r,b,0) in fs
    return 'CONFLICT' if p and n else 'SUPPORTED' if p else 'REFUTED' if n else 'UNKNOWN'

def signal(state):
    p=int(state in ('SUPPORTED','CONFLICT'));n=int(state in ('REFUTED','CONFLICT'))
    wave=tuple(p*(1-2*(i&1))+n*(1-2*((i>>1)&1)) for i in range(16))
    a=sum(x*(1-2*(i&1)) for i,x in enumerate(wave))//16
    b=sum(x*(1-2*((i>>1)&1)) for i,x in enumerate(wave))//16
    assert (a,b)==(p,n)
    return wave,(255*a,255*b),(a,b)

class Memory:
    def __init__(self,logic,rules=(),facts=()):self.logic=logic;self.rules=list(rules);self.facts=set(facts)
    def pack(self):
        base=self.logic.pack();p=bytearray(vi(len(self.rules)))
        for r,nt,nv in sorted(self.rules):
            for x in (r.kind,r.p,r.q,r.head,r.sign,nt,nv):p+=vi(x)
        p+=vi(len(self.facts))
        for f in sorted(self.facts):
            for x in f:p+=vi(x)
        payload=base+p
        return H.pack(b'NXR5',len(base),len(p),hashlib.sha256(payload).digest())+payload
    @classmethod
    def load(cls,raw):
        m,nb,np,h=H.unpack_from(raw);p=raw[H.size:]
        if m!=b'NXR5' or nb+np!=len(p) or hashlib.sha256(p).digest()!=h:raise ValueError('bad NXR5')
        logic=Logic.load(p[:nb]);r=Reader(p[nb:]);rules=[];n=len(logic.brain.words)
        for _ in range(r.v()):
            k,a,b,c,s,nt,nv=(r.v() for _ in range(7))
            if k>3 or max(a,b,c)>=n or s>1 or min(nt,nv)<1:raise ValueError('bad rule')
            rules.append((Rule(k,a,b,c,s),nt,nv))
        count=r.v();facts=set()
        for _ in range(count):
            a,b,c,s=(r.v() for _ in range(4))
            if max(a,b,c)>=n or s>1:raise ValueError('bad fact')
            facts.add((a,b,c,s))
        if len(facts)!=count or r.i!=len(r.b):raise ValueError('bad payload')
        return cls(logic,rules,facts)
    def save(self,path):
        path=Path(path);tmp=path.with_suffix('.tmp')
        with tmp.open('wb') as f:f.write(self.pack());f.flush();os.fsync(f.fileno())
        os.replace(tmp,path)
