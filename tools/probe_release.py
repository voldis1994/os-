"""QEMU regression probes. Only private temporary RAW files are used as targets."""
import tempfile, sys, time, hashlib, subprocess, pathlib, struct, zlib, uuid, os
from pathlib import Path
img=Path(sys.argv[1]).resolve(strict=True)
assert img.is_file() and img.stat().st_size>=512
logs=Path('logs');logs.mkdir(exist_ok=True)
N=524288
def gpt(f):
 m=bytearray(512);m[450]=238;m[510:]=b'\x55\xaa'
 struct.pack_into('<II',m,454,1,N-1);f.write(m)
 guid=uuid.uuid4().bytes_le
 for i,j,e in [(1,N-1,2),(N-1,1,N-33)]:
  b=bytearray(512)
  struct.pack_into('<8sIIIIQQQQ16sQIII',b,0,b'EFI PART',65536,92,0,0,i,j,34,N-34,guid,e,128,128,zlib.crc32(bytes(16384)))
  struct.pack_into('<I',b,16,zlib.crc32(b[:92]))
  f.seek(512*i);f.write(b)
def sha(p):
 with p.open('rb') as f:return hashlib.file_digest(f,'sha256').hexdigest()
def probe(name,cmds,usb=False):
 with tempfile.TemporaryDirectory() as tmp:
  target=Path(tmp)/'target.raw'
  with target.open('xb') as f:
   f.truncate(N*512)
   if name.startswith('gpt'):gpt(f)
  before=sha(target)
  args=['qemu-system-x86_64','-machine','pc','-cpu','qemu64','-m','512M','-nic','none','-serial','stdio','-display','none','-no-reboot','-no-shutdown','-monitor','none']
  if os.getenv('NX_BIOS'):args+=['-L',os.environ['NX_BIOS'],'-L',os.environ['NX_ROMS']]
  if usb:args+=['-drive',f'if=none,id=u,file={img},format=raw,snapshot=on','-device','piix3-usb-uhci,id=c','-device','usb-storage,drive=u,bootindex=1']
  else:args+=['-drive',f'file={img},format=raw,if=ide,index=0,snapshot=on']
  args+=['-drive',f'file={target},format=raw,if=ide,index={0 if usb else 1}']
  log=logs/(name+'.log')
  with log.open('wb') as out:
   p=subprocess.Popen(args,stdin=subprocess.PIPE,stdout=out,stderr=out)
   try:
    for _ in range(300):
     if b'K12 boot healthy' in log.read_bytes():break
     time.sleep(.1)
    else:raise RuntimeError(log.read_text())
    for cmd in cmds:
     time.sleep(.45)
     for c in (cmd+'\r').encode():p.stdin.write(bytes([c]));p.stdin.flush();time.sleep(.025)
    time.sleep(2)
   finally:p.terminate();p.wait()
  after=sha(target)
  with target.open('rb') as f:
   def at(i,n=4):f.seek(i*512);return f.read(n)
   print(name,'unchanged=',before==after,'mbr=',at(0,444)[440:],'GPT=',at(1,8),at(N-1,8),'facts=',at(4096),at(4104),'MNXN=',at(2048),flush=True)
  return before==after
print('IMG',sha(img),flush=True)
checks=[probe('live',['!learn oak is a type of tree'],True),probe('cancel',['!install 1','cancel','erase 1']),probe('gpt_cancel',['!install-gpt 1','cancel','erase-gpt 1'])]
probe('gpt_install',['!install-gpt 1','erase-gpt 1'])
assert all(checks) and 'install: COMPLETE' in (logs/'gpt_install.log').read_text()
