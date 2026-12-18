"""V8: automatic abstraction of V7 arithmetic programs; bounded symbolic synthesis."""
import hashlib, struct, itertools, random, time, sys, subprocess, zlib
from pathlib import Path
from collections import Counter
from nx_evolution import load as load7, execute as exec7, save, describe
R=Path(__file__).resolve().parent
P={20:2,21:2,22:2}; C=(-1,0,1,2)

def abstract(base):
    _, programs=load7(base); out={}; seen=set()
    for ident,(kind,code) in sorted(programs.items()):
        if kind!=1:continue
        # Parameters assigned by first occurrence; repeated variable remains shared.
        ids=list(dict.fromkeys(x for x in code if x<8)); norm=bytes(ids.index(x) if x<8 else x for x in code)
        if norm in seen:continue
        seen.add(norm);out[64+len(out)]=(len(ids),norm)
    return out

def ev(code, p, macros):
    s=[]
    for op in code:
        if op<8:s.append(p[op])
        elif op<12:s.append(C[op-8])
        elif op in P:
            b=s.pop();a=s.pop();s.append(a+b if op==20 else a-b if op==21 else a*b)
        elif op in macros:
            n,body=macros[op]; args=s[-n:];del s[-n:];s.append(exec7(body,args))
        else:raise ValueError('opcode')
    if len(s)!=1:raise ValueError('stack')
    return s[0]

def vector(op, args, macros):
    if op in P:
        a,b=args
        if op==20:return tuple(x+y for x,y in zip(a,b))
        if op==21:return tuple(x-y for x,y in zip(a,b))
        return tuple(x*y for x,y in zip(a,b))
    n,code=macros[op];s=[]
    for q in code:
        if q<8:s.append(args[q])
        elif q<12:s.append((C[q-8],)*len(args[0]))
        else:
            b=s.pop();a=s.pop();s.append(vector(q,(a,b),{}))
    return s[0]

def partitions(n,k):
    if k==1:
        if n>=1:yield (n,)
    else:
        for i in range(1,n-k+2):
            for rest in partitions(n-i,k-1):yield (i,)+rest

def pool(points,macros,budget):
    layers=[[] for _ in range(budget+1)]; seen={}; attempts=0
    def add(code, sig, cost):
        nonlocal attempts
        attempts+=1
        if sig not in seen:seen[sig]=code;layers[cost].append((code,sig))
    for i in range(3):add(bytes([i]),tuple(p[i] for p in points),1)
    for i,c in enumerate(C):add(bytes([8+i]),(c,)*len(points),1)
    ops=P|{op:a for op,(a,_) in macros.items()}
    for cost in range(2,budget+1):
        for op,arity in ops.items():
            for sizes in partitions(cost-1,arity):
                if op in (20,22) and sizes[0]>sizes[1]:continue
                for terms in itertools.product(*(layers[s] for s in sizes)):
                    if op in (20,22) and sizes[0]==sizes[1] and terms[0][0]>terms[1][0]:continue
                    add(b''.join(t[0] for t in terms)+bytes([op]),vector(op,[t[1] for t in terms],macros),cost)
    return seen,attempts,[len(l) for l in layers]

def pts(rng,n,lo,hi,excluded=()):
    seen=set(excluded);out=[]
    while len(out)<n:
        p=tuple(rng.randint(lo,hi) for _ in range(3))
        if p not in seen:seen.add(p);out.append(p)
    return out

