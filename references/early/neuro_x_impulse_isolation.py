#!/usr/bin/env python3
"""NX experiment: digital simulation of selective electrical impulse addressing.
No physical currents measured. 64 orthogonal signatures, 64 chips each.
Each node stores an independent 64-bit memory word. The same addressed
waveform is regenerated for read and write; writes toggle one fixed bit.
Synthetic Gaussian noise and neighbor leakage are illustrative, not calibrated.
"""
import os
os.environ['OPENBLAS_NUM_THREADS']='1'
os.environ['OMP_NUM_THREADS']='1'
import numpy as np
import json, time, pathlib
N=64; THRESHOLD=0.5; BATCH=2048; SEED=20261217

def hadamard(n):
    h=np.ones((1,1),dtype=np.float64)
    while len(h)<n: h=np.block([[h,h],[h,-h]])
    return h
H=hadamard(N)
assert np.array_equal(H@H.T,N*np.eye(N))

def test(name, targets, coupling, noise, amplitude, seed):
    rng=np.random.default_rng(seed)
    misses=wrong_trials=wrong_total=clean=read_ok=write_ok=0
    max_other=-np.inf; min_target=np.inf
    words=rng.integers(0,2**64,size=N,dtype=np.uint64)
    expected=words.copy(); t=time.perf_counter()
    for start in range(0,len(targets),BATCH):
        target=targets[start:start+BATCH]; row=np.arange(len(target));
        signal=amplitude*(H[target]+coupling*(H[(target-1)%N]+H[(target+1)%N]))
        if noise: signal+=rng.normal(0,noise,signal.shape)
        scores=signal@H.T/N
        selected=scores>=THRESHOLD
        chosen=selected[row,target].copy()
        other=selected.copy(); other[row,target]=False
        n_other=other.sum(axis=1)
        min_target=min(min_target,float(scores[row,target].min()))
        scores[row,target]=-np.inf
        max_other=max(max_other,float(scores.max()))
        misses+=int((~chosen).sum()); wrong_trials+=int((n_other>0).sum()); wrong_total+=int(n_other.sum())
        exact=chosen & (n_other==0); clean+=int(exact.sum())
        # Actual independent node reads and writes, not just a final checksum.
        # Read all active addresses; compare against expected single-address result.
        # Check EVERY memory word after each write against its expected state.
        # A separate reference memory is updated only at the requested address.
        for j,idx in enumerate(target):
            active=np.flatnonzero(selected[j])
            read_ok+=int(len(active)==1 and active[0]==idx and words[idx]==expected[idx])
            before=words.copy()
            words[active]^=np.uint64(1)
            expected[idx]^=np.uint64(1)
            changed=words!=before
            write_ok+=int(changed.sum()==1 and changed[idx])
    return dict(name=name,trials=len(targets),coupling=coupling,noise_sigma=noise,amplitude=amplitude,
        exact_activation=clean,target_misses=misses,trials_other_active=wrong_trials,other_activations=wrong_total,
        read_correct_including_memory_state=read_ok,isolated_writes=write_ok,
        final_memory_matches_reference=bool(np.array_equal(words,expected)),max_other_score=max_other,min_target_score=min_target,
        elapsed_s=round(time.perf_counter()-t,4))

def main():
    rng=np.random.default_rng(SEED)
    all_targets=np.tile(np.arange(N),1024); rng.shuffle(all_targets)
    fixed=np.full(10000,17)
    configs=[('repeat_same_node_ideal',fixed,0,0,1),('all_nodes_ideal',all_targets,0,0,1),('all_nodes_moderate_noise_leakage',all_targets,.2,.2,1),('all_nodes_strong_leakage',all_targets,.6,.2,1),('all_nodes_high_noise',all_targets,.2,1.5,1),('all_nodes_low_amplitude',all_targets,.2,.2,.1)]
    results=[test(*c,SEED+i+1) for i,c in enumerate(configs)]
    # A 64-chip code is a waveform, not one bit; no claims of compression.
    report={'nodes':N,'chips_per_address':N,'word_bits':64,'threshold':THRESHOLD,'seed':SEED,'results':results,
            'limitation':'Digital mathematical simulation only; no physical current, voltage, switching or energy measurements.'}
    out=pathlib.Path(__file__).with_name('neuro_x_impulse_isolation_results.json'); out.write_text(json.dumps(report,indent=2)+'\n')
    print(json.dumps(report,indent=2))
if __name__=='__main__': main()
