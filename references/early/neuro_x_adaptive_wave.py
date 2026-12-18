#!/usr/bin/env python3
"""Adaptive wave memory and causal-rule learning, entirely digital.
Run: python neuro_x_adaptive_wave.py (requires numpy).
No preassigned carrier codebook or graph; observations drive node creation.
The experiment supplies names, order, independent intervention data, and a
bounded hypothesis class (Boolean rules of up to two parents). No physical
current, energy, or general intelligence is measured.
"""
import os
os.environ['OPENBLAS_NUM_THREADS']='1'
os.environ['OMP_NUM_THREADS']='1'
import json, pathlib, time, itertools, zlib, platform
import numpy as np
N=128; B=64; SEED=20261217
OUT=pathlib.Path(__file__).resolve().parent

class Wave:
    def __init__(self, rng):
        self.rng=rng; self.codes=np.empty((0,N)); self.samples=np.zeros((N,B)); self.names=[]
    def add(self,name,word):
        if name in self.names: raise ValueError('duplicate')
        if len(self.names)>=N: raise ValueError('no free orthogonal dimension')
        # Generate candidates at runtime; remove overlap with existing codes.
        c=self.rng.choice([-1.,1.],size=(8,N))
        for _ in range(2): c-=(c@self.codes.T)@self.codes
        norms=np.linalg.norm(c,axis=1); k=int(np.argmax(norms))
        if norms[k]<1e-10: raise ValueError('no independent candidate')
        code=c[k]/norms[k]; self.codes=np.vstack((self.codes,code)); self.names.append(name)
        self.samples+=np.outer(code,2*word.astype(float)-1)
        return len(self.names)-1
    def read(self,node): return (self.codes[node]@self.samples>=0).astype(np.uint8)
    def all(self): return (self.codes@self.samples>=0).astype(np.uint8)
    def write(self,node,word):
        old=self.read(node)
        self.samples+=np.outer(self.codes[node],2*(word.astype(float)-old))

def word_for(rule):
    # arity (2 bits), parent IDs (6+6 bits), truth table (4 bits), remaining zero.
    parents,table=rule; n=len(parents)
    v=n | ((parents[0] if n else 0)<<2) | ((parents[1] if n==2 else 0)<<8) | (table<<14)
    return np.array([(v>>i)&1 for i in range(B)],dtype=np.uint8)

def rule_from(word):
    v=sum(int(b)<<i for i,b in enumerate(word)); n=v&3
    if n>2: raise ValueError('invalid rule')
    return tuple([(v>>2)&63,(v>>8)&63][:n]),(v>>14)&15

def apply(rule,x):
    parents,table=rule; idx=np.zeros(len(x),dtype=np.uint8)
    for p in parents: idx=idx*2+x[:,p]
    return ((table>>idx)&1).astype(np.uint8)

def discover(x,y):
    # Fit minimal parent set, requiring all input combinations observed and no contradictions.
    # No access to the oracle's parent IDs or truth table.
    for arity in range(3):
        for ps in itertools.combinations(range(x.shape[1]),arity):
            idx=np.zeros(len(x),dtype=np.uint8)
            for p in ps: idx=idx*2+x[:,p]
            count=np.bincount(idx,minlength=2**arity)
            ones=np.bincount(idx,weights=y,minlength=2**arity)
            if np.all(count>0) and np.all((ones==0)|(ones==count)):
                return ps,sum(int(a>0)<<i for i,a in enumerate(ones))
    return None

