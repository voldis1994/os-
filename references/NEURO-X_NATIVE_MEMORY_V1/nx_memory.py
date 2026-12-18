#!/usr/bin/env python3
"""NX-MEMORY prototype: raw byte layout, no JSON or persisted wave samples."""
import argparse, hashlib, math, os, re, struct, subprocess, sys, time, random
from collections import Counter
from pathlib import Path
import numpy as np

ROOT = Path(__file__).resolve().parent
N = 2048
MAGIC = b'NXM1'
HEADER = struct.Struct('<4sIIIII32s')  # magic, generation, seen, words, contexts, payload_len, digest
SLOT = 4096  # two fixed slots in a simulated block device

def varint(x):
    if x < 0: raise ValueError('negative')
    out = bytearray()
    while x >= 128:
        out.append((x & 127) | 128); x >>= 7
    out.append(x)
    return bytes(out)

class Reader:
    def __init__(self, data): self.data, self.p = data, 0
    def take(self,n):
        if n < 0 or self.p+n > len(self.data): raise ValueError('truncated payload')
        v = self.data[self.p:self.p+n]; self.p += n; return v
    def num(self):
        x=0
        for i in range(10):
            c=self.take(1)[0]; x|=(c&127)<<(7*i)
            if c<128: return x
        raise ValueError('varint overflow')

