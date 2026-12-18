import os, time, hashlib, json
import numpy as np
import lz4.frame

N = 1_000_000_000
CHUNK = 4_000_000
pattern = b'NX-CORE!'
# 100 logical bits = 4-bit format + 32-bit byte count + 64-bit motif.
value = (1 << 96) | (N << 64) | int.from_bytes(pattern, 'big')
bits = np.array([int(c) for c in f'{value:0100b}'], dtype=np.int64)
packed = value.to_bytes(13, 'big')

def descriptor_decode(v):
    assert v >> 96 == 1
    return (v >> 64) & 0xffffffff, (v & ((1 << 64) - 1)).to_bytes(8, 'big')

def stream_test(random_data=False):
    compressor = lz4.frame.LZ4FrameCompressor()
    decompressor = lz4.frame.LZ4FrameDecompressor()
    h1, h2, h3 = hashlib.sha256(), hashlib.sha256(), hashlib.sha256()
    start = time.perf_counter()
    header = compressor.begin()
    size = len(header)
    h2.update(decompressor.decompress(header))
    n, p = descriptor_decode(int.from_bytes(packed, 'big'))
    assert n == N
    for i in range(0, N, CHUNK):
        count = min(CHUNK, N-i)
        block = os.urandom(count) if random_data else pattern * (count//8)
        h1.update(block)
        c = compressor.compress(block)
        size += len(c)
        h2.update(decompressor.decompress(c))
        if not random_data:
            reconstructed = p * (count//8)
            assert reconstructed == block
            h3.update(reconstructed)
    tail = compressor.flush()
    size += len(tail)
    h2.update(decompressor.decompress(tail))
    assert decompressor.eof and h1.digest() == h2.digest()
    if not random_data: assert h1.digest() == h3.digest()
    return dict(original_bytes=N,lz4_bytes=size,lz4_sha256_match=True,descriptor_sha256_match=None if random_data else True,sha256=h1.hexdigest(),elapsed_seconds=round(time.perf_counter()-start,3))

# One time slot, two orthogonal frequencies, independent binary data per carrier.
# B is the 100-bit descriptor; A is another independent 100-bit stream.
# Integer PCM: 32 samples per slot, 16 bits per sample.
rng = np.random.default_rng(42)
a = rng.integers(0,2,100,dtype=np.int64)
t = np.arange(32)
ca = np.sin(2*np.pi*2*t/32)
cb = np.sin(2*np.pi*5*t/32)
wave = np.rint(8000*((2*a-1)[:,None]*ca + (2*bits-1)[:,None]*cb)).astype(np.int16)
start=time.perf_counter()
read_b = ((wave.astype(np.float64) @ cb) > 0).astype(np.int64)
read_a = ((wave.astype(np.float64) @ ca) > 0).astype(np.int64)
assert np.array_equal(read_b,bits) and np.array_equal(read_a,a)
recovered = int(''.join(map(str,read_b)),2)
assert recovered == value
wave_result=dict(slots=100,samples_per_slot=32,pcm_bytes=wave.nbytes,logical_bits_A=100,logical_bits_B=100,errors_A=int(np.count_nonzero(read_a!=a)),errors_B=int(np.count_nonzero(read_b!=bits)),descriptor_recovered=True,selective_read_B=True,decode_both_ms=round((time.perf_counter()-start)*1000,3))
print('WAVE',json.dumps(wave_result),flush=True)
print('STRUCTURED',json.dumps(stream_test()),flush=True)
print('RANDOM',json.dumps(stream_test(True)),flush=True)
print('DESCRIPTOR',json.dumps(dict(logical_bits=100,stored_bytes=len(packed),hex=packed.hex())),flush=True)
