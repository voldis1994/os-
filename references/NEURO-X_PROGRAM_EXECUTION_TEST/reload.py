from pathlib import Path
import subprocess,sys
from planner import Planner,load
from test import tasks
R=Path(__file__).resolve().parent
raw=(R/'NX_MEMORY_PROGRAMMING.nxm').read_bytes();base,records,programs=load(raw)
assert base==(R/'v8/NX_MEMORY_V8.nxm').read_bytes()
p=Planner(records=records)
for name,g,i in tasks():assert p.build(g,i)==programs.get(name)
bad=bytearray(raw);bad[-1]^=1
try:load(bad)
except ValueError:pass
else:raise AssertionError('corruption')
print('OFFLINE REPLAN 8/8; V8 byte exact; corruption detected')
print(subprocess.check_output([sys.executable,str(R/'v8/test_v8.py'),'--reload'],text=True).strip())
