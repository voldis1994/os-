"""NEURO-X: compact periodic mathematical curve, selective access and amplitude test.
Run: python neuro_x_global_curve_test.py (requires numpy, countryinfo).
The archive is self-contained data; no external knowledge is used for decoding.
This is a software representation, not physical analog memory.
"""
import ast, hashlib, importlib.util, json, statistics, struct, time, zlib
from pathlib import Path
import numpy as np
from countryinfo import CountryInfo

ROOT=Path(__file__).resolve().parent
AMP=1e-12
MAGIC=b'NXCV1\0\0\0'
HEADER=struct.Struct('>8sI')

def jbytes(obj):
    return json.dumps(obj,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode()

def corpus():
    records={}
    fields=('name','capital','region','subregion','population','languages','currencies','area','borders','ISO','timezones','nativeName','latlng','provinces')
    for name,data in sorted(CountryInfo().all().items()):
        records['earth:'+name]=jbytes({k:data[k] for k in fields if k in data})
    modules='json json.decoder json.encoder pathlib collections itertools functools decimal fractions datetime statistics random re math typing enum dataclasses heapq bisect csv argparse logging hashlib secrets urllib.parse http.client socket asyncio.tasks concurrent.futures.thread contextlib inspect ast textwrap shutil tempfile zipfile tarfile gzip bz2 lzma pickle base64 struct io string unittest.case'.split()
    for mod in modules:
        spec=importlib.util.find_spec(mod)
        if not spec or not spec.origin or not spec.origin.endswith('.py'): continue
        tree=ast.parse(Path(spec.origin).read_text(encoding='utf-8'))
        def visit(node,name):
            doc=ast.get_docstring(node)
            if doc: records['python:'+name]=doc.encode()
            for child in getattr(node,'body',[]):
                if isinstance(child,(ast.FunctionDef,ast.AsyncFunctionDef,ast.ClassDef)) and not child.name.startswith('_'):
                    visit(child,name+'.'+child.name)
        visit(tree,mod)
    return dict(sorted(records.items()))

# One global periodic curve: for integer slot k, F(k+u) = A*sin(2*pi*u + pi*q[k]/2).
# q[k] in 0..3 stores two bits. k is modulo total slots. No PCM is stored.
# Four coefficients are packed per byte. The archive stores exactly those bytes plus index.
LUT=np.array([[0,1,0,-1],[1,0,-1,0],[0,-1,0,1],[-1,0,1,0]],dtype=np.int8)
SHIFTS=np.array([6,4,2,0],dtype=np.uint8)

def wave_samples(data,amp=AMP):
    packed=np.frombuffer(data,dtype=np.uint8)
    q=((packed[:,None] >> SHIFTS)&3).reshape(-1)
    return LUT[q].astype(np.float64)*amp

def wave_decode(samples):
    # Correlation with the four orthogonal/opposite phase templates.
    # Scores at u=0,1/4,1/2,3/4; ties (e.g. quantized zero) lose information.
    i=samples[:,0]-samples[:,2]; q=samples[:,1]-samples[:,3]
    phases=np.argmax(np.stack([q,i,-q,-i],axis=1),axis=1).astype(np.uint8)
    return np.bitwise_or.reduce(phases.reshape(-1,4)<<SHIFTS,axis=1).tobytes()

def build(records,group):
    payload=bytearray(); idx={}; blocks=[]
    keys=list(records)
    for prefix in ('earth:','python:'):
        subset=[k for k in keys if k.startswith(prefix)]
        for start in range(0,len(subset),group):
            chunk=subset[start:start+group]; raw=bytearray()
            for k in chunk:
                v=records[k]; idx[k]=[len(blocks),len(raw),len(v)]; raw.extend(v)
            compressed=zlib.compress(raw,9)
            blocks.append([len(payload),len(compressed)]); payload.extend(compressed)
    meta=zlib.compress(jbytes({'index':idx,'blocks':blocks}),9)
    return HEADER.pack(MAGIC,len(meta))+meta+payload

class Curve:
    def __init__(self,blob):
        magic,n=HEADER.unpack_from(blob); assert magic==MAGIC
        m=json.loads(zlib.decompress(blob[HEADER.size:HEADER.size+n]))
        self.index=m['index'];self.blocks=m['blocks'];self.payload=memoryview(blob)[HEADER.size+n:]
        self.overhead=HEADER.size+n
    def get(self,key,via_wave=True,amp=AMP):
        block,off,n=self.index[key]; p,l=self.blocks[block]
        packed=self.payload[p:p+l]
        if via_wave: packed=wave_decode(wave_samples(packed,amp))
        return zlib.decompress(packed)[off:off+n]
    def select_stats(self,key):
        b,_,n=self.index[key];p,l=self.blocks[b]
        return {'record_bytes':n,'coefficient_bytes_read':l,'curve_slots_read':l*4,'fraction_curve_pct':100*l/len(self.payload),'offset_bytes':p}

def med_us(fn,n=51):
    out=[]
    for _ in range(n):
        s=time.perf_counter_ns();fn();out.append((time.perf_counter_ns()-s)/1000)
    return round(statistics.median(out),3)

def main():
    records=corpus(); raw=jbytes({k:v.decode() for k,v in records.items()}); z=zlib.compress(raw,9)
    queries=['earth:latvia','earth:united kingdom','python:json.dumps','python:statistics.mean']
    variants=[]
    for group in [1,4,16,64]:
        blob=build(records,group); c=Curve(blob)
        exact=sum(c.get(k)==v for k,v in records.items()); assert exact==len(records)
        variants.append({'group':group,'archive_bytes':len(blob),'index_header_bytes':c.overhead,'coeff_bytes':len(c.payload),'records_exact':exact,'queries':{k:c.select_stats(k) for k in queries if k in records}})
    # Select 16 records per block as an explicit size/access compromise.
    group=16; blob=build(records,group); path=ROOT/'neuro_x_global_curve.nxc';path.write_bytes(blob)
    c=Curve(path.read_bytes())
    restored=jbytes({k:c.get(k).decode() for k in c.index})
    assert restored==raw
    all_coeff=bytes(c.payload)
    assert wave_decode(wave_samples(all_coeff))==all_coeff
    amplitude=[]
    probe=all_coeff[:10000]
    for a in [1,1e-6,1e-12,1e-30,1e-100,1e-200]:
        got=wave_decode(wave_samples(probe,a)); amplitude.append({'amplitude':a,'bytes_exact':sum(x==y for x,y in zip(probe,got)),'tested_bytes':len(probe)})
    # Fixed absolute measurement noise, same normalized samples and same RNG draws.
    rng=np.random.default_rng(42); base_noise=rng.normal(0,1e-9,(len(probe)*4,4)); noise=[]
    expected=np.unpackbits(np.frombuffer(probe,dtype=np.uint8))
    for a in [1e-6,1e-8,1e-9,1e-10,1e-12]:
        got=wave_decode(wave_samples(probe,a)+base_noise)
        bits=np.unpackbits(np.frombuffer(got,dtype=np.uint8)); err=int(np.count_nonzero(bits!=expected))
        noise.append({'amplitude':a,'absolute_noise_std':1e-9,'bit_errors':err,'bits':len(expected)})
    times={}
    for k in queries:
        if k in records:
            times[k]={**c.select_stats(k),'wave_us':med_us(lambda:c.get(k)),'direct_us':med_us(lambda:c.get(k,False))}
    # Exactly 100 physical QPSK slots, four possible states per slot.
    example=all_coeff[:25]; assert wave_decode(wave_samples(example))==example
    # Emulated 100-slot code retains only 25 bytes, not the remainder of the archive.
    report={'earth_records':sum(k.startswith('earth:') for k in records),'python_records':sum(k.startswith('python:') for k in records),'records':len(records),'raw_json_bytes':len(raw),'whole_zlib_bytes':len(z),'variants':variants,'chosen_group':group,'archive_bytes':len(blob),'coeff_bytes':len(c.payload),'index_header_bytes':c.overhead,'curve_slots':len(c.payload)*4,'pcm_float64_bytes':len(c.payload)*4*4*8,'amplitude':AMP,'archive_sha256':hashlib.sha256(blob).hexdigest(),'original_sha256':hashlib.sha256(raw).hexdigest(),'restored_sha256':hashlib.sha256(restored).hexdigest(),'queries':times,'amplitude_test':amplitude,'noise_test':noise,'hundred_slots_payload_bits':200,'hundred_slots_payload_bytes':25,'decoder_and_test_source_bytes':Path(__file__).stat().st_size}
    (ROOT/'neuro_x_global_curve_results.json').write_text(json.dumps(report,ensure_ascii=False,indent=2))
    print(json.dumps(report,indent=2))
if __name__=='__main__': main()
