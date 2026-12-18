"""Optional public-Internet documentation probe. No third-party AI or search API.
A curated semantic index provides signatures; live pages confirm documented names.
This is not a general-purpose web language parser or autonomous web search engine.
"""
from pathlib import Path
from html.parser import HTMLParser
import urllib.request,sys,re
from planner import Planner,SOURCES
R=Path(__file__).resolve().parent
class Extract(HTMLParser):
    def __init__(self):super().__init__();self.words=[];self.ids=[]
    def handle_data(self,data):self.words.append(data)
    def handle_starttag(self,tag,attrs):
        self.ids.extend(v for k,v in attrs if k=='id' and v)
class LivePlanner(Planner):
    def __init__(self):
        super().__init__();self.index=[x.split('\t') for x in (R/'catalog.tsv').read_text().splitlines()];self.pages={}
    def discover(self,goal):
        if goal not in self.queried:
            self.queried.add(goal)
            for row in self.index:
                if row[2]!=goal:continue
                doc=row[4];url=SOURCES[doc]
                if doc not in self.pages:
                    try:
                        with urllib.request.urlopen(url,timeout=8) as f:
                            p=Extract();p.feed(f.read(4_000_000).decode('utf-8',errors='replace'))
                        self.pages[doc]=' '.join(p.words+p.ids)
                        print('PUBLIC DOC FETCH',url,flush=True)
                    except Exception as e:
                        self.pages[doc]='';print('PUBLIC DOC FAILED',url,repr(e),flush=True)
                page=self.pages[doc]
                names=[x.strip().split('.')[-1] for x in row[3].split(',')]
                if page and all(re.search(r'(?<!\w)'+re.escape(n)+r'(?!\w)',page) for n in names):
                    self.records.append(row);print('DOCUMENT MATCH',row[0],row[3],flush=True)
        return [r for r in self.records if r[2]==goal]
if __name__=='__main__':
    from test import tasks
    p=LivePlanner();count=0
    for name,goal,inputs in tasks():
        c=p.build(goal,inputs);print('LIVE PLAN',name,len(c) if c else 'UNKNOWN',flush=True);count+=c is not None
    print('LIVE PLANS',count,'/8')
    sys.exit(0 if count==7 else 1)
