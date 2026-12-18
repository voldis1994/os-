from nx_curiosity import *
from nx_rules import predict
from collections import Counter
import random,time,sys,subprocess,resource
R=Path(__file__).resolve().parent
SEED=20261217

def premises(rule,a,b,c):
    if rule.kind==0:return {(a,rule.p,b,1)}
    if rule.kind==1:return {(b,rule.p,a,1)}
    if rule.kind==2:return {(a,rule.p,b,1),(a,rule.q,b,1)}
    return {(a,rule.p,c,1),(c,rule.q,b,1)}
def label(rule,e):return 'SUPPORTED' if rule.sign^e else 'REFUTED'
def verify_v5(mem):
    facts=[tuple(map(int,x.split('\t'))) for x in (R/'TEST_FACTS.tsv').read_text().splitlines()];out=predict(facts,mem.rules);ok=0
    for line in (R/'TEST_QUERIES.tsv').read_text().splitlines():
        a,r,b,w,c=line.split('\t');assert status(out,int(a),int(r),int(b))==w;ok+=1
    return ok

def evaluate(rule,model,oracle,world,queries,rows=None):
    result=Counter();a0=10_000_000+world*10_000
    for i,x in enumerate(queries):
        a,b,c=a0+3*i,a0+3*i+1,a0+3*i+2
        fs=premises(rule,a,b,c);want=label(rule,oracle(x));got=model.decide(rule,fs,a,b,x)
        result['total']+=1;result['correct']+=got==want;result['unknown']+=got=='UNKNOWN';result['wrong']+=got not in (want,'UNKNOWN');result['baseline_v5']+=label(rule,0)==want
        if rows is not None:rows.append((world,x,want,got))
    return result

