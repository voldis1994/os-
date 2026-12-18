from nx_rules import *
import random,time,sys,subprocess,resource
from collections import Counter
R=Path(__file__).resolve().parent
SEED=20261217

def main():
    t=time.perf_counter();base=(R/'NX_MEMORY_V4.nxm').read_bytes();logic=Logic.load(base);brain=logic.brain
    n0=len(brain.words);e0=sum(map(len,brain.edges));f0=len(logic.direct);w0=tuple(brain.words);direct0={k:set(v) for k,v in logic.direct.items()};edge0=[e.copy() for e in brain.edges]
    rng=random.Random(SEED);names=[f'nxv5_relation_{i:02d}' for i in range(40)];rng.shuffle(names)
    rel=[brain.word(n) for n in names];train=set();labels=set();valid=set();vl=set();test=set();queries=[];shift=set();sq=[];expected=[]
    # Generator is the teacher / benchmark oracle, never called by discover.
    # Predicate names and entity names convey no rule semantics.
    modes=[0,1,2,3,1,0]
    for m,k in enumerate(modes):
        p,q,h,d=rel[4*m:4*m+4];s=int(m!=5)
        if m==4:h=p # symmetry
        expected.append(Rule(k,p,q,h,s) if k==3 else Rule(k,min(p,q),max(p,q),h,s) if k==2 else Rule(k,p,p,h,s))
        def make(split,i,case,fs):
            a,b,c=[brain.word(f'nxv5_{m}_{split}_{i}_{case}_{j}') for j in range(3)]
            if k==0: prem=[(a,p,b,1)];target=(a,h,b)
            elif k==1: prem=[(b,p,a,1)];target=(a,h,b)
            elif k==2: prem=[(a,p,b,1),(a,q,b,1)];target=(a,h,b)
            else: prem=[(a,p,c,1),(c,q,b,1)];target=(a,h,b)
            if case=='missing':fs.update(prem[:-1])
            elif case=='missing_first':fs.update(prem[1:])
            elif case=='disputed':
                fs.update(prem);x,r,y,_=prem[-1];fs.add((x,r,y,0))
            else:fs.update(prem)
            # Perfectly predictive decoy in training, broken in validation.
            if split=='train' and case=='yes' or split=='valid':fs.add((a,d,b,1))
            if case=='targetconflict':fs.add((*target,1-s))
            return target
        for split,count,fs,ls in [('train',20,train,labels),('valid',12,valid,vl)]:
            for i in range(count):
                for case in (('yes','missing','missing_first') if k in (2,3) else ('yes','missing')):
                    a,r,b=make(split,i,case,fs);ls.add((a,r,b,s if case=='yes' else 1-s))
        for i in range(100):
            for case in (('yes','missing','missing_first','disputed') if k in (2,3) else ('yes','missing','disputed')):
                a,r,b=make('test',i,case,test);queries.append((a,r,b,('SUPPORTED' if s else 'REFUTED') if case=='yes' else 'UNKNOWN',case))
        a,r,b=make('test',100,'targetconflict',test);queries.append((a,r,b,'CONFLICT','targetconflict'))
        for i in range(10):
            a,r,b=make('shift',i,'yes',shift);sq.append((a,r,b,'REFUTED' if s else 'SUPPORTED','exception'))
    # Unlearnable control: 3-hop rule without any labels/examples for the target.
    for i in range(40):
        a,b,c,d=[brain.word(f'nxv5_oos_{i}_{j}') for j in range(4)];p,q,r,h=rel[24:28]
        test.update([(a,p,b,1),(b,q,c,1),(c,r,d,1)]);queries.append((a,h,d,'UNKNOWN','unlearned'))
    t1=time.perf_counter();rules,examined,pre,validated=discover(train,labels,valid,vl);learn_ms=(time.perf_counter()-t1)*1000
    print('RULES',len(rules),'CANDIDATES',examined,'TRAIN_PASS',pre,'VALID_REJECT',pre-validated,'REDUNDANT_REMOVED',validated-len(rules),'LEARN_MS',round(learn_ms,3))
    kinds=['implies','reverse','and','chain'];
    for r,nt,nv in rules:print('RULE',kinds[r.kind],brain.words[r.p],brain.words[r.q],'=>',brain.words[r.head],r.sign,'TRAIN',nt,'VALID',nv)
    print('EXPECTED_RULES_FOUND',len(set(expected)&{r for r,_,_ in rules}),'OF',len(expected))
    assert set(expected)=={r for r,_,_ in rules}, (expected,rules)
    t2=time.perf_counter();out=predict(test,rules);infer_ms=(time.perf_counter()-t2)*1000
    counts=Counter();baseline=Counter();sig=[]
    for a,r,b,w,c in queries:
        got=status(out,a,r,b);counts[c,got==w]+=1;baseline[c,status(test,a,r,b)==w]+=1;sig.append((got,signal(got)))
    print('TEST',len(queries),'CORRECT',sum(v for (c,ok),v in counts.items() if ok),'DETAIL',sorted(counts.items()),'INFER_MS',round(infer_ms,3))
    print('NO_LEARNED_RULES',sum(v for (c,ok),v in baseline.items() if ok),'DETAIL',sorted(baseline.items()))
    o=predict(shift,rules);print('DISTRIBUTION_SHIFT',len(sq),'CORRECT',sum(status(o,a,r,b)==w for a,r,b,w,c in sq),'NOTE hidden exceptions not supplied as evidence')
    assert all(status(out,a,r,b)==w for a,r,b,w,c in queries)
    mem=Memory(logic,rules,train|labels|valid|vl);mem.save(R/'NX_MEMORY_V5.nxm');raw=(R/'NX_MEMORY_V5.nxm').read_bytes()
    def save_rows(name,rows):
        (R/name).write_text(''.join('\t'.join(map(str,row))+'\n' for row in sorted(rows)),encoding='utf8')
    save_rows('TRAIN_FACTS.tsv',train);save_rows('TRAIN_LABELS.tsv',labels);save_rows('VALID_FACTS.tsv',valid);save_rows('VALID_LABELS.tsv',vl);save_rows('TEST_FACTS.tsv',test);save_rows('TEST_QUERIES.tsv',queries);save_rows('SHIFT_FACTS.tsv',shift);save_rows('SHIFT_QUERIES.tsv',sq)
    save_rows('SYMBOLS.tsv',[(i,n) for i,n in enumerate(brain.words) if i>=n0]);save_rows('LEARNED_RULES.tsv',[(r.kind,r.p,r.q,r.head,r.sign,nt,nv) for r,nt,nv in rules])
    loaded=Memory.load(raw);assert loaded.pack()==raw;assert tuple(loaded.logic.brain.words[:n0])==w0 and loaded.logic.brain.edges[:n0]==edge0 and loaded.logic.direct==direct0
    assert loaded.logic.brain.docs==logic.brain.docs
    corrupt=bytearray(raw);corrupt[-1]^=1
    try:Memory.load(corrupt);raise AssertionError('corruption not detected')
    except ValueError:pass
    child=subprocess.check_output([sys.executable,__file__,'--reload'],text=True).strip();print(child)
    print('PRESERVED_V4',n0,e0,f0,'FINAL_NODES',len(brain.words),'NEW_FACTS',len(mem.facts),'V4_BYTES',len(base),'V5_BYTES',len(raw),'GROWTH',len(raw)-len(base),'SHA256',hashlib.sha256(raw).hexdigest())
    print('TOTAL_SECONDS',round(time.perf_counter()-t,3),'PEAK_RSS_KIB',resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)

def reload():
    mem=Memory.load((R/'NX_MEMORY_V5.nxm').read_bytes());facts=[tuple(map(int,x.split('\t'))) for x in (R/'TEST_FACTS.tsv').read_text().splitlines()];out=predict(facts,mem.rules);n=0
    for line in (R/'TEST_QUERIES.tsv').read_text().splitlines():
        a,r,b,w,c=line.split('\t');got=status(out,int(a),int(r),int(b));assert got==w;signal(got);n+=1
    print('FRESH_PROCESS',n,'PASS', 'SIGNAL_PASS',n)
if __name__=='__main__':reload() if '--reload' in sys.argv else main()
