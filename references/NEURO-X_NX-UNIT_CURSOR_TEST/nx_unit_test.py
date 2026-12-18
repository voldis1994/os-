"""NX-UNIT: recursive character-pair grammar, pixel/tone/pulse views.
Run: python nx_unit_test.py [corpus.txt]. Requires numpy.
Digital signal model only, no hardware current measurements.
"""
import argparse, ast, hashlib, json, math, pathlib, platform, struct, sys, sysconfig, time, zlib
import numpy as np
ROOT=pathlib.Path(__file__).resolve().parent
HEADER=struct.Struct('<4sBHHII'); ENTRY=struct.Struct('<IIB')
BLOCK=4096; CAP=1024; STEPS=(0,16,32,64,128,256,384,512)
def digest(b): return hashlib.sha256(b).hexdigest()
def make_corpus():
    parts=[]
    try:
        from countryinfo import CountryInfo
        fields='name capital region subregion population languages currencies area borders ISO timezones nativeName latlng provinces'.split()
        for name,d in sorted(CountryInfo().all().items()):
            parts.append('earth:'+name+' '+json.dumps({k:d[k] for k in fields if k in d},ensure_ascii=False,sort_keys=True)+'\n')
    except ImportError: pass
    base=pathlib.Path(sysconfig.get_path('stdlib'))
    for p in sorted(base.rglob('*.py')):
        rel=p.relative_to(base)
        if any(x in ('site-packages','test','tests','__pycache__','ensurepip') for x in rel.parts): continue
        try: tree=ast.parse(p.read_text(encoding='utf-8'))
        except (UnicodeError,OSError,SyntaxError): continue
        for n in ast.walk(tree):
            if isinstance(n,(ast.Module,ast.ClassDef,ast.FunctionDef,ast.AsyncFunctionDef)):
                doc=ast.get_docstring(n)
                if doc: parts.append(f'python:{rel}:{getattr(n,"name","module")}\n{doc}\n')
    data=''.join(parts).encode('utf-8'); assert len(data)>=1_000_000
    raw=data[:1_000_000].decode('utf-8','ignore').encode('utf-8')
    return raw+b' '*(1_000_000-len(raw))
def pack_ids(ids,w):
    return np.packbits(((ids[:,None] >> np.arange(w-1,-1,-1))&1).astype(np.uint8).ravel()).tobytes()
def unpack_ids(data,n,w):
    return (np.unpackbits(np.frombuffer(data,dtype=np.uint8))[:n*w].reshape(n,w) @ (1<<np.arange(w-1,-1,-1))).astype(np.int32)
def encode(seq,alphabet,rules,mode,entropy):
    w=(len(alphabet)+len(rules)).bit_length(); ab=''.join(alphabet).encode('utf-8')
    chunks=np.split(seq,np.flatnonzero(seq==0)+1); chunks=[x[:-1] for x in chunks[:-1]]
    index=bytearray(); payload=bytearray()
    for x in chunks:
        packed=pack_ids(x,w); z=zlib.compress(packed,9) if entropy else packed
        flag=int(len(z)<len(packed)); data=z if flag else packed
        index.extend(ENTRY.pack(len(x),len(data),flag)); payload.extend(data)
    blob=HEADER.pack(b'NXU1',mode,len(alphabet),len(rules),len(ab),len(chunks))+ab+b''.join(struct.pack('<HH',*r) for r in rules)+index+payload
    return blob,dict(bits_per_id=w,overhead_bytes=len(blob)-len(payload),payload_bytes=len(payload),blocks=len(chunks),symbols=int(np.count_nonzero(seq)))
class Archive:
    def __init__(self,blob):
        self.blob=blob; magic,self.mode,n,r,alen,nb=HEADER.unpack_from(blob); assert magic==b'NXU1'; off=HEADER.size
        alphabet=blob[off:off+alen].decode('utf-8'); assert len(alphabet)==n;off+=alen
        self.exp=['']+list(alphabet)
        for _ in range(r):
            a,b=struct.unpack_from('<HH',blob,off);off+=4;self.exp.append(self.exp[a]+self.exp[b])
        self.w=(n+r).bit_length(); self.index=[]; pos=off+nb*ENTRY.size
        for _ in range(nb):
            count,size,flag=ENTRY.unpack_from(blob,off);off+=ENTRY.size;self.index.append((pos,count,size,flag));pos+=size
        assert pos==len(blob)
    def ids(self,k):
        p,n,s,f=self.index[k];d=self.blob[p:p+s];return unpack_ids(zlib.decompress(d) if f else d,n,self.w)
    def block(self,k): return ''.join(self.exp[i] for i in self.ids(k)).encode('utf-8' if self.mode==0 else 'latin-1')
    def restore(self): return b''.join(self.block(k) for k in range(len(self.index)))
