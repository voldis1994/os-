"""NEURO-X: real local knowledge, two carriers, 100 slots, selective access.
Requires numpy and countryinfo. No network or LLM. Run with python file.py.
"""
import ast, hashlib, importlib.util, json, statistics, time, zlib
from pathlib import Path
import numpy as np
from countryinfo import CountryInfo

SLOTS=100; SAMPLES=32; AMP=8000
T=np.arange(SAMPLES)
C=np.array([np.sin(2*np.pi*k*T/SAMPLES) for k in (2,5)])

def jbytes(obj):
    return json.dumps(obj,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode()

def corpus():
    geo={}
    fields=('name','capital','region','subregion','population','languages','currencies','area','borders','ISO','timezones','nativeName','latlng','provinces')
    for name, data in sorted(CountryInfo().all().items()):
        geo['earth:'+name]=jbytes({k:data[k] for k in fields if k in data})
    modules='json json.decoder json.encoder pathlib collections itertools functools decimal fractions datetime statistics random re math typing enum dataclasses heapq bisect csv argparse logging hashlib secrets urllib.parse http.client socket asyncio.tasks concurrent.futures.thread contextlib inspect ast textwrap shutil tempfile zipfile tarfile gzip bz2 lzma pickle base64 struct io string unittest.case'.split()
    py={}; used=[]
    for mod in modules:
        spec=importlib.util.find_spec(mod)
        if not spec or not spec.origin or not spec.origin.endswith('.py'): continue
        tree=ast.parse(Path(spec.origin).read_text(encoding='utf-8'))
        used.append(mod)
        def visit(node,name):
            doc=ast.get_docstring(node)
            if doc: py['python:'+name]=doc.encode()
            for child in getattr(node,'body',[]):
                if isinstance(child,(ast.FunctionDef,ast.AsyncFunctionDef,ast.ClassDef)) and not child.name.startswith('_'):
                    visit(child,name+'.'+child.name)
        visit(tree,mod)
    return geo,py,used

def make_stream(records):
    out=bytearray(); idx={}
    for name,data in records.items():
        p=zlib.compress(data,9); idx[name]=(len(out),len(p),zlib.crc32(data)); out.extend(p)
    return bytes(out),idx

def bits(s): return np.unpackbits(np.frombuffer(s,dtype=np.uint8))

def synth(streams):
    n=max(len(s)*8 for s in streams); n=((n+SLOTS-1)//SLOTS)*SLOTS
    # Process in small chunks, exact integer PCM representation.
    a=[]
    for s in streams:
        b=np.zeros(n,dtype=np.int8); v=bits(s); b[:len(v)]=v; a.append(b)
    wave=np.empty((n,SAMPLES),dtype=np.int16)
    for start in range(0,n,50000):
        stop=min(n,start+50000)
        wave[start:stop]=np.rint(AMP*((2*a[0][start:stop]-1)[:,None]*C[0]+(2*a[1][start:stop]-1)[:,None]*C[1])).astype(np.int16)
    return wave

def descriptor(domain,off,length,crc):
    # 3 version bits + 1 domain bit + 32 offset + 32 length + 32 CRC = 100 bits.
    v=(1<<97)|(domain<<96)|(off<<64)|(length<<32)|crc
    return v.to_bytes(13,'big')

def decode_desc(d):
    v=int.from_bytes(d,'big'); assert v>>97==1
    return (v>>96)&1,(v>>64)&0xffffffff,(v>>32)&0xffffffff,v&0xffffffff

def read_wave(wave,d):
    domain,off,length,crc=decode_desc(d)
    start=off*8; end=(off+length)*8
    # Read only target time range, correlate only target frequency.
    raw=np.packbits((wave[start:end].astype(np.float64)@C[domain])>0).tobytes()
    data=zlib.decompress(raw); assert zlib.crc32(data)==crc
    return data

def med_ms(fn,n=21):
    t=[]
    for _ in range(n):
        a=time.perf_counter_ns(); fn(); t.append((time.perf_counter_ns()-a)/1e6)
    return round(statistics.median(t),5)

def main():
    geo,py,mods=corpus(); sets=[geo,py]; streams=[]; index={}
    for domain,records in enumerate(sets):
        stream,idx=make_stream(records);streams.append(stream)
        index.update({k:descriptor(domain,*v) for k,v in idx.items()})
    all_records=geo|py
    raw=jbytes({k:v.decode() for k,v in all_records.items()}); full_z=zlib.compress(raw,9)
    # Baselines are same records, including keys. Indexed baseline stores payloads and index.
    index_serial=jbytes({k:v.hex() for k,v in index.items()}); index_z=zlib.compress(index_serial,9)
    start=time.perf_counter(); wave=synth(streams); synth_s=time.perf_counter()-start
    # Independently decode both full channels in chunks and compare bitwise.
    errors=[]
    for domain,s in enumerate(streams):
        expected=bits(s); err=0
        for off in range(0,len(expected),50000):
            end=min(off+50000,len(expected)); got=(wave[off:end].astype(np.float64)@C[domain])>0
            err+=int(np.count_nonzero(got!=expected[off:end]))
        errors.append(err)
    for k,v in all_records.items(): assert read_wave(wave,index[k])==v
    queries=[]
    for k in ['earth:latvia','earth:united kingdom','python:json.dumps','python:pathlib.Path','python:statistics.mean']:
        if k not in index: continue
        d=index[k]; dom,off,n,crc=decode_desc(d); data=read_wave(wave,d)
        direct=lambda:zlib.decompress(streams[dom][off:off+n])
        queries.append(dict(key=k,original_bytes=len(data),compressed_bytes=n,descriptor_bits=100,descriptor_bytes=len(d),wave_read_bytes=n*8*SAMPLES*2,slots_read=n*8,full_wave_slots=len(wave),wave_ms=med_ms(lambda:read_wave(wave,d)),direct_ms=med_ms(direct),sha256_match=hashlib.sha256(data).digest()==hashlib.sha256(all_records[k]).digest()))
    # A/B stress: 100 actual payload slots from each channel, additive Gaussian noise.
    rng=np.random.default_rng(12345); n=10000; ref=wave[:n].astype(float)
    expected=[bits(s)[:n] for s in streams]; noise=[]
    for snr in [20,10,0,-5,-10]:
        noisy=ref+rng.normal(0,np.sqrt(np.mean(ref**2)/10**(snr/10)),ref.shape)
        noise.append(dict(snr_db=snr,errors=[int(np.count_nonzero((noisy@C[i]>0)!=expected[i])) for i in range(2)],bits_per_channel=n))
    report=dict(geo_records=len(geo),python_records=len(py),python_modules=mods,raw_json_bytes=len(raw),raw_payload_bytes=sum(map(len,all_records.values())),whole_zlib_bytes=len(full_z),indexed_payload_bytes=sum(map(len,streams)),compressed_index_bytes=len(index_z),indexed_total_bytes=sum(map(len,streams))+len(index_z),wave_pcm_bytes=wave.nbytes,wave_plus_index_bytes=wave.nbytes+len(index_z),slots_per_frame=SLOTS,frames=len(wave)//SLOTS,slots_total=len(wave),wave_build_seconds=round(synth_s,4),bit_errors=errors,real_payload_bits=[len(s)*8 for s in streams],records_exact=len(all_records),queries=queries,noise=noise)
    print(json.dumps(report,indent=2,ensure_ascii=False))
    Path(__file__).with_name('neuro_x_real_knowledge_results.json').write_text(json.dumps(report,indent=2,ensure_ascii=False))
if __name__=='__main__': main()
