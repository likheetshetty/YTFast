"""Lyrics' times against AMLL TTML DB's, word by word: see README.md."""
import json,glob,re,sys,unicodedata,difflib,statistics as st
import xml.etree.ElementTree as ET
T='{http://www.w3.org/ns/ttml}'; M='{http://www.w3.org/ns/ttml#metadata}'
def sec(s):
    p=s.replace('s','').split(':'); v=0.0
    for x in p: v=v*60+float(x)
    return v
def cjk(c): return '\u3040'<=c<='\u30ff' or '\u3400'<=c<='\u9fff' or '\uac00'<=c<='\ud7af'
def norm(s): return ''.join(c for c in unicodedata.normalize('NFKC',s).lower() if c.isalnum())
def toks(pieces):
    """pieces (start,end,text) with spaces kept -> words (start,end,norm)"""
    out=[];cur=None
    for s,e,t in pieces:
        for k,part in enumerate(re.split(r'(\s+)',t)):
            if not part: continue
            if part.isspace():
                if cur: out.append(cur); cur=None
                continue
            if any(cjk(c) for c in part):
                if cur: out.append(cur); cur=None
                cs=[c for c in part if c.isalnum()]
                for i,c in enumerate(cs): out.append([s+(e-s)*i/len(cs),s+(e-s)*(i+1)/len(cs),norm(c),i==0])
            elif cur: cur[1]=e; cur[2]+=norm(part)
            else: cur=[s,e,norm(part),True]
    if cur: out.append(cur)
    return [w for w in out if w[2]]
def truth(f):
    r=ET.parse(f).getroot(); lines=[]
    for p in r.iter(T+'p'):
        ps=[]
        for sp in p:
            role=sp.get(M+'role')
            if role is None and sp.get('begin'): ps.append((sec(sp.get('begin')),sec(sp.get('end')),''.join(sp.itertext())))
            if ps and sp.tail: ps.append((ps[-1][1],ps[-1][1],sp.tail))
        w=toks(ps)
        if w: lines.append(w)
    return lines
def ours(l):
    lines=[]
    for x in l['lines']:
        ps=[]; 
        for k,(s,e,t) in enumerate(x['w']): ps+= [(s/1000,e/1000,t),(e/1000,e/1000,' ')]
        w=toks(ps)
        if w: lines.append(w)
        elif x['t'].strip() and x['s'] is not None:
            ws=toks([(x['s']/1000,x['s']/1000,x['t'])])
            if ws: ws[0][3]=True; [w.__setitem__(3,False) for w in ws[1:]]; lines.append(ws)
    return lines
def flat(ls): return [(w[0],w[1],w[2],i==0,w[3]) for l in ls for i,w in enumerate(l)]
def pairs(a,b):
    """matched words by text and by time near"""
    A,B=flat(a),flat(b)
    m=difflib.SequenceMatcher(None,[x[2] for x in A],[x[2] for x in B],autojunk=False)
    return [(A[i+k],B[j+k]) for i,j,n in m.get_matching_blocks() for k in range(n)]
def stats(a,b):
    p=pairs(a,b)
    if len(p)<20: return None
    d=[x[0]-y[0] for x,y in p if x[4] and y[4]]; med=st.median(d)
    ln=[x[0]-y[0] for x,y in p if x[3] and y[3]]
    ab=[abs(v) for v in d]
    return dict(n=len(p),cover=len(p)/len(flat(b)),off=med,line=st.median(ln) if ln else 0,mean=sum(ab)/len(ab),
      w1=sum(v<=.1 for v in ab)/len(ab),w2=sum(v<=.2 for v in ab)/len(ab),w3=sum(v<=.3 for v in ab)/len(ab),bad=sum(v>.5 for v in ab)/len(ab),
      wob=st.median([abs(v-med) for v in d]),mean0=sum(abs(v-med) for v in d)/len(d))
if __name__=='__main__':
    rows=[]
    for f in sorted(glob.glob('found/*.json')):
        d=json.load(open(f)); s=d['song']
        try: t=truth('amll/ttml/'+s['file'])
        except Exception as e: print('bad',s['title'],e); continue
        for name in ('mx','chosen'):
            if d[name]:
                r=stats(ours(d[name]),t)
                if r: rows.append((name,s['title'][:26],d[name]['source'],d[name]['timed'],r))
        for a in d['lrclib']:
            if a['l']['timed']:
                r=stats(ours(a['l']),t)
                if r: rows.append(('lrcword',s['title'][:26],'n%d'%a['n'],True,r))
                break
        for a in d['lrclib']:
            if not a['l']['timed'] and a['l']['synced']:
                r=stats(ours(a['l']),t)
                if r: rows.append(('lrcline',s['title'][:26],'n%d'%a['n'],False,r))
                break
    if '-v' in sys.argv:
        for n,t,src,tm,r in rows:
            if n in sys.argv: print(f"{t:27}{src:11}{'word' if tm else 'line'} n{r['n']:4} cov {r['cover']:.2f} off {r['off']:+.2f} line {r['line']:+.2f} mean {r['mean']:.2f} wobble {r['wob']:.2f} <.1 {r['w1']:.0%} <.2 {r['w2']:.0%} >.5 {r['bad']:.0%}")
    for n in ('mx','lrcword','lrcline','chosen'):
        q=[r for r in rows if r[0]==n]
        if not q: continue
        g=lambda k:st.mean(r[4][k] for r in q)
        print(f"{n:8} songs {len(q):3}  mean err {g('mean'):.3f}  after own offset {g('mean0'):.3f}  |off| median {st.median(abs(r[4]['off']) for r in q):.3f} off median {st.median(r[4]['off'] for r in q):+.3f} line off median {st.median(r[4]['line'] for r in q):+.3f} <.1 {g('w1'):.0%} <.2 {g('w2'):.0%} <.3 {g('w3'):.0%} >.5 {g('bad'):.0%}")
