"""NX-WEB prototype. No remote AI/search API. All page content is untrusted data."""
import argparse, hashlib, re, struct, os, time
from pathlib import Path
from urllib.parse import urlsplit, urlunsplit, urlencode, urljoin
from dataclasses import dataclass
from browser import Browser, read_programs, Page
from nxvm import run
ROOT=Path(__file__).resolve().parent
BASE=ROOT/'NX_MEMORY_BROWSER.nxm'
HEADER=struct.Struct('<4sII32s')

def tokens(s): return set(re.findall(r'[^\W_]+',s.casefold()))
def clean(s): return ' '.join(s.split())
def canonical(u):
    p=urlsplit(u);return urlunsplit((p.scheme,p.netloc,p.path,p.query,''))
class Memory:
    def __init__(self, base, records=()):
        self.base=base;self.records=set(records);self.index={}
        for u,s in self.records:self._index(u,s)
    def _index(self,u,s):
        for t in tokens(s):self.index.setdefault(t,set()).add((u,s))
    def learn(self,page):
        n=0
        for line in (page.content if page.content else page.text).splitlines():
            for s in re.split(r'(?<=[.!?])\s+',line):
                s=clean(s)
                if len(s)<20 or len(s)>2000:continue
                record=(canonical(page.url),s)
                if record not in self.records:self.records.add(record);self._index(*record);n+=1
        return n
    def evidence(self,facet):
        ts=tokens(facet)
        return sorted(set.intersection(*(self.index.get(t,set()) for t in ts))) if ts else []
    def encode(self):
        payload=bytearray(struct.pack('<I',len(self.records)))
        for u,s in sorted(self.records):
            for x in (u,s):
                b=x.encode();payload+=struct.pack('<I',len(b))+b
        data=self.base+payload
        return HEADER.pack(b'NXW1',len(self.base),len(payload),hashlib.sha256(data).digest())+data
    def save(self,path):
        path=Path(path);tmp=path.with_suffix('.tmp');
        with tmp.open('wb') as f:f.write(self.encode());f.flush();os.fsync(f.fileno())
        os.replace(tmp,path)
    @classmethod
    def load(cls,path):
        raw=Path(path).read_bytes();m,b,n,d=HEADER.unpack_from(raw);data=raw[HEADER.size:]
        if m!=b'NXW1' or len(data)!=b+n or hashlib.sha256(data).digest()!=d:raise ValueError('Invalid NXW1 memory')
        pos=b;count,=struct.unpack_from('<I',data,pos);pos+=4;records=[]
        for _ in range(count):
            row=[]
            for __ in range(2):
                size,=struct.unpack_from('<I',data,pos);pos+=4;row.append(data[pos:pos+size].decode());pos+=size
            records.append(tuple(row))
        if pos!=len(data):raise ValueError('Invalid memory length')
        return cls(data[:b],records)

class TextDriver:
    def __init__(self,ui=False):
        self.b=Browser();self.p=read_programs();self.ui=None
        if ui:
            import tkinter as tk
            from gui import UI
            self.root=tk.Tk();self.ui=UI(self.root,self.b,self.p);self.root.update()
    def open(self,url):
        if self.ui:
            self.ui.url.set(url);i=self.ui.open();self.root.update()
        else:i=run(self.p['open'],{'browser':self.b,'address':url})
        return i,self.b.tabs[i]
    def close(self,i):
        if self.ui:
            self.ui.nb.select(self.ui.frames[i]);self.ui.close();self.root.update()
        else:run(self.p['close'],{'browser':self.b,'tab.id':i})
    def search(self,home,q):
        # Load the actual search homepage, then submit its public GET form (not an API).
        i,p=self.open(home)
        if p.stage!='OK':return i,p
        form=next((f for f in p.forms if f['method']=='get' and any(t in ('text','search') for _,t,_ in f['fields'])),None)
        if not form:return i,Page(p.url,'FORM_LIMIT',detail='No GET text/search form found')
        field=next(n for n,t,v in form['fields'] if t in ('text','search'))
        args=[(n,v) for n,t,v in form['fields'] if t=='hidden']+[(field,q)]
        self.close(i)
        endpoint=form['action'];return self.open(endpoint+('&' if '?' in endpoint else '?')+urlencode(args))
    def screenshot(self,path):
        if self.ui:
            from PIL import ImageGrab
            self.root.update();ImageGrab.grab(xdisplay=os.environ.get('DISPLAY')).save(path)
    def stop(self):
        if self.ui:self.root.destroy()

