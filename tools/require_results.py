"""Fail closed on partial reports. Run before granting FINAL. CI must pin the expected tests."""
import sys,json,hashlib,re
from pathlib import Path
REQUIRED="""build refs rust recovery live_blank live_existing live_no_boot live_clones cancel_keyboard cancel_serial gpt mbr io_faults usb_ahci ide cold_boot reinstall update_rollback facts journal heap enter network https wifi_driver browser learning correction holdout soak archive""".split()
def require(ok,s):
    if not ok:raise SystemExit('BLOCKED '+s)
def sha(path):
    with path.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
if sys.argv[1:]==['--list']:
    print('\n'.join(REQUIRED));sys.exit()
report,img,commit,run=sys.argv[1:]
p=Path(report).resolve(strict=True)
d=json.loads(p.read_text())
require(re.fullmatch('[a-f0-9]{40}',commit) and d['source_sha']==commit,'source')
require(run and d['run_id']==run,'run')
require(Path(img).stat().st_size>=512 and sha(Path(img))==d['img_sha256'],'IMG')
require(d['hardware'] in ['NOT_RUN','HARDWARE_VERIFIED'],'hardware')
required=set(REQUIRED)
if d['hardware']=='HARDWARE_VERIFIED':required.add('vaio')
seen=set()
for row in d['tests']:
    key=row['id']
    require(key not in seen and row['status']=='PASS',key)
    seen.add(key)
    log=(p.parent/row['log']).resolve(strict=True)
    require(log.is_relative_to(p.parent) and log.is_file() and log!=p and log.stat().st_size>0,key+' log')
    require(sha(log)==row['log_sha256'] and row['command'].strip(),key+' evidence')
require(required<=seen,'missing '+str(sorted(required-seen)))
print('PASS report completeness only')
