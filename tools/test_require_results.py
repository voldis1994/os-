from pathlib import Path
import tempfile,subprocess as sp,hashlib,json,sys
v=str(Path(__file__).with_name('require_results.py'))
keys=sp.check_output([sys.executable,v,'--list'],text=True).split()
with tempfile.TemporaryDirectory() as root:
 p=Path(root);(p/'log').write_bytes(b'test');(p/'img').write_bytes(bytes(512))
 sha=lambda f:hashlib.sha256((p/f).read_bytes()).hexdigest()
 d=dict(source_sha='a'*40,run_id='test',hardware='NOT_RUN',img_sha256=sha('img'),tests=[dict(id=k,status='PASS',log='log',log_sha256=sha('log'),command='synthetic') for k in keys])
 def check(ok):
  (p/'report').write_text(json.dumps(d))
  r=sp.run([sys.executable,v,p/'report',p/'img','a'*40,'test'],capture_output=True)
  assert (r.returncode==0)==ok,r
 check(True)
 for status in ['FAIL','SKIP','TIMEOUT']:
  d['tests'][0]['status']=status;check(False)
 d['tests'][0]['status']='PASS'
 d['hardware']='HARDWARE_VERIFIED';check(False);d['hardware']='NOT_RUN'
 (p/'log').write_bytes(b'changed');check(False);(p/'log').write_bytes(b'test')
 d['tests'].pop();check(False)
 print('7 synthetic validator cases OK')