# Target equations are confined to the test harness; not passed to the synthesizer.
FUNCS=[lambda x,y,z:(x+y)*z+x,lambda x,y,z:(x*y+z)*y,lambda x,y,z:(x-y)*z+z,lambda x,y,z:(x*x+y)*z,lambda x,y,z:2-(x*y)+z,lambda x,y,z:2*(x+y)+z,lambda x,y,z:(x*x+y)*(z+1),lambda x,y,z:(x+y)*(z+x),lambda x,y,z:x*x+y*y+z,lambda x,y,z:abs(x-y),lambda x,y,z:(x+y)%7,lambda x,y,z:x//(abs(y)+1)]

def encode(base,macros,learned):
    p=bytearray(struct.pack('<H',len(macros)))
    for op,(a,c) in sorted(macros.items()):p+=bytes([op,a,len(c)])+c
    p+=struct.pack('<H',len(learned))
    for ident,c in sorted(learned.items()):p+=struct.pack('<HB',ident,len(c))+c
    return struct.pack('<4sII32s',b'NXE8',len(base),len(p),hashlib.sha256(base+p).digest())+base+p

def decode(raw):
    h=struct.Struct('<4sII32s');magic,b,n,d=h.unpack_from(raw);p=raw[h.size:];assert magic==b'NXE8' and len(p)==b+n and hashlib.sha256(p).digest()==d
    base=p[:b];p=p[b:];i=2;macros={}
    for _ in range(struct.unpack_from('<H',p)[0]):
        op,a,l=p[i:i+3];i+=3;macros[op]=(a,p[i:i+l]);i+=l
    n=struct.unpack_from('<H',p,i)[0];i+=2;learned={}
    for _ in range(n):
        ident,l=struct.unpack_from('<HB',p,i);i+=3;learned[ident]=p[i:i+l];i+=l
    assert i==len(p);return base,macros,learned

def expand_len(code,macros):
    s=[]
    for op in code:
        if op<12:s.append(1)
        elif op in P:b=s.pop();a=s.pop();s.append(a+b+1)
        else:
            n,c=macros[op];args=s[-n:];del s[-n:];s.append(sum(args[q] if q<8 else 1 for q in c))
    return s[0]

def reload():
    b,m,l=decode((R/'NX_MEMORY_V8.nxm').read_bytes());assert b==(R/'NX_MEMORY_V7.nxm').read_bytes();n=0
    for line in (R/'EVAL.tsv').read_text().splitlines()[1:]:
        ident,x,y,z,w,got=line.split('\t');ident=int(ident);v=ev(l[ident],(int(x),int(y),int(z)),m) if ident in l else None;assert str(v)==got;n+=1
    print('RELOAD',n,'identical; V7 byte exact')

def main():
    start=time.perf_counter();base=(R/'NX_MEMORY_V7.nxm').read_bytes();macros=abstract(base);print('MACROS',[(op,a,describe(c)) for op,(a,c) in macros.items()],flush=True)
    rng=random.Random(20261217);train=pts(rng,24,-5,5);valid=pts(rng,48,-12,12,train);test=pts(rng,256,-40,40,train+valid);tasks=[]
    for i,f in enumerate(FUNCS):
        for perm in [(0,1,2),(2,0,1),(1,2,0)]:tasks.append((i,lambda p,f=f,perm=perm:f(*(p[k] for k in perm))))
    learned={};rows=[]
    for name,m,budget in [('V7_cost5',{},5),('V8_cost5',macros,5),('V7_cost7',{},7),('V8_cost6',macros,6)]:
        t=time.perf_counter();seen,attempts,layers=pool(train,m,budget);elapsed=time.perf_counter()-t;count=Counter();details=[]
        for ident,(kind,f) in enumerate(tasks):
            c=seen.get(tuple(map(f,train)))
            if c is not None and not all(ev(c,p,m)==f(p) for p in valid):count['rejected']+=1;c=None
            if c is not None:count['learned']+=1;details.append((ident,c.hex(),len(c),expand_len(c,m)))
            for p in test:
                w=f(p);got=ev(c,p,m) if c else None;count['correct']+=got==w;count['unknown']+=got is None;count['wrong']+=got is not None and got!=w
                if name=='V8_cost6':rows.append((ident,*p,w,got))
            if name=='V8_cost6' and c is not None:learned[ident]=c
        print(name,'seconds',round(elapsed,4),'attempts',attempts,'unique',len(seen),'layers',layers,'scores',dict(count),'program_bytes',sum(d[2] for d in details),'expanded_bytes',sum(d[3] for d in details),flush=True)
        if name=='V8_cost6':(R/'PROGRAMS.tsv').write_text('id\tbytecode_hex\tcompact\texpanded\n'+''.join('\t'.join(map(str,d))+'\n' for d in details))
    raw=encode(base,macros,learned);save(R/'NX_MEMORY_V8.nxm',raw);assert decode(raw)==(base,macros,learned)
    bad=bytearray(raw);bad[-1]^=1
    try:decode(bad)
    except AssertionError:print('CORRUPTION detected')
    else:raise AssertionError('corruption accepted')
    (R/'EVAL.tsv').write_text('id\tx\ty\tz\texpected\tactual\n'+''.join('\t'.join(map(str,r))+'\n' for r in rows))
    print('MEMORY',len(base),len(raw),'growth',len(raw)-len(base),'SHA256',hashlib.sha256(raw).hexdigest(),flush=True)
    print(subprocess.check_output([sys.executable,__file__,'--reload'],text=True).strip());print('TOTAL',round(time.perf_counter()-start,3))
if __name__=='__main__':reload() if '--reload' in sys.argv else main()
