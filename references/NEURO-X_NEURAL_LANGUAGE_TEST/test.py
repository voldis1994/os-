import json, re, math, hashlib, time
from collections import Counter
from pathlib import Path
import numpy as np
ROOT=Path(__file__).parent
N=2048
TOKEN=re.compile(r'[^\W\d_]+',re.UNICODE)
def words(s): return TOKEN.findall(s.lower())
# Only raw text is supplied to learner; no synonym dictionary or equivalence labels.
TRAIN='''kaķis ķer peli
runcis ķer peli
kaķis murrā klusi
runcis murrā klusi
mazs kaķis guļ
mazs runcis guļ
suns sargā pagalmu
krancis sargā pagalmu
suns rej skaļi
krancis rej skaļi
liels suns skrien
liels krancis skrien
auto brauc ātri
mašīna brauc ātri
auto stāv garāžā
mašīna stāv garāžā
jauns auto ripo
jauna mašīna ripo
māja atrodas pilsētā
nams atrodas pilsētā
māja ir silta
nams ir silts
veca māja stāv
vecs nams stāv
ārsts ārstē pacientu
dakteris ārstē pacientu
ārsts strādā slimnīcā
dakteris strādā slimnīcā
labs ārsts palīdz
labs dakteris palīdz
bērns dzer ūdeni
bērns lasa grāmatu
putns lido debesīs
putns dzied kokā
zeme riņķo ap sauli
planēta riņķo ap sauli
zeme saņem gaismu
planēta saņem gaismu
zeme kustas kosmosā
planēta kustas kosmosā
zivs peld ūdenī
zivs dzīvo upē
uguns silda istabu
uguns deg spoži
ledus kūst saulē
ledus atdzesē ūdeni'''
class Brain:
 def __init__(self): self.ids={}; self.contexts={}; self.edges={}; self.seen=0
 def learn(self,s):
  t=words(s); self.seen+=1
  for i,w in enumerate(t):
   if w not in self.ids: self.ids[w]=len(self.ids); self.edges[w]=Counter()
   # Context neuron = ordered adjacent word, with direction.
   for ctx in ([('L',t[i-1])] if i else [])+([('R',t[i+1])] if i+1<len(t) else []):
    if ctx not in self.contexts:
     if len(self.contexts)>=N//2-1: raise ValueError('context capacity')
     self.contexts[ctx]=len(self.contexts)+1
    self.edges[w][self.contexts[ctx]]+=1
 def vector(self,w):
  v=np.zeros(N//2+1)
  for j,c in self.edges.get(w,{}).items(): v[j]=math.sqrt(c)
  n=np.linalg.norm(v); return v/n if n else v
 def wave(self,v):
  # Orthonormal real cosine subspace; each context has its own frequency.
  return np.fft.irfft(v.astype(complex)*math.sqrt(N/2),n=N,norm='backward')*math.sqrt(N)
 def recover(self,wave): return np.fft.rfft(wave,norm='backward').real*math.sqrt(2)/N
 def sentence(self,s):
  vs=[self.vector(w) for w in words(s) if w in self.ids]
  v=sum(vs,np.zeros(N//2+1)); n=np.linalg.norm(v); return v/n if n else v
 def state(self): return {'word_ids':self.ids,'context_ids':[[*k,v] for k,v in self.contexts.items()],'weights':{w:dict(c) for w,c in self.edges.items()},'sentences_seen':self.seen,'wave_samples':N}
 @classmethod
 def restore(cls,state):
  b=cls(); b.ids=state['word_ids']; b.contexts={(a,c):v for a,c,v in state['context_ids']}; b.edges={w:Counter({int(k):v for k,v in d.items()}) for w,d in state['weights'].items()}; b.seen=state['sentences_seen']; return b
 def recall(self,v,exclude=()):
  # Activate via signal recovery and a matched filter for each learned word.
  wave=self.wave(v); decoded=self.recover(wave)
  return sorted([(w,float(decoded@self.vector(w))) for w in self.ids if w not in exclude],key=lambda a:(-a[1],a[0]))

def main():
 b=Brain(); start=time.perf_counter()
 for line in TRAIN.splitlines(): b.learn(line)
 elapsed=time.perf_counter()-start
 pairs=[('kaķis','runcis','suns'),('suns','krancis','kaķis'),('auto','mašīna','māja'),('māja','nams','auto'),('ārsts','dakteris','bērns'),('zeme','planēta','zivs')]
 # Evaluation labels never enter learning. All complete query sentences are unseen.
 tasks=[('kaķis guļ klusi','runcis guļ klusi','suns guļ klusi'),('suns skrien skaļi','krancis skrien skaļi','kaķis skrien skaļi'),('auto brauc pilsētā','mašīna brauc pilsētā','māja brauc pilsētā'),('māja stāv pilsētā','nams stāv pilsētā','auto stāv pilsētā'),('ārsts palīdz slimnīcā','dakteris palīdz slimnīcā','bērns palīdz slimnīcā'),('zeme kustas ap sauli','planēta kustas ap sauli','zivs kustas ap sauli')]
 def compare(q,p,n,encode):
  v=encode(q); d=b.recover(b.wave(v)); a=float(d@encode(p)); c=float(d@encode(n)); return {'query':q,'positive':p,'negative':n,'positive_score':a,'negative_score':c,'pass':a>c+1e-9}
 r={'training_sentences':b.seen,'word_neurons':len(b.ids),'context_neurons':len(b.contexts),'connections':sum(map(len,b.edges.values())),'training_seconds':elapsed,'word_tests':[compare(*p,b.vector) for p in pairs],'sentence_tests':[compare(*p,b.sentence) for p in tasks]}
 r['recall_top3']={w:b.recall(b.vector(w),[w])[:3] for w,_,_ in pairs}
 r['novel_sentences_all_unseen']=all(s not in TRAIN.splitlines() for t in tasks for s in t)
 # Independent roundtrip, and noisy signal tests with matched retrieval ranking.
 rng=np.random.default_rng(1729); err=[]; rank={str(s):0 for s in (0,.1,.5,1,2)}
 for _ in range(1000):
  q,p,n=pairs[int(rng.integers(len(pairs)))]; v=b.vector(q); wave=b.wave(v); d=b.recover(wave); err.append(float(np.max(np.abs(d-v))))
  for sigma in (0,.1,.5,1,2):
   noisy=wave+rng.normal(0,sigma*np.sqrt(np.mean(wave**2)),N); dec=b.recover(noisy); rank[str(sigma)]+=int(dec@b.vector(p)>dec@b.vector(n))
 r['wave_tests']={'trials_per_noise_level':1000,'max_roundtrip_error':max(err),'correct_pair_rankings':rank,'noise_sigma_units':'RMS of clean waveform; independent Gaussian samples'}
 # Negative controls: unknown synonym and negation are not learned by this model.
 r['unknown_word_nonzero']=bool(np.any(b.vector('automobilis')))
 r['negation_similarity']=float(b.sentence('zeme riņķo ap sauli')@b.sentence('zeme ne riņķo ap sauli'))
 r['word_order_similarity']=float(b.sentence('kaķis ķer peli')@b.sentence('peli ķer kaķis'))
 control=Brain()
 for line in ('ūdens ir karsts','ūdens ir auksts','karsts ūdens plūst','auksts ūdens plūst'): control.learn(line)
 r['antonym_control_similarity']=float(control.vector('karsts')@control.vector('auksts'))
 r['antonym_control_training']=['ūdens ir karsts','ūdens ir auksts','karsts ūdens plūst','auksts ūdens plūst']
 # Memory serialization and independent incremental update.
 state=json.loads(json.dumps(b.state(),ensure_ascii=False)); (ROOT/'memory.json').write_text(json.dumps(state,ensure_ascii=False,separators=(',',':')),encoding='utf-8')
 restored=Brain.restore(state); r['reload_all_vectors_exact']=all(np.array_equal(b.vector(w),restored.vector(w)) for w in b.ids)
 old={w:b.vector(w).copy() for w in b.ids}; ids=dict(b.ids); ctx=dict(b.contexts)
 b.learn('robots apstrādā signālus'); b.learn('robots analizē datus')
 r['incremental']={'new_word_neurons':len(b.ids)-len(ids),'existing_ids_unchanged':all(b.ids[w]==i for w,i in ids.items()),'existing_context_ids_unchanged':all(b.contexts[k]==i for k,i in ctx.items()),'untouched_word_vectors_unchanged':sum(np.array_equal(v,b.vector(w)) for w,v in old.items()),'old_word_neurons':len(old)}
 # Three synchronized representations of one learned state, no extra knowledge.
 v=restored.vector('kaķis'); wave=restored.wave(v); ranked=restored.recall(v); scores=np.array([dict(ranked)[w] for w in restored.ids]); pixels=np.rint(np.clip(scores,0,1)*255).astype(np.uint8); impulses=(scores>=.8).astype(np.uint8)
 np.savez_compressed(ROOT/'example_signals.npz',wave=wave,pixels=pixels,impulses=impulses,words=np.array(list(restored.ids)))
 r['example']={'word':'kaķis','active_at_threshold_0.8':[w for w,i in restored.ids.items() if impulses[i]],'wave_samples':N,'pixel_count':len(pixels),'impulse_count':int(impulses.sum())}
 r['memory_json_bytes']=(ROOT/'memory.json').stat().st_size; r['raw_training_utf8_bytes']=len(TRAIN.encode()); r['memory_sha256']=hashlib.sha256((ROOT/'memory.json').read_bytes()).hexdigest()
 (ROOT/'training.txt').write_text(TRAIN,encoding='utf-8'); (ROOT/'results.json').write_text(json.dumps(r,ensure_ascii=False,indent=2),encoding='utf-8'); print(json.dumps(r,ensure_ascii=False,indent=2))
if __name__=='__main__': main()
