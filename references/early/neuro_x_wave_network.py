#!/usr/bin/env python3
"""NEURO-X global wave: repeatable digital experiment, not a current measurement.
Run: python neuro_x_wave_network.py (requires numpy).
64 Walsh channels share a single periodically extended 4096-sample waveform.
The waveform alone stores the 4096 payload bits; the oracle/reference is only
used to verify tests. Synthetic noise and leakage are not hardware-calibrated.
"""
import os
os.environ['OPENBLAS_NUM_THREADS']='1'
os.environ['OMP_NUM_THREADS']='1'
import json, time, pathlib, zlib, platform
import numpy as np
N=64; B=64; SEED=20261217

def hadamard(n):
    h=np.ones((1,1),dtype=np.float64)
    while len(h)<n: h=np.block([[h,h],[h,-h]])
    return h
H=hadamard(N)
assert np.array_equal(H@H.T,N*np.eye(N))

class Wave:
    def __init__(self, bits):
        self.samples=H.T@(2*bits.astype(float)-1)/N
    def read(self, node):
        return (H[node]@self.samples>=0).astype(np.uint8)
    def write(self,node,new):
        old=self.read(node)
        self.samples+=np.outer(H[node],2*(new.astype(float)-old))/N
    def all(self):
        return (H@self.samples>=0).astype(np.uint8)
    def bit(self,node,slot):
        return int(H[node]@self.samples[:,slot]>=0)

def iso(bits, targets, words):
    w=Wave(bits); ref=bits.copy(); fail_read=fail_target=fail_other=other_bits=0
    for k,new in zip(targets,words):
        fail_read+=int(not np.array_equal(w.read(k),ref[k]))
        w.write(k,new); ref[k]=new
        actual=w.all(); diff=actual!=ref
        fail_target+=int(diff[k].any()); diff[k]=False
        fail_other+=int(diff.any()); other_bits+=int(diff.sum())
    return dict(trials=len(targets),read_errors=fail_read,target_write_errors=fail_target,
                trials_other_memory_changed=fail_other,other_bit_errors=other_bits,
                final_exact=bool(np.array_equal(w.all(),ref)))

