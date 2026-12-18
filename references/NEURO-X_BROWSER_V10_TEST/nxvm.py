"""NX bytecode executor: fixed host capabilities, no eval of fetched code."""
import struct, sys, hashlib, zlib, io, contextlib
from pathlib import Path
from collections import Counter
# Generic host adapters. The catalog, not the planner, supplies their typed signatures.
# No complete task program is stored here.
def file(p):
    if not isinstance(p,str) or not p or Path(p).name!=p or p in {'.','..'}: raise ValueError('local basename only')
    q=Path(p)
    if q.is_symlink(): raise ValueError('symlink')
    return q

def wt(p,s): return file(p).write_text(s,encoding='utf-8')
def wb(p,b): return file(p).write_bytes(b)
OPS={
'print_text':print,'range1':lambda n:range(1,n+1),'squares':lambda xs:[x*x for x in xs],
'sum_squares':sum,'print_num':print,'read_text':lambda p:file(p).read_text(encoding='utf-8'),
'split_lines':str.splitlines,'parse_ints':lambda xs:list(map(int,xs)),
'positive':lambda xs:list(filter(lambda x:x>0,xs)),'sort_positive':sorted,
'format_numbers':lambda xs:'\n'.join(map(str,xs))+('\n' if xs else ''),'write_sorted':wt,
'lower':str.lower,'split_words':str.split,'count_words':Counter,
'rank_counts':lambda c:sorted(c.items(),key=lambda kv:(-kv[1],kv[0])),
'format_counts':lambda pairs:'\n'.join(f'{w}\t{n}' for w,n in pairs)+('\n' if pairs else ''),
'write_report':wt,'read_bytes':lambda p:file(p).read_bytes(),'compress':zlib.compress,
'write_compressed':wb,'decompress':zlib.decompress,'write_restored':wb,
'sha256':lambda b:hashlib.sha256(b).hexdigest(),'write_digest':wt}
# NXB1: header + count; opcode 0 = UTF-8 input key, opcode 1 = named call + arity.
def pack(instructions):
    b=bytearray(b'NXB1'+struct.pack('<H',len(instructions)))
    for op,name,n in instructions:
        s=name.encode(); b+=struct.pack('<BBB',op,len(s),n)+s
    return bytes(b)
def unpack(b):
    if b[:4]!=b'NXB1':raise ValueError('magic')
    count,=struct.unpack_from('<H',b,4);i=6;out=[]
    for _ in range(count):
        op,l,n=struct.unpack_from('<BBB',b,i);i+=3;name=b[i:i+l].decode();i+=l
        if op not in (0,1) or (op==0 and n!=0):raise ValueError('opcode')
        out.append((op,name,n))
    if i!=len(b):raise ValueError('length')
    return out

def run(code,inputs):
    stack=[]
    for op,name,n in unpack(code):
        if op==0:stack.append(inputs[name])
        else:
            if n>len(stack) or name not in OPS:raise ValueError('bad call')
            args=stack[-n:] if n else []
            if n:del stack[-n:]
            stack.append(OPS[name](*args))
    if len(stack)!=1:raise ValueError('stack')
    return stack[0]

def cli():
    import ast
    code=Path(sys.argv[1]).read_bytes(); args={}
    for a in sys.argv[2:]:
        k,v=a.split('=',1);args[k]=ast.literal_eval(v)
    run(code,args)
if __name__=='__main__':cli()
