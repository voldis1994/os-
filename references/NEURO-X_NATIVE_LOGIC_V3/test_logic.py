from nx_logic import *
import time, subprocess, random, resource

CASES=[('Zeme ir planēta','SUPPORTED'),('Zeme nav planēta','REFUTED'),('Zeme ir debess ķermenis','SUPPORTED'),('Zeme piemīt masa','SUPPORTED'),('Zeme riņķo ap Sauli','CONFLICT'),('Zeme neriņķo ap Sauli','CONFLICT'),('Ledus ir viela','SUPPORTED'),('Ledus piemīt masa','SUPPORTED'),('Kaķis ir organisms','SUPPORTED'),('Kaķis ir planēta','REFUTED'),('Suns piemīt aste','UNKNOWN'),('Suns ir kaķis','REFUTED'),('Karsts ir auksts','REFUTED'),('Auksts ir karsts','REFUTED'),('Zeme ir zvaigzne','REFUTED'),('Zeme piemīt ūdens','CONFLICT'),('Zeme piemīt zelts','UNKNOWN'),('Marss ir planēta','UNKNOWN'),('Kaķis riņķo ap Sauli','UNKNOWN'),('Ledus nav viela','REFUTED')]

def measure(fn):
    t=time.perf_counter();v=fn();return v,1000*(time.perf_counter()-t)

