"""Compositional symbolic synthesis. Primitive operations are fixed; trees are discovered."""
from dataclasses import dataclass
import hashlib,struct,os
from pathlib import Path

# Bytecode: variables 0..7; constants 8..11 = -1,0,1,2; unary 16; binary 17..22.
ARITY={16:1,17:2,18:2,19:2,20:2,21:2,22:2}
NAMES={16:'NOT',17:'AND',18:'OR',19:'XOR',20:'+',21:'-',22:'*'}
COMM={17,18,19,20,22}
CONST=(-1,0,1,2)

def execute(code,inputs):
    s=[]
    for op in code:
        if op<8:s.append(inputs[op])
        elif op<12:s.append(CONST[op-8])
        elif op==16:s.append(1^s.pop())
        elif op in ARITY:
            b=s.pop();a=s.pop();s.append(apply(op,a,b))
        else:raise ValueError('bad opcode')
    if len(s)!=1:raise ValueError('bad program')
    return s[0]

def apply(op,a,b):
    if op==17:return a&b
    if op==18:return a|b
    if op==19:return a^b
    if op==20:return a+b
    if op==21:return a-b
    if op==22:return a*b
    raise ValueError('bad binary opcode')

def describe(code):
    s=[]
    for op in code:
        if op<8:s.append('x'+str(op+1))
        elif op<12:s.append(str(CONST[op-8]))
        elif op==16:s.append('(NOT '+s.pop()+')')
        else:
            b=s.pop();a=s.pop();s.append('('+a+' '+NAMES[op]+' '+b+')')
    return s[0]

@dataclass(frozen=True)
class Candidate:
    code:bytes
    value:object

# Compositional enumeration of ALL distinct signatures on the supplied inputs up to cost.
# Only operators and terminals are predefined, not target formulas or feature pairs/triples.
def synthesize(terminals,ops,max_cost,unary=None,binary=apply,key=lambda v:v):
    layers={i:[] for i in range(1,max_cost+1)}; seen=set();counts=[]
    def add(cost,code,v):
        k=key(v)
        if k in seen:return
        seen.add(k);layers[cost].append(Candidate(code,v))
    for op,v in terminals:add(1,bytes([op]),v)
    counts.append(len(layers[1]))
    for cost in range(2,max_cost+1):
        if unary:
            for a in layers[cost-1]:add(cost,a.code+bytes([16]),unary(a.value))
        for i in range(1,cost-1):
            j=cost-1-i
            for a in layers[i]:
                for b in layers[j]:
                    for op in ops:
                        if op in COMM and (i>j or (i==j and a.code>b.code)):continue
                        add(cost,a.code+b.code+bytes([op]),binary(op,a.value,b.value))
        counts.append(len(layers[cost]))
    return [c for layer in layers.values() for c in layer],counts

H=struct.Struct('<4sQQ32s');ENTRY=struct.Struct('<HBH')
def pack(base,programs):
    p=bytearray(struct.pack('<I',len(programs)))
    for ident,(kind,code) in sorted(programs.items()):p+=ENTRY.pack(ident,kind,len(code))+code
    return H.pack(b'NXE7',len(base),len(p),hashlib.sha256(base+p).digest())+base+p

def load(raw):
    magic,nb,np,d=H.unpack_from(raw);payload=raw[H.size:]
    if magic!=b'NXE7' or len(payload)!=nb+np or hashlib.sha256(payload).digest()!=d:raise ValueError('invalid NXE7')
    base=payload[:nb];p=payload[nb:];n,=struct.unpack_from('<I',p);i=4;out={}
    for _ in range(n):
        ident,kind,l=ENTRY.unpack_from(p,i);i+=ENTRY.size
        if ident in out or kind not in (0,1) or l<1 or i+l>len(p):raise ValueError('invalid entry')
        code=p[i:i+l];i+=l
        allowed=(set(range(8))|{9,10,16,17,18,19}) if kind==0 else ({0,1,2,8,9,10,11,20,21,22})
        if any(op not in allowed for op in code):raise ValueError('invalid opcode')
        execute(code,[0]*8);out[ident]=(kind,code)
    if i!=len(p):raise ValueError('trailing data')
    return base,out

def save(path,raw):
    path=Path(path);tmp=path.with_suffix('.tmp')
    with tmp.open('wb') as f:f.write(raw);f.flush();os.fsync(f.fileno())
    os.replace(tmp,path)

class Core:
    """V7 runtime: keep V6 unchanged; use a validated program for its own world only."""
    def __init__(self,raw):
        import nx_curiosity as v6
        self.v6=v6;self.base,self.programs=load(raw)
        _,self.memory,self.models=v6.load(self.base)
    def exception(self,world,context):
        if not 0<=context<256:raise ValueError('context out of range')
        p=self.programs.get(world)
        if p and p[0]==0:return execute(p[1],tuple((context>>i)&1 for i in range(8)))
        model=self.models.get(world)
        return model.predict_exception(context) if model else None
    def decide(self,world,facts,a,b,context):
        model=self.models[world];rule=self.memory.rules[model.rule_index][0];direct=set(facts)
        if (a,b) in rule.body(self.v6.graph(direct)):
            e=self.exception(world,context)
            if e is not None:direct.add((a,rule.head,b,rule.sign^e))
        return self.v6.status(direct,a,rule.head,b)
    def arithmetic(self,ident,inputs):
        if len(inputs)!=3 or not all(isinstance(x,int) for x in inputs):raise ValueError('three integer inputs required')
        p=self.programs.get(ident)
        return execute(p[1],inputs) if p and p[0]==1 else None
