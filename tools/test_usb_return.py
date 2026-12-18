"""Python 3.11+, QEMU. Only use new temporary images. No physical disk arguments."""
import sys, subprocess, time, hashlib, tempfile, shutil, json, uuid
from pathlib import Path
image=Path(sys.argv[1]).resolve(strict=True)
if not image.is_file() or image.stat().st_size<512: raise ValueError('RAW IMG required')
out=Path(sys.argv[2])
out.mkdir(parents=True,exist_ok=False)
def sha(p):
    with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
errors=[]
def check(ok,msg):
    if not ok: errors.append(msg)
def boot(name,usb,cmds,drive):
    log=out/(name+'.log')
    args='qemu-system-x86_64 -machine pc -cpu qemu64 -m 512M -nic none -serial stdio -display none -no-reboot -no-shutdown -monitor none'.split()
    if usb:args+=['-drive',f'if=none,id=u,file={image},format=raw,snapshot=on','-device','piix3-usb-uhci,id=c','-device','usb-storage,drive=u,bootindex=1']
    args+=['-drive',f'if=none,id=hd,file={drive},format=raw','-device','ahci,id=a','-device','ide-hd,drive=hd,bus=a.0']
    def read():return log.read_text(errors='replace')
    def wait(s,n):
        for _ in range(n*10):
            if s in read():return
            if proc.poll()!=None:break
            time.sleep(.1)
        raise RuntimeError(name+' missing '+s)
    with log.open('xb') as f:
        proc=subprocess.Popen(args,stdin=subprocess.PIPE,stdout=f,stderr=f)
        try:
            wait('K12 boot healthy',45)
            for c in cmds:
                time.sleep(.5)
                for b in (c+'\r').encode():
                    proc.stdin.write(bytes([b]));proc.stdin.flush();time.sleep(.025)
                wait('CMD: '+c,10)
            if 'erase 0' in cmds:wait('install: COMPLETE target=0',90)
            time.sleep(1.5)
            check(proc.poll()==None,name+' guest exited')
        finally:
            if proc.poll()==None:proc.terminate()
            proc.wait(timeout=10)
    s=read()
    check(s.count('K12 boot healthy')==1 and 'PANIC' not in s,name+' boot/panic')
    check(('K10p persist LIVE' if usb else 'K10p persist INSTALLED') in s,name+' wrong boot mode')
    return s
report={'image_sha256':sha(image),'failures':errors}
try:
    with tempfile.TemporaryDirectory() as tmp:
        t=Path(tmp)/'target.raw'
        with t.open('xb') as f:f.truncate(256*1024*1024)
        boot('install',True,['!install 0','erase 0'],t)
        word='nx'+uuid.uuid4().hex[:10]
        report['word']=word
        msg=boot('internal',False,['!learn '+word+' is a type of tree'],t)
        check('NXM facts saved' in msg,'missing successful fact save')
        check('NXM facts loaded' in boot('reload',False,['!exp'],t),'missing fact reload')
        for stage in ('usb_again','no_boot_code'):
            d=Path(tmp)/(stage+'.raw')
            shutil.copyfile(t,d)
            if stage=='no_boot_code':
                with d.open('r+b') as f:
                    f.write(bytes(440)); f.seek(512); f.write(bytes(831*512))
            before=sha(d)
            msg=boot(stage,True,['!learn robin is a type of bird'],d)
            after=sha(d)
            report[stage]=[before,after]
            check(before==after,stage+' changed disk')
            check('NXM facts saved' not in msg and 'NXM facts loaded' not in msg,stage+' accessed persistent facts')
        boot('reinstall',True,['!install 0','erase 0'],t)
        msg=boot('recheck',False,['Is '+word+' a type of tree?'],t)
        with t.open('rb') as f:
            f.seek(4096*512)
            old=word.encode() in f.read(8192)
        check(not old,'old unique fact remains in NXMF slots')
        check('NXM facts loaded' not in msg,'old store loaded after clean install, verify semantic reset')
except Exception as exc:
    errors.append(repr(exc))
report['status']='FAIL' if errors else 'PASS'
s=json.dumps(report,indent=2)
(out/'result.json').write_text(s+'\n')
print(s)
sys.exit(1 if errors else 0)
