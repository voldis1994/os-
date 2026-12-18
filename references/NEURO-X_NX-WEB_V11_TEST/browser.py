"""NX text browser host primitives and generated NX bytecode runner. No JS engine."""
import argparse, pathlib, re, socket, ssl, urllib.request, urllib.parse, urllib.error
from dataclasses import dataclass, field
from html.parser import HTMLParser
from nxvm import OPS,run,unpack
from planner import Planner,SOURCES,save,load
ROOT=pathlib.Path(__file__).resolve().parent
SOURCES.update({'urllib':'https://docs.python.org/3/library/urllib.request.html','html':'https://docs.python.org/3/library/html.parser.html','ssl':'https://docs.python.org/3/library/ssl.html','tk':'https://docs.python.org/3/library/tkinter.html'})
@dataclass
class Page:
    url:str; stage:str; status:int=0; title:str=''; text:str=''; links:list=field(default_factory=list); scripts:int=0; detail:str=''; redirects:list=field(default_factory=list); elapsed_ms:float=0; forms:list=field(default_factory=list); content:str=""
class Parser(HTMLParser):
    def __init__(self,url):super().__init__(convert_charrefs=True);self.url=url;self.title='';self.parts=[];self.links=[];self.hidden=0;self.in_title=False;self.scripts=0;self.link=None;self.label=[];self.forms=[];self.form=None;self.content=[];self.in_p=False
    def handle_starttag(self,tag,attrs):
        a=dict(attrs)
        if tag=='p':self.in_p=True;self.content.append('\n')
        if tag=='form':self.form={'action':urllib.parse.urljoin(self.url,a.get('action') or self.url),'method':a.get('method','get').lower(),'fields':[]}
        if tag=='input' and self.form is not None and a.get('name'):self.form['fields'].append((a['name'],a.get('type','text').lower(),a.get('value','')))
        if tag in ('script','style','template'):self.hidden+=1
        if tag=='script':self.scripts+=1
        if tag=='title':self.in_title=True
        if tag in ('p','div','li','br','h1','h2','h3','section','tr'):self.parts.append('\n')
        if tag=='a' and a.get('href'):
            u=urllib.parse.urljoin(self.url,a['href']); self.link=u if urllib.parse.urlsplit(u).scheme in ('http','https') else None;self.label=[]
    def handle_endtag(self,tag):
        if tag=='p':self.in_p=False
        if tag=='form' and self.form is not None:self.forms.append(self.form);self.form=None
        if tag in ('script','style','template'):self.hidden=max(0,self.hidden-1)
        if tag=='title':self.in_title=False
        if tag=='a' and self.link:self.links.append((' '.join(''.join(self.label).split()) or self.link,self.link));self.link=None
    def handle_data(self,s):
        if self.hidden:return
        if self.in_title:self.title+=s;return
        self.parts.append(s)
        if self.in_p and not self.link:self.content.append(s)
        if self.link:self.label.append(s)
class Redirect(urllib.request.HTTPRedirectHandler):
    def __init__(self):self.chain=[]
    def redirect_request(self,req,fp,code,msg,headers,newurl):
        if urllib.parse.urlsplit(newurl).scheme not in ('http','https'):raise ValueError('Unsupported redirect scheme')
        self.chain.append((code,newurl));return super().redirect_request(req,fp,code,msg,headers,newurl)
def normalize(url):
    url=url.strip()
    if '://' not in url:url='https://'+url
    u=urllib.parse.urlsplit(url)
    if u.scheme not in ('http','https') or not u.hostname or u.username or u.password:raise ValueError('Only HTTP(S) URLs without embedded credentials')
    return url

