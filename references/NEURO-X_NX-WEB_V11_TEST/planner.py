"""Goal-driven composition. Catalog initially unknown, fetched by output type."""
import urllib.request,urllib.parse,hashlib,struct,itertools
from pathlib import Path
from nxvm import pack,OPS
SOURCES={'functions':'https://docs.python.org/3/library/functions.html','pathlib':'https://docs.python.org/3/library/pathlib.html','stdtypes':'https://docs.python.org/3/library/stdtypes.html','collections':'https://docs.python.org/3/library/collections.html','zlib':'https://docs.python.org/3/library/zlib.html','hashlib':'https://docs.python.org/3/library/hashlib.html'}
class Planner:
    def __init__(self,url=None,records=()):
        self.url=url;self.records=list(records);self.queried=set();self.trace=[]
    def discover(self,goal):
        if goal not in self.queried and self.url:
            self.queried.add(goal)
            url=self.url+'?'+urllib.parse.urlencode({'q':goal})
            with urllib.request.urlopen(url,timeout=3) as r: text=r.read().decode()
            rows=[x.split('\t') for x in text.splitlines() if x]
            for row in rows:
                if len(row)!=5 or row[0] not in OPS or row[4] not in SOURCES or row[2]!=goal:continue
                if row not in self.records:self.records.append(row)
            self.trace.append((goal,len(rows),','.join(row[0] for row in rows)))
        return [r for r in self.records if r[2]==goal]
    def candidates(self,goal,inputs,seen=()):
        if goal in inputs:yield [(0,goal,0)]
        if goal in seen:return
        for name,req,out,_,_ in self.discover(goal):
            types=req.split(',') if req else []
            plans=[list(self.candidates(t,inputs,seen+(goal,))) for t in types]
            for parts in itertools.product(*plans):yield sum(parts,[])+[(1,name,len(types))]
    def build(self,goal,inputs):
        candidates=list(self.candidates(goal,inputs));
        if not candidates:return None
        return pack(min(candidates,key=lambda c:(len(c),c)))
# Store old V8 block exactly, acquired operation records and reusable NX bytecode.
def save(base,records,programs):
    p=bytearray(struct.pack('<H',len(records)))
    for row in records:
        s='\t'.join(row).encode();p+=struct.pack('<H',len(s))+s
    p+=struct.pack('<H',len(programs))
    for name,code in sorted(programs.items()):
        s=name.encode();p+=struct.pack('<BH',len(s),len(code))+s+code
    return struct.pack('<4sII32s',b'NXP9',len(base),len(p),hashlib.sha256(base+p).digest())+base+p

def load(raw):
    h=struct.Struct('<4sII32s');m,b,n,d=h.unpack_from(raw);data=raw[h.size:]
    if m!=b'NXP9' or len(data)!=b+n or hashlib.sha256(data).digest()!=d:raise ValueError('corrupt memory')
    p=data[b:];i=2;records=[];count,=struct.unpack_from('<H',p)
    for _ in range(count):
        l,=struct.unpack_from('<H',p,i);i+=2;records.append(p[i:i+l].decode().split('\t'));i+=l
    count,=struct.unpack_from('<H',p,i);i+=2;programs={}
    for _ in range(count):
        k,l=struct.unpack_from('<BH',p,i);i+=3;name=p[i:i+k].decode();i+=k;programs[name]=p[i:i+l];i+=l
    if i!=len(p):raise ValueError('length')
    return data[:b],records,programs
