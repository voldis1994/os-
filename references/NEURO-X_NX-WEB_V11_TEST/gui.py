"""Tk presentation layer. Navigation actions execute the generated NX programs."""
import tkinter as tk
from tkinter import ttk
from nxvm import run
class UI:
    def __init__(self,root,browser,programs):
        self.root=root;self.b=browser;self.p=programs;self.frames={};self.root.title('NEURO-X | Text browser');self.root.geometry('1000x680')
        bar=ttk.Frame(root,padding=8);bar.pack(fill='x');self.url=tk.StringVar(value='https://www.wikipedia.org');entry=ttk.Entry(bar,textvariable=self.url);entry.pack(side='left',fill='x',expand=True);entry.bind('<Return>',lambda e:self.open())
        ttk.Button(bar,text='Open new tab',command=self.open).pack(side='left',padx=5);ttk.Button(bar,text='Go / replace',command=self.navigate).pack(side='left');ttk.Button(bar,text='Close tab',command=self.close).pack(side='left',padx=5)
        self.status=tk.StringVar(value='Ready — HTML text, no JavaScript or CSS layout');ttk.Label(root,textvariable=self.status,padding=8).pack(fill='x');self.nb=ttk.Notebook(root);self.nb.pack(fill='both',expand=True,padx=8,pady=8)
    def active(self):return next((i for i,f in self.frames.items() if str(f)==self.nb.select()),None)
    def open(self):
        i=run(self.p['open'],{'browser':self.b,'address':self.url.get()});f=ttk.Frame(self.nb);self.frames[i]=f;self.nb.add(f,text='New tab');self.nb.select(f);self.render(i);return i
    def render(self,i):
        f=self.frames[i];p=self.b.tabs[i];self.status.set(f'{p.stage} | HTTP {p.status or "—"} | {p.url} | {p.detail}');self.nb.tab(f,text=(p.title or p.stage)[:35]);
        for w in f.winfo_children():w.destroy()
        text=tk.Text(f,wrap='word',padx=15,pady=15);text.pack(fill='both',expand=True);text.insert('end',(p.title+'\n\n' if p.title else '')+(p.text or p.detail)+'\n\n');
        for j,(label,url) in enumerate(p.links):
            tag=f'link{j}';text.insert('end',label+'\n',tag);text.tag_config(tag,foreground='#1255b3',underline=True);text.tag_bind(tag,'<Button-1>',lambda e,u=url:(self.url.set(u),self.navigate()))
        text.configure(state='disabled')
    def navigate(self):
        i=self.active()
        if i is None:return self.open()
        run(self.p['navigate'],{'browser':self.b,'tab.id':i,'address':self.url.get()});self.render(i);return i
    def close(self):
        i=self.active()
        if i is not None:
            assert run(self.p['close'],{'browser':self.b,'tab.id':i});f=self.frames.pop(i);self.nb.forget(f);f.destroy();self.status.set('Tab closed')
def main(browser,programs):
    root=tk.Tk();UI(root,browser,programs);root.mainloop()
