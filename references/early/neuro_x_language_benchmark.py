"""Four memory encodings, same byte payload. Digital simulation, not electrical measurement.
Run: python neuro_x_language_benchmark.py (numpy; countryinfo optional).
Fixed 64 nodes, each with equal byte capacity, zero padding at end. No external model.
"""
import os
os.environ['OPENBLAS_NUM_THREADS']='1'
os.environ['OMP_NUM_THREADS']='1'
import ast, importlib.util, json, pathlib, platform, time, statistics, hashlib, zlib
import numpy as np
OUT=pathlib.Path(__file__).resolve().parent
N=64; S=256; SEED=20261217
powers3=3**np.arange(6); packpowers=3**np.arange(5)
trit_lut=(np.arange(256)[:,None]//powers3)%3
unpack_lut=(np.arange(243)[:,None]//packpowers)%3
carrier=np.arange(1,N+1); phase=np.exp(2j*np.pi*np.arange(16)/16)
# DFT convention: each real waveform frame carries 64 complex coefficients.

def corpus():
    records={}
    modules='json pathlib collections itertools functools decimal fractions datetime statistics random re math typing enum dataclasses heapq bisect csv argparse logging hashlib secrets urllib.parse http.client socket asyncio.tasks concurrent.futures.thread contextlib inspect ast textwrap shutil tempfile zipfile tarfile gzip bz2 lzma pickle base64 struct io string unittest.case'.split()
    for mod in modules:
        spec=importlib.util.find_spec(mod)
        if not spec or not spec.origin or not spec.origin.endswith('.py'): continue
        tree=ast.parse(pathlib.Path(spec.origin).read_text(encoding='utf-8'))
        def visit(node,name):
            doc=ast.get_docstring(node)
            if doc: records['python:'+name]=doc
            for c in getattr(node,'body',[]):
                if isinstance(c,(ast.FunctionDef,ast.AsyncFunctionDef,ast.ClassDef)) and not c.name.startswith('_'): visit(c,name+'.'+c.name)
        visit(tree,mod)
    try:
        from countryinfo import CountryInfo
        fields='name capital region subregion population languages currencies area borders ISO timezones nativeName latlng provinces'.split()
        for name,d in sorted(CountryInfo().all().items()): records['earth:'+name]={k:d[k] for k in fields if k in d}
    except ImportError: pass
    return json.dumps(records,ensure_ascii=False,sort_keys=True,separators=(',',':')).encode(),len(records)

def tern_encode(x):
    n,w=x.shape; d=trit_lut[x].reshape(n,w*6); pad=(-w*6)%5
    d=np.pad(d,((0,0),(0,pad)))
    return (d.reshape(n,-1,5)@packpowers).astype(np.uint8)
def tern_decode(v,w):
    d=unpack_lut[v].reshape(len(v),-1)[:,:w*6].reshape(len(v),w,6)
    return (d@powers3).astype(np.uint8)
def hex_encode(x): return (((x>>4)<<4)|(x&15)).astype(np.uint8)
def hex_decode(x): return (((x>>4)<<4)|(x&15)).astype(np.uint8)
def coeff(x): return (1+(x>>4))*phase[x&15]
def uncoeff(c):
    a=np.clip(np.rint(np.abs(c)),1,16).astype(np.uint8)-1
    p=np.rint(np.angle(c)*16/(2*np.pi)).astype(np.int64)%16
    return ((a<<4)|p).astype(np.uint8)
def wave_encode(x):
    f=np.zeros((x.shape[1],S//2+1),np.complex128); f[:,carrier]=coeff(x).T
    return np.fft.irfft(f,n=S,axis=1).astype(np.float32)
def wave_decode(w): return uncoeff(np.fft.rfft(w,axis=1)[:,carrier]).T

def median(fn,n=11):
    times=[]
    for _ in range(n):
        t=time.perf_counter_ns(); fn(); times.append((time.perf_counter_ns()-t)/1e6)
    return statistics.median(times)

def noise_test(x,rng):
    # All schemes are ideal symbols, decoded after independent AWGN per coordinate.
    # SNR = average symbol energy / average noise energy; no coding, no equal bandwidth claim.
    v=x.ravel()[:65536]; binary=np.unpackbits(v); tri=trit_lut[v].reshape(-1); hx=np.stack([v>>4,v&15],axis=-1).reshape(-1); c=coeff(v)
    channels=[('binary',binary.astype(float)*2-1,binary,lambda y:(y>=0).astype(np.uint8)),('ternary',tri.astype(float)-1,tri,lambda y:np.clip(np.rint(y)+1,0,2).astype(np.uint8)),('hex16',hx.astype(float)-7.5,hx,lambda y:np.clip(np.rint(y+7.5),0,15).astype(np.uint8)),('wave256',c,v,uncoeff)]
    rows=[]
    for db in [40,30,20,10,0]:
        row={'snr_db':db}
        for name,symbols,ref,decode in channels:
            power=np.mean(abs(symbols)**2); sd=np.sqrt(power/10**(db/10)/(2 if np.iscomplexobj(symbols) else 1))
            noise=rng.normal(0,sd,symbols.shape)
            if np.iscomplexobj(symbols): noise=noise+1j*rng.normal(0,sd,symbols.shape)
            got=decode(symbols+noise); err=int(np.count_nonzero(got!=ref))
            if name=='binary': byte_bad=np.any((got!=ref).reshape(-1,8),axis=1)
            elif name=='ternary': byte_bad=np.any((got!=ref).reshape(-1,6),axis=1)
            elif name=='hex16': byte_bad=np.any((got!=ref).reshape(-1,2),axis=1)
            else: byte_bad=got!=ref
            row[name]={'symbol_errors':err,'symbols':len(ref),'byte_accuracy_pct':100*(1-np.mean(byte_bad))}
        rows.append(row)
    return rows

def isolation(x,rng):
    ref=x.copy(); binary=x.copy(); hx=hex_encode(x); tr=tern_encode(x); wave=wave_encode(x); w=x.shape[1]
    lookup=np.exp(2j*np.pi*carrier[:,None]*np.arange(S)[None,:]/S)
    errors={k:{'target_byte_errors':0,'other_byte_errors':0} for k in ['binary','ternary','hex16','wave256']}
    for i in range(10000):
        node=17 if i<5000 else int(rng.integers(N)); j=int(rng.integers(w)); new=int(rng.integers(256)); old=int(ref[node,j]); ref[node,j]=new
        binary[node,j]=new; hx[node,j]=new
        # rewrite only the selected ternary node, no other node touched
        tr[node:node+1]=tern_encode(ref[node:node+1])
        # change only target carrier in the existing shared waveform (not resynthesis from reference)
        delta=coeff(np.array(new,dtype=np.uint8))-coeff(np.array(old,dtype=np.uint8))
        wave[j]+=(2/S*np.real(delta*lookup[node])).astype(np.float32)
        # read every node at the modified time index, then full memory every 1000 writes.
        off=j*6; st=off//5; en=(off+6+4)//5
        trits=unpack_lut[tr[:,st:en]].reshape(N,-1)[:,off%5:off%5+6]
        allcols={'binary':binary[:,j],'hex16':hex_decode(hx[:,j]),'ternary':(trits@powers3).astype(np.uint8),'wave256':wave_decode(wave[j:j+1])[:,0]}
        for name,v in allcols.items():
            bad=v!=ref[:,j]; errors[name]['target_byte_errors']+=int(bad[node]); bad[node]=False; errors[name]['other_byte_errors']+=int(bad.sum())
        if (i+1)%1000==0:
            assert np.array_equal(binary,ref) and np.array_equal(hex_decode(hx),ref) and np.array_equal(tern_decode(tr,w),ref) and np.array_equal(wave_decode(wave),ref),f'full verification failed at {i+1}'
    return {'writes':10000,'same_node_writes':5000,'other_node_byte_checks_per_scheme':10000*63,'full_memory_checks_per_scheme':10,'errors':errors}

def run(raw,rng,iso=False):
    w=(len(raw)+N-1)//N; x=np.zeros(N*w,np.uint8); x[:len(raw)]=np.frombuffer(raw,np.uint8); x=x.reshape(N,w)
    schemes={'binary':(lambda:x.copy(),lambda a:a.copy()),'ternary':(lambda:tern_encode(x),lambda a:tern_decode(a,w)),'hex16':(lambda:hex_encode(x),hex_decode),'wave256':(lambda:wave_encode(x),wave_decode)}
    data={}; node=17; read_basis=np.exp(-2j*np.pi*(node+1)*np.arange(S)/S)
    for name,(enc,dec) in schemes.items():
        a=enc(); b=dec(a); restored=b.ravel()[:len(raw)].tobytes(); assert restored==raw and np.array_equal(b,x)
        if name=='wave256': read=lambda:uncoeff(a@read_basis)
        elif name=='ternary': read=lambda:tern_decode(a[node:node+1],w)[0]
        elif name=='hex16': read=lambda:hex_decode(a[node])
        else: read=lambda:a[node].copy()
        assert np.array_equal(read(),x[node]); packed=a.tobytes()
        data[name]={'stored_bytes':a.nbytes,'zlib_bytes':len(zlib.compress(packed,9)),'encode_ms':median(enc,5),'decode_ms':median(lambda:dec(a),5),'read_one_node_ms':median(read,21),'sha256_match':hashlib.sha256(restored).digest()==hashlib.sha256(raw).digest()}
    return {'payload_bytes':len(raw),'padded_bytes':x.nbytes,'node_bytes':w,'raw_zlib_bytes':len(zlib.compress(raw,9)),'schemes':data,'noise':noise_test(x,rng),'isolation':isolation(x,rng) if iso else None}

def main():
    start=time.perf_counter(); rng=np.random.default_rng(SEED); raw,count=corpus(); random=rng.integers(0,256,len(raw),dtype=np.uint8).tobytes()
    result={'platform':platform.platform(),'numpy':np.__version__,'records':count,'nodes':N,'wave_samples_per_frame':S,'seed':SEED,'knowledge':run(raw,rng,True),'random':run(random,rng),'elapsed_s':time.perf_counter()-start}
    (OUT/'neuro_x_language_results.json').write_text(json.dumps(result,indent=2)); print(json.dumps(result,indent=2))
if __name__=='__main__': main()
