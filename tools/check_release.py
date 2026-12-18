"""python3 check_release.py RELEASE.zip TESTED.img SOURCE_COMMIT EXPECTED_ZIP_SHA256"""
from pathlib import Path
import hashlib,zipfile,sys,re
def require(ok,msg):
    if not ok:raise SystemExit('FAIL '+msg)
def digest(stream):
    return hashlib.file_digest(stream,'sha256').hexdigest()
z,img,commit,expected=sys.argv[1:]
require(re.fullmatch('[0-9a-f]{40}',commit),'full source SHA')
with open(z,'rb') as f:require(digest(f)==expected,'ZIP SHA256')
with open(img,'rb') as f:wanted=digest(f)
with zipfile.ZipFile(z) as a:
    names=a.namelist()
    require(len(set(n.casefold() for n in names))==len(names),'duplicate names')
    require(all('..' not in n.split('/') and not n.startswith('/') and ':' not in n and chr(92) not in n for n in names),'unsafe paths')
    require(a.testzip() is None,'CRC')
    name='NEURO-X_GENESIS_INSTALL.img'
    require([n for n in names if n.lower().endswith('.img')]==[name],'one root IMG')
    for n in ['BUILD_INFO.txt','SHA256SUMS.txt','TEST_REPORT_LV.md','KNOWN_ISSUES_LV.md','HARDWARE_REPORT.txt','START_HERE_LV.txt','logs/summary.txt']:
        require(n in names and a.getinfo(n).file_size>0,n)
    with a.open(name) as f:actual=digest(f)
    print('ZIP_IMG',actual,'TESTED_IMG',wanted)
    require(actual==wanted,'packaged IMG differs from tested IMG')
    info=dict(line.split('=',1) for line in a.read('BUILD_INFO.txt').decode().splitlines() if '=' in line)
    require(info.get('git_sha')==commit,'source SHA')
    require(info.get('img_sha256')==actual and info.get('img_bytes')==str(Path(img).stat().st_size),'build info')
    rows=[l.split() for l in a.read('SHA256SUMS.txt').decode().splitlines()]
    require([r for r in rows if r and r[-1].lstrip('*')==name]==[[actual,name]],'IMG checksum row')
    print('PASS archive identity only. VM and hardware tests separate.')
