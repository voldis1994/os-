from pathlib import Path
from collections import Counter
import random,time,sys,subprocess,hashlib,resource
import nx_curiosity as v6
from nx_evolution import *
import test_v6
R=Path(__file__).resolve().parent;SEED=20261217

def bits(x):return tuple((x>>i)&1 for i in range(8))
def grid():
    data={}
    for line in (R/'EVAL_GRID.tsv').read_text().splitlines()[1:]:
        w,x,expected,actual=line.split('\t');data.setdefault(int(w),{})[int(x)]=(expected,actual)
    return data

def bool_pool():
    full=(1<<256)-1
    return synthesize([(i,sum(1<<x for x in range(256) if x>>i&1)) for i in range(8)]+[(9,0),(10,full)],(17,18,19),5,lambda v:full^v)

def matches(c,e):return all((c.value>>x)&1==y for x,y in e.items())
def choose_min(pool,e):
    found=[];cost=None
    for c in pool:
        if cost is not None and len(c.code)>cost:break
        if matches(c,e):found.append(c);cost=len(c.code)
    return found

def active_query(cands,available):
    n=len(cands)
    def score(x):
        yes=sum((c.value>>x)&1 for c in cands);return min(yes,n-yes)
    return max(available,key=score)

def arithmetic_pool(points):
    term=[(i,tuple(x[i] for x in points)) for i in range(3)]+[(i+8,(c,)*len(points)) for i,c in enumerate(CONST)]
    return synthesize(term,(20,21,22),5,binary=lambda op,a,b:tuple(apply(op,x,y) for x,y in zip(a,b)))

def points(rng,n,lo,hi,exclude=()):
    out=[];seen=set(exclude)
    while len(out)<n:
        p=tuple(rng.randint(lo,hi) for _ in range(3))
        if p not in seen:out.append(p);seen.add(p)
    return out