def infer(query):
    # Learn an unknown 2-input Boolean rule from selected experiments.
    # No rule name or solution provided: hypotheses are all 16 truth tables.
    candidates=list(range(16)); observations=[]
    while len(candidates)>1:
        pos=max(range(4),key=lambda i:min(sum((c>>i)&1 for c in candidates),sum(1-((c>>i)&1) for c in candidates)))
        result=query(pos//2,pos%2)
        observations.append([pos//2,pos%2,result])
        candidates=[c for c in candidates if ((c>>pos)&1)==result]
    return candidates[0],observations

def learning(rng,bits):
    w=Wave(bits); correct=0; other_errors=0; train=[]; examples=[]; learned_nodes=[]; rule_write_errors=0
    for hidden in rng.permutation(16):
        # Oracle is separate from learner, implements an unknown environment.
        def oracle(a,b): return (int(hidden)>>(2*a+b))&1
        found,obs=infer(oracle); train.append(len(obs))
        # Store the four-bit rule inside the same wave, at a new memory node.
        rule_node=3+len(learned_nodes); before=w.all(); rule_word=w.read(rule_node)
        rule_word[:4]=[(found>>i)&1 for i in range(4)]
        w.write(rule_node,rule_word); after=w.all()
        rule_write_errors+=int(np.count_nonzero(after[np.arange(N)!=rule_node]!=before[np.arange(N)!=rule_node]))
        learned_nodes.append((rule_node,found))
        if hidden in [6,8,14]: examples.append(dict(hidden_table=int(hidden),learned_table=found,observations=obs))
        for _ in range(100):
            a=rng.integers(0,2,B,dtype=np.uint8); b=rng.integers(0,2,B,dtype=np.uint8)
            w.write(0,a); w.write(1,b); before=w.all()
            aa=w.read(0); bb=w.read(1)
            recovered_rule=sum(int(v)<<i for i,v in enumerate(w.read(rule_node)[:4]))
            prediction=((recovered_rule>>(2*aa+bb))&1).astype(np.uint8)
            expected=((int(hidden)>>(2*a+b))&1).astype(np.uint8)
            w.write(2,prediction); after=w.all()
            correct+=int(np.count_nonzero(after[2]==expected))
            other_errors+=int(np.count_nonzero(after[np.arange(N)!=2]!=before[np.arange(N)!=2]))
    return dict(rules=16,held_out_words=1600,held_out_bits=1600*B,correct_bits=correct,
                other_bit_errors=other_errors,rule_write_other_bit_errors=rule_write_errors,
                rules_retained=sum(sum(int(v)<<i for i,v in enumerate(w.read(k)[:4]))==r for k,r in learned_nodes),
                queries_per_rule=train,examples=examples)

def stress(rng,bits):
    w=Wave(bits); out=[]
    for sigma in [0,.02,.05,.10,.125,.20,.30,.50]:
        errors=wrong_frames=0; trials=300
        for _ in range(trials):
            noisy=w.samples+rng.normal(0,sigma,w.samples.shape)
            wrong=(H@noisy>=0)!=bits
            errors+=int(wrong.sum()); wrong_frames+=int(wrong.any())
        out.append(dict(noise_sigma=sigma,trials=trials,bits=trials*N*B,bit_errors=errors,
                        accuracy_pct=100*(1-errors/(trials*N*B)),frames_with_errors=wrong_frames))
    return out

def leakage(bits):
    w=Wave(bits); out=[]; src=17; dst=18
    # Inject a leaked copy of source symbol into a different orthogonal channel.
    for coupling in [0,.25,.5,.9,1,1.1,2]:
        signal=w.samples+coupling*np.outer(H[dst],2*bits[src].astype(float)-1)/N
        wrong=(H@signal>=0)!=bits
        out.append(dict(coupling=coupling,source_errors=int(wrong[src].sum()),other_errors=int(wrong[np.arange(N)!=src].sum())))
    return out

def speed(bits,targets,words):
    times=[]
    for _ in range(5):
        w=Wave(bits); ref=bits.copy()
        t=time.perf_counter_ns()
        for k,new in zip(targets,words): old=w.read(k); w.write(k,new)
        a=time.perf_counter_ns()-t
        t=time.perf_counter_ns()
        for k,new in zip(targets,words): old=ref[k].copy(); ref[k]=new
        b=time.perf_counter_ns()-t
        assert np.array_equal(w.all(),ref)
        times.append([a/len(targets)/1000,b/len(targets)/1000])
    median=np.median(times,axis=0)
    return dict(wave_us_per_read_write=float(median[0]),direct_us_per_read_write=float(median[1]),ratio=float(median[0]/median[1]),trials_per_repeat=len(targets),repeats=5,baseline='uint8 per bit NumPy array; no per-operation full memory verification in either benchmark')

def main():
    rng=np.random.default_rng(SEED); bits=rng.integers(0,2,(N,B),dtype=np.uint8)
    words=rng.integers(0,2,(10000,B),dtype=np.uint8); targets=rng.integers(0,N,10000)
    wave=Wave(bits); compact=np.rint(wave.samples*N).astype(np.int8)
    restored=Wave(bits); restored.samples=compact.astype(float)/N
    assert np.array_equal(restored.all(),bits)
    packed=np.packbits(bits).tobytes(); q=compact.tobytes()
    report=dict(seed=SEED,nodes=N,bits_per_node=B,global_wave_samples=int(wave.samples.size),
                memory=dict(payload_bits=N*B,packed_bytes=len(packed),wave_float64_bytes=wave.samples.nbytes,
                            wave_int8_bytes=len(q),wave_int8_zlib_bytes=len(zlib.compress(q,9)),packed_zlib_bytes=len(zlib.compress(packed,9))),
                repeat_same_node=iso(bits,np.full(10000,17),words),random_nodes=iso(bits,targets,words),
                learning=learning(rng,bits),noise=stress(rng,bits),leakage=leakage(bits),speed=speed(bits,targets,words),
                single_bit_samples=N,full_node_samples=N*B,
                limitation='Discrete periodic wave model; no physical current, acoustic hardware, energy or transistor isolation measured. Truth-table learning is limited to two Boolean inputs. Channel code is fixed and generated, not learned. A full node correlation reads the entire waveform, unlike a single-bit read.')
    out=pathlib.Path(__file__).with_name('neuro_x_wave_network_results.json'); out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))
if __name__=='__main__': main()