def main():
    start=time.perf_counter(); rng=np.random.default_rng(SEED); w=Wave(np.random.default_rng(SEED+1)); oracle={}; ref=[]
    growth_errors=0; learned=[]; root_count=12; correct_edges=correct_rules=correct_preds=pred_count=0
    essential=[t for t in range(16) if any(((t>>i)^(t>>(i^1)))&1 for i in range(4)) and any(((t>>i)^(t>>(i^2)))&1 for i in range(4))]
    # Start with no nodes or assigned codes. Names arrive as environment observations.
    for i in range(root_count):
        old=w.all(); word=rng.integers(0,2,B,dtype=np.uint8); w.add(f'input_{i}',word); ref.append(word.copy())
        growth_errors+=int(np.count_nonzero(w.all()[:-1]!=old))
    stages=[len(w.names)]; learn_start=time.perf_counter()
    for i in range(root_count,64):
        # Hidden synthetic environment. Parents and table only known to oracle.
        arity=int(rng.choice([0,1,2],p=[.08,.22,.70])); ps=tuple(sorted(int(p) for p in rng.choice(i,arity,replace=False)))
        table=int(rng.choice(essential if arity==2 else [1,2] if arity==1 else [0,1])); hidden=(ps,table); oracle[i]=hidden
        x=rng.integers(0,2,(256,i),dtype=np.uint8); y=apply(hidden,x)
        found=discover(x,y)
        if found is None: raise RuntimeError('no rule found')
        old=w.all(); word=word_for(found); w.add(f'observation_{i}',word); ref.append(word.copy())
        growth_errors+=int(np.count_nonzero(w.all()[:-1]!=old))
        restored=rule_from(w.read(i)); correct_rules+=int(restored==hidden)
        correct_edges+=len(set(restored[0])&set(ps))
        test=rng.integers(0,2,(512,i),dtype=np.uint8); good=int(np.count_nonzero(apply(restored,test)==apply(hidden,test)))
        correct_preds+=good; pred_count+=len(test)
        learned.append(dict(node=i,parents=list(restored[0]),truth_table=restored[1],hidden_parents=list(ps),hidden_truth_table=table,heldout_correct=good))
        if (i+1)%4==0: stages.append(i+1)
    learn_s=time.perf_counter()-learn_start
    # End-to-end prediction on unseen root assignments, with rules read from wave.
    actual=rng.integers(0,2,(1024,64),dtype=np.uint8); predicted=actual.copy()
    for i in range(root_count,64):
        actual[:,i]=apply(oracle[i],actual)
        predicted[:,i]=apply(rule_from(w.read(i)),predicted)
    end_correct=int(np.count_nonzero(actual[:,root_count:]==predicted[:,root_count:])); end_total=1024*(64-root_count)
    # Deliberately out-of-class parity rule: should remain unknown, not invent a 2-input explanation.
    x=np.array(list(itertools.product([0,1],repeat=3)),dtype=np.uint8)
    unknown=discover(x,x.sum(axis=1)%2) is None
    # Save actual learned code matrix and global wave, reload, verify memory and rules.
    snapshot=OUT/'neuro_x_adaptive_wave.npz'; np.savez_compressed(snapshot,codes=w.codes,samples=w.samples,names=np.array(w.names))
    reloaded=Wave(np.random.default_rng(0))
    with np.load(snapshot,allow_pickle=False) as f:
        reloaded.codes=f['codes']; reloaded.samples=f['samples']; reloaded.names=f['names'].tolist()
    restart_ok=bool(np.array_equal(reloaded.all(),np.array(ref)))
    # Stress test on a copy of the learned memory, verify ALL nodes after every write.
    expected=np.array(ref); trial_count=10000; other_errors=target_errors=read_errors=0; other_trials=0
    t=time.perf_counter()
    for i in range(trial_count):
        k=17 if i<trial_count//2 else int(rng.integers(0,64)); new=rng.integers(0,2,B,dtype=np.uint8)
        read_errors+=int(np.count_nonzero(reloaded.read(k)!=expected[k])); reloaded.write(k,new); expected[k]=new
        diff=reloaded.all()!=expected; target_errors+=int(diff[k].sum()); diff[k]=False
        other_errors+=int(diff.sum()); other_trials+=int(diff.any())
    isolation_s=time.perf_counter()-t
    # Restore learned wave from snapshot rather than using overwritten stress memory.
    noise=[]; expected_original=w.all(); cross=w.codes@w.codes.T-np.eye(64)
    for sigma in [0,.1,.25,.5,1.,2.]:
        errors=0; repeats=100
        for _ in range(repeats):
            noised=w.samples+rng.normal(0,sigma,w.samples.shape)
            errors+=int(np.count_nonzero((w.codes@noised>=0)!=expected_original))
        noise.append(dict(sigma=sigma,bits=repeats*64*B,errors=errors,accuracy_pct=100*(1-errors/(repeats*64*B))))
    # Explicit coupling stress: source leaks into receiver; compare unaffected nodes.
    leak=[]; src=17; dst=18; signs=2*expected_original[src].astype(float)-1
    for coupling in [0,.1,.5,1.1]:
        changed=(w.codes@(w.samples+coupling*np.outer(w.codes[dst],signs))>=0)!=expected_original
        leak.append(dict(coupling=coupling,receiver_errors=int(changed[dst].sum()),other_errors=int(changed[np.arange(64)!=dst].sum())))
    # Same read/write operations without verification overhead, 3 repeated timings.
    targets=rng.integers(0,64,1000); words=rng.integers(0,2,(1000,B),dtype=np.uint8); timings=[]
    for _ in range(3):
        q=Wave(rng); q.codes=w.codes.copy(); q.samples=w.samples.copy(); q.names=w.names.copy(); arr=w.all()
        t=time.perf_counter_ns()
        for k,v in zip(targets,words): q.read(k); q.write(k,v)
        wave_us=(time.perf_counter_ns()-t)/1000/len(targets)
        t=time.perf_counter_ns()
        for k,v in zip(targets,words): arr[k].copy(); arr[k]=v
        direct_us=(time.perf_counter_ns()-t)/1000/len(targets)
        assert np.array_equal(q.all(),arr); timings.append([wave_us,direct_us])
    med=np.median(timings,axis=0)
    packed=np.packbits(w.all()).tobytes(); n_edges=sum(len(p) for p,_ in oracle.values()); predicted_edges=sum(len(a['parents']) for a in learned)
    report=dict(seed=SEED,environment=platform.machine(),initial_nodes=0,final_nodes=len(w.names),growth_stages=stages,roots=root_count,learned_nodes=len(learned),
        growth_other_bit_errors=growth_errors,max_code_overlap=float(np.max(np.abs(cross))),
        learning=dict(rules_correct=correct_rules,rules_total=len(learned),true_edges=n_edges,predicted_edges=predicted_edges,correct_edges=correct_edges,train_rows_per_node=256,heldout_correct=correct_preds,heldout_total=pred_count,end_to_end_correct=end_correct,end_to_end_total=end_total,out_of_class_rejected=unknown,seconds=learn_s,details=learned),
        restart_exact=restart_ok,isolation=dict(trials=trial_count,same_node_trials=trial_count//2,random_node_trials=trial_count//2,read_bit_errors=read_errors,target_bit_errors=target_errors,other_bit_errors=other_errors,other_error_trials=other_trials,other_bits_checked=trial_count*63*B,seconds=isolation_s),
        noise=noise,leakage=leak,memory=dict(payload_bits=64*B,packed_bytes=len(packed),wave_bytes=w.samples.nbytes,code_bytes=w.codes.nbytes,snapshot_bytes=snapshot.stat().st_size,packed_zlib_bytes=len(zlib.compress(packed))),
        benchmark=dict(wave_us=float(med[0]),direct_us=float(med[1]),ratio=float(med[0]/med[1]),baseline='uint8 NumPy bit array, same read/write, no full verification'),
        total_seconds=time.perf_counter()-start,limitation='Digital floating-point wave; generated codes are not learned semantic concepts. Names, causal ordering, independent intervention samples and bounded Boolean hypothesis class supplied by experiment. No hardware current, energy or transistor isolation measured. Each read correlates full waveform. Snapshot needs codes and wave.')
    (OUT/'neuro_x_adaptive_wave_results.json').write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps({**report,'learning':{k:v for k,v in report['learning'].items() if k!='details'}},indent=2))
if __name__=='__main__': main()