class Brain:
    def __init__(self): self.words=[]; self.ids={}; self.contexts=[]; self.cids={}; self.edges=[]; self.seen=0
    def word(self,w):
        if w not in self.ids:
            self.ids[w]=len(self.words); self.words.append(w); self.edges.append(Counter())
        return self.ids[w]
    def context(self,c):
        if c not in self.cids:
            if len(self.contexts)>=N//2-1: raise ValueError('frequency capacity')
            self.cids[c]=len(self.contexts)+1; self.contexts.append(c)
        return self.cids[c]
    def learn(self,line):
        ts=re.findall(r'[^\W\d_]+',line.lower()); self.seen+=1
        # preserve first occurrence ordering, including contexts referencing words not yet visited
        for w in ts: self.word(w)
        for i,w in enumerate(ts):
            for c in ([(0,self.ids[ts[i-1]])] if i else [])+ ([(1,self.ids[ts[i+1]])] if i+1<len(ts) else []):
                self.edges[self.ids[w]][self.context(c)]+=1
    def vector(self,w):
        v=np.zeros(N//2+1)
        if w in self.ids:
            for c,n in self.edges[self.ids[w]].items(): v[c]=math.sqrt(n)
        norm=np.linalg.norm(v)
        return v/norm if norm else v
    def wave(self,w): return np.fft.irfft(self.vector(w).astype(complex)*math.sqrt(N/2),n=N)*math.sqrt(N)
    def recover(self,wave): return np.fft.rfft(wave).real*math.sqrt(2)/N
    def signals(self,w):
        wave=self.wave(w); recovered=self.recover(wave)
        scores=np.array([float(recovered@self.vector(v)) for v in self.words]); pixels=np.rint(np.clip(scores,0,1)*255).astype(np.uint8); pulses=(scores>=.8).astype(np.uint8)
        return wave,pixels,pulses,scores
    def pack(self,gen=1):
        p=bytearray()
        for w in self.words:
            s=w.encode(); p+=varint(len(s))+s
        for d,i in self.contexts: p+=varint(2*i+d)
        for edges in self.edges:
            p+=varint(len(edges)); prev=0
            for c,n in sorted(edges.items()): p+=varint(c-prev)+varint(n); prev=c
        prefix=struct.pack('<4sIIIII',MAGIC,gen,self.seen,len(self.words),len(self.contexts),len(p))
        return prefix+hashlib.sha256(prefix+p).digest()+p
    @classmethod
    def unpack(cls,blob):
        if len(blob)<HEADER.size: raise ValueError('short header')
        magic,gen,seen,nw,nc,size,digest=HEADER.unpack_from(blob)
        if magic!=MAGIC or size>len(blob)-HEADER.size or nc>=N//2 or nw>size: raise ValueError('invalid header')
        p=blob[HEADER.size:HEADER.size+size]
        if hashlib.sha256(blob[:24]+p).digest()!=digest: raise ValueError('checksum mismatch')
        r=Reader(p); b=cls(); b.seen=seen
        for _ in range(nw):
            w=r.take(r.num()).decode('utf-8')
            if not w or w in b.ids: raise ValueError('invalid word')
            b.word(w)
        for _ in range(nc):
            c=r.num(); d,i=c%2,c//2
            if i>=nw or (d,i) in b.cids: raise ValueError('invalid context')
            b.context((d,i))
        for edges in b.edges:
            count=r.num(); prev=0
            if count>nc: raise ValueError('invalid edge count')
            for _ in range(count):
                delta,n=r.num(),r.num(); prev+=delta
                if not delta or not n or prev>nc: raise ValueError('invalid edge')
                edges[prev]=n
        if r.p!=len(p): raise ValueError('trailing payload')
        return b,gen

def read_latest(path):
    choices=[]
    with open(path,'rb') as f:
        for i in range(2):
            f.seek(i*SLOT); blob=f.read(SLOT)
            try: b,g=Brain.unpack(blob); choices.append((g,i,b))
            except (ValueError,UnicodeError,struct.error): pass
    if not choices: raise ValueError('no valid slot')
    return max(choices,key=lambda x:x[0])

def commit(path,b,gen,slot,partial=None):
    blob=b.pack(gen)
    if len(blob)>SLOT: raise ValueError('slot capacity exceeded')
    with open(path,'r+b') as f:
        f.seek(slot*SLOT)
        f.write(blob.ljust(SLOT,b'\0') if partial is None else blob[:partial]); f.flush(); os.fsync(f.fileno())

def signature(b):
    h=hashlib.sha256()
    for w in b.words:
        for a in b.signals(w)[:3]: h.update(a.tobytes())
    return h.hexdigest()

def main():
    path=ROOT/'NX_MEMORY.raw'; snap=ROOT/'NX_MEMORY.nxm'; report=ROOT/'RESULTS.txt'
    t=time.perf_counter(); b=Brain(); train=(ROOT/'training.txt').read_text(encoding='utf-8')
    for line in train.splitlines(): b.learn(line)
    train_ms=(time.perf_counter()-t)*1000
    blob=b.pack(); snap.write_bytes(blob); path.write_bytes(bytes(2*SLOT)); commit(path,b,1,0)
    expected=signature(b)
    actual=subprocess.check_output([sys.executable,__file__,'--read',str(path)],text=True).strip()
    assert actual==expected
    restore,g=Brain.unpack(snap.read_bytes()); assert restore.pack(g)==blob
    pairs=[('kaķis','runcis','suns'),('suns','krancis','kaķis'),('auto','mašīna','māja'),('māja','nams','auto'),('ārsts','dakteris','bērns'),('zeme','planēta','zivs')]
    scores=[]
    for q,p,n in pairs:
        d=restore.recover(restore.wave(q)); a=float(d@restore.vector(p)); c=float(d@restore.vector(n)); assert a>c+1e-9; scores.append((q,p,n,a,c))
    rng=random.Random(20261217); maxerr=0.; hits=0; t=time.perf_counter()
    for _ in range(1000):
        q,p,n=rng.choice(pairs); v=restore.vector(q); d=restore.recover(restore.wave(q)); maxerr=max(maxerr,float(np.max(abs(v-d)))); hits+=int(d@restore.vector(p)>d@restore.vector(n))
    wave_ms=(time.perf_counter()-t)*1000/1000
    assert hits==1000
    old={w:restore.vector(w).copy() for w in restore.words}; oldids=dict(restore.ids); oldc=dict(restore.cids)
    for line in ('robots apstrādā signālus','robots analizē datus'): restore.learn(line)
    unchanged=sum(np.array_equal(restore.vector(w),v) for w,v in old.items()); assert unchanged==len(old) and all(restore.ids[w]==i for w,i in oldids.items()) and all(restore.cids[c]==i for c,i in oldc.items())
    grown=restore.pack(2); commit(path,restore,2,1,partial=HEADER.size+10); assert read_latest(path)[0]==1 and signature(read_latest(path)[2])==expected
    commit(path,restore,2,1); assert read_latest(path)[0]==2
    assert subprocess.check_output([sys.executable,__file__,'--read',str(path)],text=True).strip()==signature(restore)
    # Single-bit corruption in every byte of compact snapshot, excluding nothing.
    detected=0
    for i in range(len(blob)):
        corrupt=bytearray(blob); corrupt[i]^=1
        try: Brain.unpack(corrupt)
        except (ValueError,UnicodeError,struct.error): detected+=1
    assert detected==len(blob)
    # Corrupt newest generation on raw image; previous generation should remain valid.
    with open(path,'r+b') as f:
        f.seek(SLOT+HEADER.size+10); x=f.read(1); f.seek(-1,1); f.write(bytes([x[0]^1])); f.flush(); os.fsync(f.fileno())
    assert read_latest(path)[0]==1 and signature(read_latest(path)[2])==expected
    commit(path,restore,2,1)
    # Independent loading timing, compact logical snapshot only (not disk speed).
    t=time.perf_counter()
    for _ in range(1000): Brain.unpack(blob)
    load_us=(time.perf_counter()-t)*1000
    lines=[f'Training text bytes: {len(train.encode())}',f'Training sentences: {b.seen}',f'Word neurons: {len(b.words)}',f'Context neurons: {len(b.contexts)}',f'Edges: {sum(map(len,b.edges))}',f'Logical snapshot bytes: {len(blob)}',f'Header bytes: {HEADER.size}',f'Raw image reserved bytes: {path.stat().st_size}',f'Cross-process signal digest match: {actual==expected}',f'Exact reserialization: {b.pack()==Brain.unpack(blob)[0].pack()}',f'Signal ranking trials: {hits}/1000',f'Max wave roundtrip error: {maxerr:.3g}',f'New neurons (words): {len(restore.words)-len(b.words)}',f'Old vectors unchanged: {unchanged}/{len(old)}',f'Grown snapshot bytes: {len(grown)}',f'Torn write recovery: PASS',f'Newest slot corruption fallback: PASS',f'Single bit corruption tests detected: {detected}/{len(blob)}',f'Train ms: {train_ms:.3f}',f'Mean wave test ms: {wave_ms:.4f}',f'Mean compact decode us: {load_us:.2f}',f'Signal SHA256: {expected}',f'Snapshot SHA256: {hashlib.sha256(blob).hexdigest()}']
    lines += [f'Association {q} -> {p}: {a:.6f}; control {n}: {c:.6f}' for q,p,n,a,c in scores]
    report.write_text('\n'.join(lines)+'\n',encoding='utf-8'); print(report.read_text())

if __name__=='__main__':
    p=argparse.ArgumentParser(); p.add_argument('--read',type=Path); a=p.parse_args()
    if a.read: print(signature(read_latest(a.read)[2]))
    else: main()