def main():
    log=[]
    def out(*x):
        s='\t'.join(map(str,x));print(s);log.append(s)
    base=Brain.load((ROOT/'BASE_V2.nxm').read_bytes());orig_words=tuple(base.words);orig_edges=[e.copy() for e in base.edges];orig_docs=base.docs.copy();orig_tokens=base.tokens
    logic=Logic(base);rows=[line.split('\t') for line in (ROOT/'INPUT.tsv').read_text().splitlines() if line and not line.startswith('#')]
    def ingest():
        for s,g,t in rows:logic.learn(t,s,g)
        logic.infer()
    _,ms=measure(ingest)
    out('BASE_BYTES', (ROOT/'BASE_V2.nxm').stat().st_size,'BASE_NEURONS',len(orig_words),'BASE_EDGES',sum(map(len,orig_edges)))
    out('SMALL_LEARN_INFER_MS',round(ms,3),'DIRECT_CLAIMS',len(logic.direct),'TOTAL_CLAIMS',len(logic.proofs),'SOURCES',len(logic.sources))
    for q,expected in CASES:
        got=logic.query(q);assert got[0]==expected,(q,got,expected);logic.signal(q);out('CASE',q,got[0],repr(got[1]),repr(got[2]))
    assert logic.query('Zeme ir planēta')[3]==['g1','g2'];out('INDEPENDENT_GROUPS',2,'SOURCE_DOCUMENTS',3)
    assert logic.query('Zeme piemīt masa')[1]==[['g1','g2']]
    out('SMALL_CASES_PASS',len(CASES))
    # Repeated documents are not new evidence. Duplicate input does not grow snapshot.
    p=logic.pack();dup=0
    for _ in range(100):
        for s,g,t in rows:dup+=not logic.learn(t,s,g)
    assert logic.pack()==p;out('DUPLICATE_CLAIMS',dup,'GROWTH_BYTES',0)
    bad=['Zeme ir planēta un riņķo ap Sauli.','Vai Zeme ir planēta?','Zeme iespējams ir planēta,','nezināms teksts','Zeme ir planēta bet nav zvaigzne.'];rejected=0
    for t in bad:
        try:logic.learn(t,'bad','bad')
        except ValueError:rejected+=1
    assert rejected==len(bad) and logic.pack()==p;out('UNSUPPORTED_REJECTED',rejected)
    logic.save(ROOT/'NX_SMALL.nxm');out('SMALL_SNAPSHOT_BYTES',len(p),'OVERHEAD_BYTES',len(p)-(ROOT/'BASE_V2.nxm').stat().st_size)
    # Contradiction isolation: each artificial chain uses distinct subject/object names.
    N=1000;stress=[];checks=[]
    for i in range(N):
        a,b,c,d,z=[f'{x}{i}' for x in ['obj','class','super','prop','other']]
        stress.extend([('s1','test1',f'{a} ir {b}'),('s1','test1',f'{b} ir {c}'),('s2','test2',f'katram {c} piemīt {d}'),('s3','test3',f'{a} nav {b}'),('s1','test1',f'{a} piemīt {z}')])
        checks.extend([(f'{a} ir {b}','CONFLICT'),(f'{a} ir {c}','UNKNOWN'),(f'{a} piemīt {d}','UNKNOWN'),(f'{b} piemīt {d}','SUPPORTED'),(f'{a} piemīt {z}','SUPPORTED'),(f'{a} ir {z}','UNKNOWN'),(f'{b} piemīt {z}','UNKNOWN'),(f'{a} ir class{(i+1)%N}','UNKNOWN')])
    def learn_stress():
        for s,g,t in stress:logic.learn(t,s,g)
        logic.infer()
    _,ms=measure(learn_stress);out('STRESS_INPUT',len(stress),'STRESS_LEARN_AND_INFER_MS',round(ms,3),'DIRECT',len(logic.direct),'TOTAL_CLAIMS',len(logic.proofs))
    rng=random.Random(20261217);rng.shuffle(checks);t=time.perf_counter();count=0;waves=0
    for q,expected in checks:
        r=logic.query(q);assert r[0]==expected,(q,r,expected);count+=1
        signal=logic.signal(q);assert signal[2]==(int(bool(r[1])),int(bool(r[2])));waves+=1
    out('STRESS_QUERIES_PASS',count,'DISPUTED_CHAIN_CONCLUSIONS_BLOCKED',2*N,'WAVE_ROUNDTRIPS',waves,'QUERY_SIGNAL_MS',round((time.perf_counter()-t)*1000,3))
    # Existing knowledge and all pre-existing V2 edges unchanged.
    assert tuple(base.words[:len(orig_words)])==orig_words and base.edges[:len(orig_edges)]==orig_edges and base.docs==orig_docs and base.tokens==orig_tokens
    for q,e in CASES:assert logic.query(q)[0]==e
    out('ORIGINAL_NEURONS_UNCHANGED',len(orig_words),'ORIGINAL_EDGES_UNCHANGED',sum(map(len,orig_edges)),'SMALL_CASES_RECHECKED',len(CASES))
    logic.save(ROOT/'NX_MEMORY_V3.nxm');p=logic.pack();out('FINAL_SNAPSHOT_BYTES',len(p),'NEURONS',len(base.words),'NEW_NEURONS',len(base.words)-len(orig_words),'OVERHEAD_BYTES',len(p)-(ROOT/'BASE_V2.nxm').stat().st_size)
    b,ms=measure(lambda:Logic.load(p));assert b.pack()==p;out('RELOAD_MS',round(ms,3))
    for q,e in checks+CASES:assert b.query(q)[0]==e
    out('RELOAD_QUERIES_PASS',len(checks)+len(CASES))
    q=CASES[4][0];child=subprocess.check_output([sys.executable,str(ROOT/'nx_logic.py'),str(ROOT/'NX_MEMORY_V3.nxm'),q],text=True).splitlines()
    assert child[0]==hashlib.sha256(p).hexdigest() and 'CONFLICT' in child[1];out('NEW_PROCESS_HASH_AND_QUERY','PASS')
    # Test sampled corruptions and truncations; do not claim all possible errors detected.
    for pos in rng.sample(range(len(p)),100):
        bad=bytearray(p);bad[pos]^=1
        try:Logic.load(bad)
        except (ValueError,struct.error):pass
        else:raise AssertionError('corrupt snapshot accepted')
    for n in (0,10,HEADER.size,len(p)//2,len(p)-1):
        try:Logic.load(p[:n])
        except (ValueError,struct.error):pass
        else:raise AssertionError('truncation accepted')
    out('CORRUPTION_REJECTED',100,'TRUNCATIONS_REJECTED',5,'PEAK_RSS_KIB',resource.getrusage(resource.RUSAGE_SELF).ru_maxrss)
    # Online learning: retract inference after contradictory evidence arrives.
    mini=Logic(Brain());mini.learn('alfa ir beta','a','a');mini.learn('beta ir gamma','a','a')
    assert mini.query('alfa ir gamma')[0]=='SUPPORTED'
    mini.learn('alfa nav beta','b','b');assert mini.query('alfa ir beta')[0]=='CONFLICT'
    assert mini.query('alfa ir gamma')[0]=='UNKNOWN'
    mini.learn('alfa ir gamma','c','c');assert mini.query('alfa ir gamma')[0]=='SUPPORTED'
    out('ONLINE_REVISION','PASS','STAGES','SUPPORTED -> UNKNOWN -> SUPPORTED (independent direct claim)')
    (ROOT/'RESULTS.txt').write_text('\n'.join(log)+'\n',encoding='utf-8')

if __name__=='__main__':main()