def merge(seq,a,b,new):
    pos=np.flatnonzero((seq[:-1]==a)&(seq[1:]==b))
    if a==b and len(pos):
        starts=np.r_[True,np.diff(pos)!=1];base=np.maximum.accumulate(np.where(starts,np.arange(len(pos)),0));pos=pos[(np.arange(len(pos))-base)%2==0]
    keep=np.ones(len(seq),dtype=bool);keep[pos+1]=False;seq[pos]=new;return seq[keep]
def train(raw,mode=0,max_steps=512):
    start=time.perf_counter();text=raw.decode('utf-8' if mode==0 else 'latin-1');alphabet=sorted(set(text));lookup={c:i+1 for i,c in enumerate(alphabet)}
    chunks=[text[i:i+BLOCK] for i in range(0,len(text),BLOCK)]
    seq=np.fromiter((v for s in chunks for v in (*map(lookup.__getitem__,s),0)),dtype=np.int32)
    rules=[];results=[];best=None;best_size=10**20
    def snapshot():
        nonlocal best,best_size
        packed,info=encode(seq,alphabet,rules,mode,False);coded,meta=encode(seq,alphabet,rules,mode,True)
        assert Archive(packed).restore()==raw and Archive(coded).restore()==raw
        results.append(dict(merges=len(rules),**info,packed_total_bytes=len(packed),entropy_total_bytes=len(coded),entropy_payload_bytes=meta['payload_bytes'],sha256_match=True))
        for method,blob in [('packed',packed),('entropy',coded)]:
            if len(blob)<best_size:best_size=len(blob);best=(blob,len(rules),method)
    snapshot();max_steps=min(max_steps,CAP-1-len(alphabet))
    for k in range(1,max_steps+1):
        counts=np.bincount(seq[:-1]*CAP+seq[1:],minlength=CAP*CAP);counts[:CAP]=0;counts[::CAP]=0
        pair=int(counts.argmax());a,b=divmod(pair,CAP)
        if counts[pair]<2:break
        seq=merge(seq,a,b,len(alphabet)+len(rules)+1);rules.append((a,b))
        if k in STEPS or k==max_steps:snapshot()
    if results[-1]['merges']!=len(rules):snapshot()
    blob,k,method=best;a=Archive(blob);rng=np.random.default_rng(401);selected=rng.integers(0,len(chunks),1000);wrong=0;t=time.perf_counter()
    for i in selected:wrong+=a.block(int(i))!=chunks[int(i)].encode('utf-8' if mode==0 else 'latin-1')
    return blob,dict(original_bytes=len(raw),characters=len(text),alphabet_size=len(alphabet),sha256=digest(raw),stages=results,best_merges=k,best_method=method,best_bytes=len(blob),best_sha256_match=digest(a.restore())==digest(raw),zlib_bytes=len(zlib.compress(raw,9)),zlib_on_best_bytes=len(zlib.compress(blob,9)),selected_block_tests=len(selected),selected_block_errors=wrong,selected_block_mean_us=(time.perf_counter()-t)*1e6/len(selected),elapsed_s=time.perf_counter()-start)
