"""Reproducible VM workload and idealized switching test; not a power measurement."""
import json, os, pathlib, random, statistics, subprocess, tempfile, math
root=pathlib.Path(__file__).resolve().parent
modes=['idle','constant','random','alternate']
runs={m:[] for m in modes}
with tempfile.TemporaryDirectory() as tmp:
 exe=str(pathlib.Path(tmp)/'impulse_test')
 subprocess.run(['gcc','-O2','-std=c11',str(root/'neuro_x_impulse_vm.c'),'-o',exe],check=True)
 # one allowed virtual CPU, identical code and addresses for all active patterns
 core=min(os.sched_getaffinity(0))
 os.sched_setaffinity(0,{core})
 rnd=random.Random(123)
 for i in range(5):
  order=modes.copy();rnd.shuffle(order)
  for m in order:
   r=json.loads(subprocess.check_output([exe,m],text=True));runs[m].append(r)
summary={}
for m,rs in runs.items():
 summary[m]={'cpu_pct_median':statistics.median(100*r['cpu_s']/r['wall_s'] for r in rs),'million_copies_s_median':statistics.median(r['copies']/r['wall_s']/1e6 for r in rs),'data_toggles_per_word':rs[0]['data_toggles_per_word'],'wall_s_median':statistics.median(r['wall_s'] for r in rs)}
# model only: ideal 64-bit parallel bus, successive payload words; not DDR wire traffic.
# Different voltage traces can decode differently. No extra information from reducing amplitude.
import numpy as np
rng=np.random.default_rng(49)
bits=rng.integers(0,2,100000,dtype=np.int8)
noise=rng.normal(0,1e-3,size=bits.size)
curve=[]
for a in [1,0.01,0.001,0.0001,0.000001]:
 signal=a*(2*bits.astype(float)-1)+noise
 curve.append({'amplitude':a,'noise_std':0.001,'accuracy_pct':float(100*np.mean((signal>0)==bits))})
result={'environment':{'cpu':next((s.split(':',1)[1].strip() for s in pathlib.Path('/proc/cpuinfo').read_text().splitlines() if s.startswith('model name')),'unknown'),'pinned_virtual_cpu':core,'power_measured':False,'repetitions':5},'summary':summary,'raw_trials':runs,'idealized_noise_simulation':curve}
(root/'neuro_x_impulse_vm_results.json').write_text(json.dumps(result,indent=2))
print(json.dumps({k:v for k,v in result.items() if k!='raw_trials'},indent=2))
