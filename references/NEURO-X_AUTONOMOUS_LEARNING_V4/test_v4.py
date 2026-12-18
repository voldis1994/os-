from pathlib import Path
from collections import Counter
from time import perf_counter
import random, sys, subprocess, hashlib
from nx_logic import Logic
from nx_autonomy import FactServer, Explorer
R=Path(__file__).resolve().parent
BASE=R/'NX_MEMORY_V3.nxm'; FINAL=R/'NX_MEMORY_V4.nxm'

def real_rows():return [tuple(l.split('\t')) for l in (R/'WEB_FACTS.tsv').read_text().splitlines() if l]

def main():
    start=perf_counter();raw=BASE.read_bytes();logic=Logic.load(raw);old_words=tuple(logic.brain.words);old_edges=sum(map(len,logic.brain.edges));old_direct={k:frozenset(v) for k,v in logic.direct.items()}
    real=[('Marss piemīt masa','SUPPORTED'),('Venera ir debess ķermenis','SUPPORTED'),('Jupiters piemīt masa','SUPPORTED'),('Saturns piemīt masa','SUPPORTED'),('Neptūns ir debess ķermenis','SUPPORTED'),('Delfīns ir zīdītājs','SUPPORTED'),('Valis ir zīdītājs','SUPPORTED'),('Tuple ir secība','SUPPORTED'),('Python saraksts ir secība','SUPPORTED'),('Iztvaikošana ir process','SUPPORTED'),('Kondensācija ir process','SUPPORTED'),('Delfīns ir planēta','UNKNOWN')]
    rows=real_rows();cases=[];rng=random.Random(842614)
    # Randomly named, disjoint tasks. Reference answer comes from the generator's
    # scenario, not the agent. Every goal initially absent from V3 memory.
    for i in range(100):
        a,b,c,d=['nx'+str(rng.getrandbits(64)) for _ in range(4)]
        kind=i%5; src=f'lab-{i}'; g=src
        def add(t,s=src,group=g):rows.append((s,group,t))
        add(f'{a} ir {b}.');add(f'{b} ir {c}.')
        if kind==0: add(f'{c} ir {d}.');goal=f'{a} ir {d}';expected='SUPPORTED'
        elif kind==1: add(f'Katram {c} piemīt {d}.');goal=f'{a} piemīt {d}';expected='SUPPORTED'
        elif kind==2: goal=f'{a} piemīt {d}';expected='UNKNOWN'
        elif kind==3: add(f'{a} nav {b}.',src+'-other',g+'-other');goal=f'{a} ir {b}';expected='CONFLICT'
        else: add(f'{a} nav {b}.',src+'-other',g+'-other');add(f'{c} ir {d}.');goal=f'{a} ir {d}';expected='UNKNOWN'
        cases.append((goal,expected))
    # Separate negative evidence cases with no positive evidence.
    for i in range(20):
        a,b=['nx'+str(rng.getrandbits(64)) for _ in range(2)];rows.append((f'negative-{i}',f'negative-{i}',f'{a} nav {b}.'));cases.append((f'{a} ir {b}','REFUTED'))
    rng.shuffle(rows);rng.shuffle(cases)
    (R/'TEST_CORPUS.tsv').write_text(''.join('\t'.join(row)+'\n' for row in rows))
    (R/'TASKS.tsv').write_text(''.join(f'{q}\t{s}\n' for q,s in real+cases))
    assert all(logic.query(q)[0]=='UNKNOWN' for q,_ in real+cases)
    print('BASE',len(raw),len(old_words),old_edges,'BASELINE_UNKNOWN',len(real+cases),flush=True)
    counts=Counter();requests=0;learned=0;records=[];t=perf_counter()
    with FactServer(rows) as server:
        agent=Explorer(logic,server.url)
        for i,(goal,expected) in enumerate(real+cases):
            status,trace=agent.solve(goal);requests+=len(trace);learned+=sum(x[2] for x in trace);counts[('real' if i<len(real) else 'synthetic',status)]+=1
            assert status==expected,(goal,expected,status,trace)
            records.append((goal,status,repr(trace),repr(logic.query(goal)[1:3])))
            if i<len(real):print('WEB_REPLAY',goal,status,'SEARCHES',len(trace),flush=True)
    elapsed=perf_counter()-t
    assert tuple(logic.brain.words[:len(old_words)])==old_words and sum(map(len,logic.brain.edges))==old_edges
    assert all(frozenset(logic.direct[k])>=v for k,v in old_direct.items())
    logic.save(FINAL);new=FINAL.read_bytes();digest=hashlib.sha256(new).hexdigest()
    (R/'TRACE.tsv').write_text(''.join('\t'.join(row)+'\n' for row in records))
    # Fresh OS process with no server running, using only the native snapshot.
    out=subprocess.check_output([sys.executable,__file__,'--offline'],text=True).strip();print(out,flush=True)
    assert out.startswith(f'OFFLINE_PASS {len(real+cases)} ')
    print('COUNTS',sorted(counts.items()));print('HTTP_REQUESTS',requests,'NEW_SOURCE_FACT_LINKS',learned,'SECONDS',round(elapsed,4));print('FINAL_BYTES',len(new),'GROWTH_BYTES',len(new)-len(raw),'NEURONS',len(logic.brain.words),'DIRECT_FACTS',len(logic.direct),'SHA256',digest);print('ORIGINAL_NEURONS_AND_EDGES_PRESERVED',len(old_words),old_edges,'TOTAL_SECONDS',round(perf_counter()-start,4))

def offline():
    logic=Logic.load(FINAL.read_bytes());tasks=[l.split('\t') for l in (R/'TASKS.tsv').read_text().splitlines()];n=0
    for q,s in tasks:
        assert logic.query(q)[0]==s
        wave,pixels,pulses=logic.signal(q);assert tuple(x//255 for x in pixels)==pulses
        assert pulses=={'SUPPORTED':(1,0),'REFUTED':(0,1),'CONFLICT':(1,1),'UNKNOWN':(0,0)}[s];n+=1
    print('OFFLINE_PASS',n,'WAVE_PASS',n)
if __name__=='__main__':offline() if '--offline' in sys.argv else main()