def main():
    t=time.perf_counter();base=(R/'NX_MEMORY_V6.nxm').read_bytes();_,mem,models=v6.load(base);g=grid();programs={};traces=[];evalrows=[];formula_rows=[];rng=random.Random(SEED)
    print('V6_BASE',len(base),hashlib.sha256(base).hexdigest(),'MODELS',len(models),flush=True)
    pool,counts=bool_pool();print('BOOLEAN_GENERATED_BY_COST',counts,'TOTAL',len(pool),flush=True)
    stats=Counter();initial=Counter();extra=[];controls=Counter()
    for world in range(192,216):
        model=models[world];rule=mem.rules[model.rule_index][0];oracle=lambda x:int(g[world][x][0]=='SUPPORTED')^rule.sign
        ev=dict(model.evidence);assert all(oracle(x)==y for x,y in ev.items());first=choose_min(pool,ev)
        initial['unique']+=len(first)==1;initial['no_match']+=not first
        # Validation masks are reserved before active queries and never used to fit candidates.
        avail=[x for x in range(256) if x not in ev];valid=set(rng.sample(avail,8));available=set(avail)-valid
        n=0
        while n<8:
            cand=choose_min(pool,ev)
            if len(cand)<=1:break
            x=active_query(cand,sorted(available));available.remove(x);y=oracle(x);ev[x]=y;n+=1;traces.append((world,x,y,len(cand)))
        cand=choose_min(pool,ev);extra.append(n);code=None
        if len(cand)==1 and all((cand[0].value>>x)&1==oracle(x) for x in valid):
            code=cand[0].code;programs[world]=(0,code);stats['promoted']+=1;formula_rows.append((world,'boolean',describe(code),len(code),len(ev),len(valid)))
        # Fair V6 comparison with exact same extra observations, if any.
        b=v6.Learner(model.rule_index,sorted(ev.items()))
        for x in sorted(available):
            want=oracle(x);old=b.predict_exception(x);new=execute(code,bits(x)) if code else None
            for name,got in [('v6',old),('v7',new)]:
                stats[name+'_total']+=1;stats[name+'_correct']+=got==want;stats[name+'_unknown']+=got is None;stats[name+'_wrong']+=got is not None and got!=want
            evalrows.append((world,'boolean',x,0,0,want,new if new is not None else 'UNKNOWN'))
        # Inference still refuses missing/disputed rule premises and flags conflicting direct fact.
        if code:
            a,bid,c=900,901,902;fs=test_v6.premises(rule,a,bid,c);x=min(available);e=execute(code,bits(x));f=sorted(fs)[0]
            def decide(facts):
                direct=set(facts)
                if (a,bid) in rule.body(v6.graph(direct)):direct.add((a,rule.head,bid,rule.sign^e))
                return v6.status(direct,a,rule.head,bid)
            for facts,want in [(fs-{f},'UNKNOWN'),(fs|{(*f[:3],0)},'UNKNOWN'),(fs|{(a,rule.head,bid,1^(rule.sign^e))},'CONFLICT')]:
                controls['total']+=1;controls['correct']+=decide(facts)==want
    print('BOOLEAN_INITIAL',dict(initial),'EXTRA_QUERIES',sum(extra),'MAX',max(extra),'HELDOUT',dict(stats),'CONTROLS',dict(controls),flush=True)
    # Independent arithmetic examples. Target formulas live only in the test harness.
    train=points(rng,32,-4,4);valid=points(rng,24,-7,7,train);test=points(rng,256,-30,30,train+valid)
    ap,ac=arithmetic_pool(train+valid);print('ARITHMETIC_GENERATED_BY_COST',ac,'TOTAL',len(ap),flush=True)
    astats=Counter();modes=['sum_product','product_sum','difference_product','square_plus','two_minus_product','double_sum','unsupported_mod','unsupported_abs']
    for i in range(32):
        mode=modes[i%len(modes)];a,b,c=rng.sample(range(3),3)
        def oracle(p):
            x,y,z=p[a],p[b],p[c]
            if mode=='sum_product':return (x+y)*z
            if mode=='product_sum':return x*y+z
            if mode=='difference_product':return (x-y)*z
            if mode=='square_plus':return x*x+y
            if mode=='two_minus_product':return 2-x*y
            if mode=='double_sum':return (x+y)*2
            if mode=='unsupported_mod':return (x+y)%7
            return abs(x-y)
        tr=tuple(map(oracle,train));va=tuple(map(oracle,valid));ntr=len(train);candidates=[p for p in ap if p.value[:ntr]==tr];accepted=[p for p in candidates if p.value[ntr:]==va];code=accepted[0].code if accepted else None;ident=1000+i;tag='supported' if not mode.startswith('unsupported') else 'unsupported'
        astats[tag+'_tasks']+=1;astats[tag+'_promoted']+=code is not None
        if code:programs[ident]=(1,code);formula_rows.append((ident,mode,describe(code),len(code),len(train),len(valid)))
        for p in test:
            want=oracle(p);got=execute(code,p) if code else None
            astats[tag+'_total']+=1;astats[tag+'_correct']+=got==want;astats[tag+'_unknown']+=got is None;astats[tag+'_wrong']+=got is not None and got!=want
            evalrows.append((ident,'arithmetic',*p,want,got if got is not None else 'UNKNOWN'))
    print('ARITHMETIC_HELDOUT',dict(astats),flush=True)
    def tsv(name,header,rows): (R/name).write_text('\t'.join(header)+'\n'+''.join('\t'.join(map(str,r))+'\n' for r in rows),encoding='utf8')
    tsv('V7_FORMULAS.tsv',['id','type','formula','bytecode_bytes','training_examples','validation_examples'],formula_rows)
    tsv('V7_QUERIES.tsv',['world','mask','answer','candidate_count_before'],traces)
    tsv('V7_EVAL.tsv',['id','kind','x','y','z','expected','actual'],evalrows)
    raw=pack(base,programs);save(R/'NX_MEMORY_V7.nxm',raw);b,p=load(raw);assert b==base and p==programs
    corrupt=bytearray(raw);corrupt[-1]^=1
    try:load(corrupt);raise AssertionError('checksum accepted')
    except ValueError:pass
    print('V7_BYTES',len(raw),'GROWTH',len(raw)-len(base),'PROGRAMS',len(programs),'BYTECODE_BYTES',sum(len(c) for _,c in programs.values()),'SHA256',hashlib.sha256(raw).hexdigest(),flush=True)
    print('TRAIN_AND_EVAL_SECONDS',round(time.perf_counter()-t,3),flush=True)
    print(subprocess.check_output([sys.executable,__file__,'--reload'],text=True).strip(),flush=True)
    print('TOTAL_SECONDS',round(time.perf_counter()-t,3),'PEAK_RSS_KIB',resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)

def reload():
    core=Core((R/'NX_MEMORY_V7.nxm').read_bytes());assert core.base==(R/'NX_MEMORY_V6.nxm').read_bytes();n=0;signals=0;reg=0
    for line in (R/'V7_EVAL.tsv').read_text().splitlines()[1:]:
        ident,k,x,y,z,w,old=line.split('\t');ident=int(ident);got=core.exception(ident,int(x)) if k=='boolean' else core.arithmetic(ident,(int(x),int(y),int(z)));got='UNKNOWN' if got is None else got;assert str(got)==old;n+=1
        if k=='boolean':v6.signal('UNKNOWN' if got=='UNKNOWN' else 'SUPPORTED' if got else 'REFUTED');signals+=1
    print('V7_FRESH_PROCESS',n,'IDENTICAL','BOOLEAN_SIGNAL_CHECKS',signals)
    for world,rows in grid().items():
        if world>=192:continue
        rule=core.memory.rules[core.models[world].rule_index][0];a,b,c=100,101,102;fs=test_v6.premises(rule,a,b,c)
        for x,(want,old) in rows.items():assert core.decide(world,fs,a,b,x)==old;reg+=1
    print('V7_RUNTIME_UNCHANGED_V6_CASES',reg)
    test_v6.reload()
if __name__=='__main__':reload() if '--reload' in sys.argv else main()