def fetch(url,context=None,timeout=5):
    import time
    t=time.perf_counter();red=Redirect()
    def result(stage,**kw):return Page(url,stage,redirects=red.chain.copy(),elapsed_ms=(time.perf_counter()-t)*1000,**kw)
    try:
        url=normalize(url);u=urllib.parse.urlsplit(url)
        socket.getaddrinfo(u.hostname,u.port or (443 if u.scheme=='https' else 80),type=socket.SOCK_STREAM)
        opener=urllib.request.build_opener(urllib.request.ProxyHandler({}),red,urllib.request.HTTPSHandler(context=context or ssl.create_default_context()))
        with opener.open(urllib.request.Request(url,headers={'User-Agent':'NEURO-X-TextBrowser/0.1','Accept':'text/html,text/plain;q=0.9,*/*;q=0.1'}),timeout=timeout) as r:
            url=r.geturl();ct=r.headers.get_content_type();raw=r.read(2_000_001);status=r.status
            if len(raw)>2_000_000:return result('LIMIT',status=status,detail='Response exceeds 2 MB')
            if ct not in ('text/html','application/xhtml+xml','text/plain'):return result('UNSUPPORTED_CONTENT',status=status,detail=ct)
            text=raw.decode(r.headers.get_content_charset() or 'utf-8',errors='replace')
            if ct=='text/plain':return result('OK',status=status,text=text)
            p=Parser(url);p.feed(text);body='\n'.join(s.strip() for s in ''.join(p.parts).splitlines() if s.strip())
            # This reports presence of scripts; does not establish site-wide JS requirements.
            return result('JS_LIMIT' if p.scripts and not body else 'OK',status=status,title=p.title.strip(),text=body,links=p.links,scripts=p.scripts,forms=p.forms,content="".join(p.content),detail='Scripts not executed' if p.scripts else '')
    except urllib.error.HTTPError as e:return result('HTTP_ERROR',status=e.code,detail=str(e))
    except urllib.error.URLError as e:
        reason=e.reason;stage='DNS' if isinstance(reason,socket.gaierror) else 'TLS' if isinstance(reason,ssl.SSLError) else 'CONNECT_OR_TIMEOUT';return result(stage,detail=str(reason))
    except socket.gaierror as e:return result('DNS',detail=str(e))
    except ssl.SSLError as e:return result('TLS',detail=str(e))
    except (TimeoutError,OSError) as e:return result('CONNECT_OR_TIMEOUT',detail=str(e))
    except (ValueError,LookupError) as e:return result('INVALID_OR_PARSE',detail=str(e))

class Browser:
    def __init__(self,context=None):self.tabs={};self.next=1;self.context=context
    def attach(self,page):
        i=self.next;self.next+=1;self.tabs[i]=page;return i
    def close(self,i):return self.tabs.pop(i,None) is not None
    def replace(self,i,page):
        if i not in self.tabs:raise KeyError(i)
        self.tabs[i]=page;return i

def retrieve(browser,url):return fetch(url,browser.context)
OPS.update({'normalize_url':normalize,'fetch_page':retrieve,'attach_tab':lambda browser,page:browser.attach(page),'close_tab':lambda browser,i:browser.close(i),'replace_tab':lambda browser,i,page:browser.replace(i,page)})
# Typed capabilities, not full browser programs. NX planner composes them.
GOALS={'open':('tab.open',{'browser','address'}),'close':('tab.closed',{'browser','tab.id'}),'navigate':('tab.updated',{'browser','tab.id','address'})}
def create_programs(endpoint):
    p=Planner(endpoint);programs={}
    for name,(goal,inputs) in GOALS.items():
        code=p.build(goal,inputs)
        if code:programs[name]=code
    return p,programs

def read_programs():
    _,_,p=load((ROOT/'NX_MEMORY_BROWSER.nxm').read_bytes());return p

def cli():
    ap=argparse.ArgumentParser();ap.add_argument('urls',nargs='*');ap.add_argument('--gui',action='store_true');a=ap.parse_args();p=read_programs();b=Browser()
    if a.gui:
        from gui import main
        main(b,p);return
    for url in a.urls or ['https://www.google.com','https://www.facebook.com','https://www.wikipedia.org']:
        i=run(p['open'],{'browser':b,'address':url});page=b.tabs[i];print(f'{url}: {page.stage} HTTP={page.status} {page.title} {page.detail}');print(page.text[:800]);print('CLOSED',run(p['close'],{'browser':b,'tab.id':i}))
if __name__=='__main__':cli()