def main():
    start=time.perf_counter();base=(R/'NX_MEMORY_V5.nxm').read_bytes();mem=Memory.load(base);assert len(mem.rules)==6
    print('V5_BASE_BYTES',len(base),'V5_SHA256',hashlib.sha256(base).hexdigest(),'V5_REGRESSION',verify_v5(mem))
    print('INITIAL_HYPOTHESES',len(INITIAL),'EXPANDED_HYPOTHESES',len(CANDIDATES),'FEATURES',FEATURES,'QUERY_BUDGET',BUDGET)
    rng=random.Random(SEED);models={};ac=Counter();rc=Counter();uc=Counter();traces=[];rows=[];controls=Counter();bytype={k:Counter() for k in ('none','single','pair','signed_pair')};timings=[];exact=Counter();first=[];unseen=Counter()
    for world in range(144):
        ri=world%6;rule=mem.rules[ri][0];kind=('none','single','pair','signed_pair')[(world//6)%4]
        options=[h for h in INITIAL if ('none' if not h[0] else 'single' if (h[1]|h[2]).bit_count()==1 else 'signed_pair' if h[2] else 'pair')==kind]
        hidden=rng.choice(options);oracle=lambda x:exception(hidden,x)
        act=Learner(ri);rnd=Learner(ri);ra=random.Random(SEED+world*2);rr=random.Random(SEED+world*2+1)
        for model in (act,rnd):model.observe(0,oracle(0))
        t=time.perf_counter()
        for step in range(1,BUDGET):
            for name,m,rg in [('active',act,ra),('random',rnd,rr)]:
                x=m.choose(rg,name=='active');y=oracle(x);before=m.possible.bit_count();m.observe(x,y)
                traces.append((world,name,step,x,y,before,m.possible.bit_count()))
                if name=='active' and m.possible.bit_count()==1 and before!=1:first.append(step+1)
        timings.append(time.perf_counter()-t)
        models[world]=act
        # Same complete context grid for both methods; new entity IDs, no test labels sent to learners.
        # Common unseen subset excludes any queried masks from either learner.
        queries=DOMAIN;common=[x for x in queries if x not in act.evidence and x not in rnd.evidence]
        a=evaluate(rule,act,oracle,world,queries,rows);r=evaluate(rule,rnd,oracle,world,queries)
        ac.update(a);rc.update(r);bytype[kind].update(a)
        for prefix,m in [('active',act),('random',rnd)]:
            u=evaluate(rule,m,oracle,world,common)
            for k,v in u.items():unseen[prefix+'_'+k]+=v
            exact[prefix]+=m.possible==1<<CANDIDATES.index(hidden)
        # Missing/disputed premises and opposing direct evidence for a known context.
        a0,b,c=20_000_000+world*3,20_000_001+world*3,20_000_002+world*3;fs=premises(rule,a0,b,c);f=sorted(fs)[0];x=0
        for tag,g,w in [('missing',fs-{f},'UNKNOWN'),('disputed',fs|{(*f[:3],0)},'UNKNOWN'),('conflict',fs|{(a0,rule.head,b,1-rule.sign)},'CONFLICT')]:
            controls[tag+'_total']+=1;controls[tag+'_correct']+=act.decide(rule,g,a0,b,x)==w
    print('ACTIVE',dict(ac));print('RANDOM',dict(rc));print('EXACT_MODELS',dict(exact));print('COMMON_UNSEEN',dict(unseen));print('BY_TYPE',{k:dict(v) for k,v in bytype.items()});print('CONTROL',dict(controls));print('ACTIVE_UNIQUE_QUERY_MEDIAN',sorted(first)[len(first)//2] if first else None,'UNIQUE_COUNT',len(first));print('ACTIVE_AND_RANDOM_LEARNING_SECONDS',round(sum(timings),4))
    # New classes: trigger automatic expansion only on contradictory observations.
    for mode,worlds in [('XOR',range(144,168)),('OR',range(168,192)),('PARITY3',range(192,216))]:
        before=Counter();after=Counter()
        for world in worlds:
            ri=world%6;rule=mem.rules[ri][0];bits=rng.sample(range(FEATURES),3 if mode=='PARITY3' else 2);mask=sum(1<<i for i in bits)
            oracle=lambda x: int(bool(x&mask)) if mode=='OR' else (x&mask).bit_count()%2
            for m,agg,policy in [(Learner(ri,allow_expand=False),before,'fixed'),(Learner(ri),after,'expanded')]:
                rg=random.Random(SEED+world*2);m.observe(0,oracle(0))
                for step in range(1,BUDGET):
                    x=m.choose(rg);y=oracle(x);n=m.possible.bit_count();m.observe(x,y);traces.append((world,policy,step,x,y,n,m.possible.bit_count()))
                agg['empty_models']+=not m.possible;agg['expanded_models']+=m.expanded;agg.update(evaluate(rule,m,oracle,world,DOMAIN))
                if policy=='expanded':
                    models[world]=m
                    evaluate(rule,m,oracle,world,DOMAIN,rows)
                    u=evaluate(rule,m,oracle,world,[x for x in DOMAIN if x not in m.evidence])
                    for k,v in u.items():after['unseen_'+k]+=v
        print(mode+'_FIXED',dict(before));print(mode+'_ADAPTIVE',dict(after))
    raw=pack(base,models);save(R/'NX_MEMORY_V6.nxm',raw);loaded_base,lmem,lmodels=load(raw);assert loaded_base==base;assert pack(loaded_base,lmodels)==raw;assert all(lmodels[w].possible==m.possible and lmodels[w].expanded==m.expanded for w,m in models.items())
    corrupt=bytearray(raw);corrupt[-1]^=1
    try:load(corrupt);raise AssertionError('bad checksum accepted')
    except ValueError:pass
    def write_tsv(name,header,records):
        (R/name).write_text('\t'.join(header)+'\n'+''.join('\t'.join(map(str,row))+'\n' for row in records),encoding='utf8')
    write_tsv('EXPERIMENTS.tsv',['world','policy','step','mask','oracle_exception','hypotheses_before','hypotheses_after'],traces)
    write_tsv('EVAL_GRID.tsv',['world','mask','expected','actual'],rows)
    child=subprocess.check_output([sys.executable,__file__,'--reload'],text=True).strip();print(child)
    print('V6_BYTES',len(raw),'GROWTH_BYTES',len(raw)-len(base),'PRESERVED_V5_BYTES',len(base),'MODELS',len(models),'SHA256',hashlib.sha256(raw).hexdigest())
    print('TOTAL_SECONDS',round(time.perf_counter()-start,3),'PEAK_RSS_KIB',resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)

def reload():
    base,mem,models=load((R/'NX_MEMORY_V6.nxm').read_bytes());n=0
    for line in (R/'EVAL_GRID.tsv').read_text().splitlines()[1:]:
        world,x,w,old=line.split('\t');world=int(world);x=int(x);m=models[world];rule=mem.rules[m.rule_index][0];a,b,c=100,101,102
        got=m.decide(rule,premises(rule,a,b,c),a,b,x);assert got==old;signal(got);n+=1
    print('FRESH_PROCESS',n,'IDENTICAL','SIGNAL_ROUNDTRIP',n,'ALL_MODELS',len(models),'V5_REGRESSION',verify_v5(mem))
if __name__=='__main__':reload() if '--reload' in sys.argv else main()
