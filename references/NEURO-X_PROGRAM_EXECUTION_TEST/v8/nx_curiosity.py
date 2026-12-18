"""V6 active experiment selection; native binary extension of NXR5. No JSON."""
from dataclasses import dataclass
from pathlib import Path
import hashlib,struct,os
from nx_rules import Memory,graph,status,signal
FEATURES=8
DOMAIN=tuple(range(1<<FEATURES))
BUDGET=16
# Hypothesis: exception iff specified bits are present/absent. No exception = (0,0,0).
# Templates are programmed; exact feature conditions are learned from observed answers.
INITIAL=((0,0,0),)+tuple((1,1<<i,0) for i in range(FEATURES))+tuple((1,pos,neg) for i in range(FEATURES) for j in range(i+1,FEATURES) for pos,neg in (( (1<<i)|(1<<j),0),(1<<i,1<<j),(1<<j,1<<i)))
CANDIDATES=INITIAL+tuple((kind,(1<<i)|(1<<j),0) for kind in (2,3) for i in range(FEATURES) for j in range(i+1,FEATURES))
def exception(h,x):
    enabled,pos,neg=h
    if enabled==2:return (x&pos).bit_count()%2
    if enabled==3:return int(bool(x&pos))
    return int(bool(enabled) and x&pos==pos and not x&neg)
# Bitset of hypotheses predicting an exception per query.
ALL=(1<<len(CANDIDATES))-1
INITIAL_MASK=(1<<len(INITIAL))-1
YES=tuple(sum(1<<i for i,h in enumerate(CANDIDATES) if exception(h,x)) for x in DOMAIN)
@dataclass
class Learner:
    rule_index:int
    evidence:dict
    def __init__(self,rule_index,evidence=(),allow_expand=True):
        self.rule_index=rule_index;self.evidence={};self.possible=INITIAL_MASK;self.expanded=False;self.allow_expand=allow_expand
        for x,y in evidence:self.observe(x,y)
    def observe(self,x,y):
        if x not in DOMAIN or y not in (0,1):raise ValueError('bad observation')
        if x in self.evidence and self.evidence[x]!=y:raise ValueError('inconsistent repeated oracle')
        self.evidence[x]=y;self.possible &= YES[x] if y else ALL^YES[x]
        if not self.possible and self.allow_expand and not self.expanded:
            self.expanded=True;self.possible=ALL
            for q,v in self.evidence.items():self.possible &= YES[q] if v else ALL^YES[q]
    def choose(self,rng,active=True):
        unseen=[x for x in DOMAIN if x not in self.evidence]
        if not unseen:raise ValueError('domain exhausted')
        if not active:return rng.choice(unseen)
        n=self.possible.bit_count()
        # Maximize disagreement; once decided, maximize coverage to challenge the model.
        def score(x):
            yes=(self.possible&YES[x]).bit_count()
            distance=min(((x^q).bit_count() for q in self.evidence),default=FEATURES)
            return min(yes,n-yes),distance
        best=max(map(score,unseen));return rng.choice([x for x in unseen if score(x)==best])
    def predict_exception(self,x):
        if not self.possible:return None
        yes=self.possible&YES[x]
        if not yes:return 0
        if yes==self.possible:return 1
        return None
    def decide(self,rule,facts,a,b,context):
        # Only isolated single-rule application, not a global fixed-point replacement.
        direct=set(facts);target=(a,rule.head,b)
        if (a,b) in rule.body(graph(direct)):
            e=self.predict_exception(context)
            if e is not None:direct.add((*target,rule.sign^e))
        return status(direct,*target)
H=struct.Struct('<4sQQ32s');COUNT=struct.Struct('<I');ENTRY=struct.Struct('<HBH')
def pack(base,models):
    p=bytearray(COUNT.pack(len(models)))
    for world,m in sorted(models.items()):
        p+=ENTRY.pack(world,m.rule_index,len(m.evidence))
        for x,y in sorted(m.evidence.items()):p+=bytes((x,y))
    return H.pack(b'NXC6',len(base),len(p),hashlib.sha256(base+p).digest())+base+p

def load(raw):
    magic,nb,np,digest=H.unpack_from(raw);payload=raw[H.size:]
    if magic!=b'NXC6' or len(payload)!=nb+np or hashlib.sha256(payload).digest()!=digest:raise ValueError('bad NXC6')
    base=payload[:nb];mem=Memory.load(base);p=payload[nb:];n,=COUNT.unpack_from(p);i=COUNT.size;models={}
    for _ in range(n):
        world,r,nn=ENTRY.unpack_from(p,i);i+=ENTRY.size
        if r>=len(mem.rules) or world in models or nn>256 or i+2*nn>len(p):raise ValueError('bad record')
        evidence=[tuple(p[k:k+2]) for k in range(i,i+2*nn,2)];i+=2*nn
        m=Learner(r,evidence)
        if len(m.evidence)!=nn:raise ValueError('duplicate evidence')
        models[world]=m
    if i!=len(p):raise ValueError('trailing data')
    return base,mem,models

def save(path,raw):
    path=Path(path);tmp=path.with_suffix('.tmp')
    with tmp.open('wb') as f:f.write(raw);f.flush();os.fsync(f.fileno())
    os.replace(tmp,path)