class ChromiumDriver:
    """Optional normal graphical Chromium browser, controlled locally with Playwright."""
    def __init__(self, executable=None,headless=False):
        from playwright.sync_api import sync_playwright
        self.pw=sync_playwright().start()
        args={'headless':headless}
        if executable:args['executable_path']=executable
        self.browser=self.pw.chromium.launch(**args)
        self.context=self.browser.new_context();self.tabs={};self.next=0
    def extract(self,page,status=0):
        # Only browser-rendered text and visible links. No execution of fetched code outside browser.
        text=page.locator('body').inner_text(timeout=3000)
        links=page.locator('a[href]').evaluate_all("els=>els.filter(a=>a.getClientRects().length).map(a=>[a.innerText.trim()||a.href,a.href])")
        return Page(page.url,'OK' if status<400 else 'HTTP_ERROR',status,page.title(),text,[(a,u) for a,u in links if urlsplit(u).scheme in ('http','https')])
    def new(self):
        self.next+=1;self.tabs[self.next]=self.context.new_page();return self.next,self.tabs[self.next]
    def open(self,url):
        i,p=self.new()
        try:
            r=p.goto(url,wait_until='domcontentloaded',timeout=12000);return i,self.extract(p,r.status if r else 0)
        except Exception as e:return i,Page(url,'BROWSER_ERROR',detail=str(e))
    def search(self,home,q):
        i,p=self.new()
        try:
            p.goto(home,wait_until='domcontentloaded',timeout=12000)
            entry=p.locator('textarea[name=q],input[name=q]').first
            entry.fill(q,timeout=5000);entry.press('Enter');p.wait_for_load_state('domcontentloaded',timeout=10000)
            return i,self.extract(p)
        except Exception as e:return i,Page(home,'BROWSER_ERROR',detail=str(e))
    def close(self,i):self.tabs.pop(i).close()
    def screenshot(self,path):
        if self.tabs:self.tabs[max(self.tabs)].screenshot(path=str(path))
    def stop(self):self.browser.close();self.pw.stop()

@dataclass
class Goal:
    question:str
    facets:tuple

class Research:
    def __init__(self,driver,memory,home,limit=14,trace=None):
        self.d=driver;self.m=memory;self.home=home;self.limit=limit;self.trace=trace if trace is not None else []
    def log(self,*x):self.trace.append(tuple(map(str,x)))
    def run(self,goal,screenshot=None):
        visited=set();searched=set();queue={};pages=0;new=0
        def missing():return [f for f in goal.facets if not self.m.evidence(f)]
        def score(label,url):
            ts=tokens(label+' '+url);return sum(3*len(tokens(f)&ts) for f in missing())+len(tokens(goal.question)&ts)
        def add(p):
            for label,url in p.links:
                u=canonical(url)
                if urlsplit(u).scheme not in ('http','https') or u in visited or u==canonical(self.home):continue
                if urlsplit(u).path=='/search':continue
                if score(label,u)>0:queue[u]=label
        while missing() and pages<self.limit:
            if queue:
                u=max(queue,key=lambda u:(score(queue[u],u),u));label=queue.pop(u)
                if u in visited:continue
                visited.add(u);i,p=self.d.open(u);pages+=1;self.log('OPEN',u,p.stage,p.status)
                if p.stage=='OK':
                    n=self.m.learn(p);new+=n;self.log('LEARN',p.url,n);add(p)
                    if screenshot:self.d.screenshot(screenshot);screenshot=None
                self.d.close(i);self.log('CLOSE',u)
            else:
                q=goal.question if not searched else next((f for f in missing() if f not in searched),None)
                if not q or q in searched:break
                searched.add(q);i,p=self.d.search(self.home,q);pages+=1;self.log('SEARCH',q,p.stage,p.status)
                if p.stage=='OK':add(p)
                self.d.close(i);self.log('CLOSE_SEARCH',q)
        return {'facets':{f:self.m.evidence(f) for f in goal.facets},'pages':pages,'new':new,'unresolved':missing()}

def main():
    ap=argparse.ArgumentParser();ap.add_argument('question');ap.add_argument('--facet',action='append',required=True);ap.add_argument('--engine',choices=['text','chromium'],default='chromium');ap.add_argument('--home',default='https://www.google.com/');ap.add_argument('--executable');ap.add_argument('--memory',default=str(ROOT/'LIVE_MEMORY.nxm'));ap.add_argument('--ui',action='store_true');a=ap.parse_args()
    path=Path(a.memory);m=Memory.load(path) if path.exists() else Memory(BASE.read_bytes());d=TextDriver(a.ui) if a.engine=='text' else ChromiumDriver(a.executable)
    try:
        r=Research(d,m,a.home);out=r.run(Goal(a.question,tuple(a.facet)));m.save(path)
        for row in r.trace:print('\t'.join(row))
        for f,rows in out['facets'].items():
            print('\nFACET',f)
            for u,s in rows:print(u,s)
        print('UNRESOLVED',out['unresolved'])
    finally:d.stop()
if __name__=='__main__':main()