# All three dimensions encode the SAME ID, not three independent payloads.
# Two halves: x[j]=pixel_DC+tone[j]+pulse[j], x[j+1024]=pixel_DC+tone[j]-pulse[j].
H=1024;PIX=.5;TONE=.2;PULSE=.7;J=np.arange(H)
def synth_modal(pixel,sound,impulse):
    pixel,sound,impulse=(np.asarray(v,dtype=np.int32) for v in (pixel,sound,impulse))
    dc=PIX*pixel[:,None]/1023
    tone=TONE*np.cos(2*np.pi*((sound[:,None]//32+1)*J/H+(sound[:,None]%32)/32))
    pulse=np.zeros_like(tone);pulse[np.arange(len(impulse)),impulse]=PULSE
    return np.concatenate([dc+tone+pulse,dc+tone-pulse],axis=1)
def synth(ids):return synth_modal(ids,ids,ids)
def decode(wave):
    a,b=wave[:,:H],wave[:,H:];common=(a+b)*.5;diff=(a-b)*.5
    px=np.rint(common.mean(axis=1)*1023/PIX).astype(int)
    fft=np.fft.rfft(common,axis=1);f=np.argmax(np.abs(fft[:,1:33]),axis=1)+1
    phase=np.rint(np.angle(fft[np.arange(len(f)),f])*32/(2*np.pi)).astype(int)%32
    return np.stack([px,(f-1)*32+phase,np.argmax(diff,axis=1)],axis=1)
def wave_tests(ids):
    rng=np.random.default_rng(20261217);test=np.tile(ids,math.ceil(10000/len(ids)))[:10000];rng.shuffle(test);errors=[]
    for sigma in (0,.0001,.001,.005,.02,.1):
        bad=np.zeros(3,dtype=int);bad_any=bad_vote=0
        for off in range(0,len(test),128):
            x=test[off:off+128];w=synth(x)
            if sigma:w+=rng.normal(0,sigma,w.shape)
            mismatch=decode(w)!=x[:,None];bad+=mismatch.sum(axis=0);bad_any+=int(mismatch.any(axis=1).sum());bad_vote+=int((mismatch.sum(axis=1)>=2).sum())
        errors.append(dict(noise_std=sigma,units=len(test),pixel_errors=int(bad[0]),sound_errors=int(bad[1]),pulse_errors=int(bad[2]),any_dimension_errors=bad_any,fewer_than_two_correct=bad_vote))
    ref=rng.choice(ids,64);wave=synth(ref);wrong_target=wrong_other=0
    for k in range(2000):
        j=17 if k<1000 else int(rng.integers(64));ref[j]=rng.choice(ids);wave[j]=synth(ref[j:j+1])[0]
        wrong=decode(wave)!=ref[:,None];wrong_target+=int(wrong[j].any());wrong[j]=False;wrong_other+=int(wrong.any(axis=1).sum())
    return dict(distinct_symbols_tested=len(ids),frame_samples=2*H,pcm_float32_bytes_per_unit=2*H*4,pcm_float64_bytes_per_unit=2*H*8,noise=errors,isolation=dict(writes=2000,same_slot_writes=1000,other_unit_checks=2000*63,target_errors=wrong_target,other_unit_errors=wrong_other),physical_measurement=False)
def extra_tests(a,raw):
    # Full archive: reconstruct text from decoded waveform IDs only, in streaming batches.
    h=hashlib.sha256();errors=0;count=0;t=time.perf_counter()
    for k in range(len(a.index)):
        ids=a.ids(k); parts=[]
        for off in range(0,len(ids),128):
            x=ids[off:off+128];got=decode(synth(x));errors+=int(np.count_nonzero(got!=x[:,None]));count+=len(x)
            parts.extend(a.exp[i] for i in got[:,1])
        h.update(''.join(parts).encode('utf-8'))
    elapsed=time.perf_counter()-t
    # Independent data in each dimension, then change one dimension in the same frame.
    rng=np.random.default_rng(2027);ref=rng.integers(0,1024,(10000,3));bad=0
    for off in range(0,len(ref),128):
        v=ref[off:off+128];bad+=int(np.count_nonzero(decode(synth_modal(*v.T))!=v))
    old=ref[:1].copy();target_errors=other_errors=0
    for k in range(2000):
        j=k%3;new=old.copy();new[0,j]=rng.integers(0,1024)
        got=decode(synth_modal(*new.T));e=got!=new;target_errors+=int(e[0,j]);e[0,j]=False;other_errors+=int(e.sum());old=new
    text=raw.decode('utf-8');blocks=[text[i:i+BLOCK].encode('utf-8') for i in range(0,len(text),BLOCK)]
    # comparable random access: independently compressed blocks + 4-byte lengths + count
    bz=4+sum(4+len(zlib.compress(b,9)) for b in blocks)
    return dict(full_wave_units=count,full_wave_dimension_errors=errors,full_wave_sha256_match=h.hexdigest()==digest(raw),full_wave_s=elapsed,independent_units=10000,independent_dimension_errors=bad,independent_dimension_update_tests=2000,target_dimension_errors=target_errors,other_dimension_errors=other_errors,independent_information_bits_per_unit=30,block_zlib_with_lengths_bytes=bz)
def main():
    p=argparse.ArgumentParser();p.add_argument('corpus',nargs='?',default=str(ROOT/'corpus.txt'));p.add_argument('--make-corpus',action='store_true');p.add_argument('--decode',type=pathlib.Path);args=p.parse_args()
    if args.decode:
        out=args.decode.with_suffix('.restored.txt');out.write_bytes(Archive(args.decode.read_bytes()).restore());print(out);return
    path=pathlib.Path(args.corpus)
    if args.make_corpus or not path.exists():path.write_bytes(make_corpus())
    raw=path.read_bytes();start=time.perf_counter();blob,stats=train(raw);(ROOT/'knowledge.nxu').write_bytes(blob)
    random=np.random.default_rng(90210).integers(0,256,size=len(raw),dtype=np.uint8).tobytes();_,control=train(random,1,128)
    a=Archive(blob);ids=np.unique(np.concatenate([a.ids(k) for k in range(len(a.index))]));w=wave_tests(ids)
    result=dict(platform=platform.platform(),python=sys.version,numpy=np.__version__,knowledge=stats,random_control=control,wave=w,extra=extra_tests(a,raw),elapsed_s=time.perf_counter()-start)
    (ROOT/'results.json').write_text(json.dumps(result,indent=2),encoding='utf-8');print(json.dumps(result,indent=2))
if __name__=='__main__':main()
