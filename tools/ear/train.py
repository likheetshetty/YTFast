"""Teaches YTFast's ear (crates/ytfast-core/src/ear.bin): see README.md.

  TAG=a python3 train.py 5                  teach it on every song
  TAG=a python3 train.py 0                  ... on four fifths, 1 to 4 the others
  python3 train.py relabel a lab            where each letter is sung, by it
  LAB=lab SH=2 TAG=b python3 train.py 5     teach it again by those

Run in the folder with jam/ (JamendoLyrics) and seen/ (measure.rs seen).
It must stay in step with hear.rs: the sounds, the sizes, the file.
"""
import numpy as np,torch,glob,os,sys,csv,time,struct,unicodedata
import torch.nn as nn,torch.nn.functional as F
W=96;DIL=[1,2,4,8,16];K=7;EP=int(os.environ.get('EP',12));TAG=os.environ.get('TAG','a');LAB=os.environ.get('LAB');SH=float(os.environ.get('SH',0));fold=0 if sys.argv[1]=='relabel' else int(sys.argv[1]);SEED=int(os.environ.get('SEED',0));torch.manual_seed(SEED);np.random.seed(SEED)
dev='mps'
class Ear(nn.Module):
    def __init__(s):
        super().__init__(); s.i=nn.Linear(80,W); s.d=nn.ModuleList(nn.Conv1d(W,W,K,padding=d*(K//2),dilation=d,groups=W) for d in DIL); s.p=nn.ModuleList(nn.Conv1d(W,W,1) for _ in DIL); s.o=nn.Conv1d(W,12,1); s.drop=nn.Dropout(.1)
    def forward(s,x):
        h=F.relu(s.i(x)).transpose(1,2)
        for d,p in zip(s.d,s.p): h=h+s.drop(F.relu(p(d(h))))
        return s.o(h).transpose(1,2)
def export(m,f):
    out=b''
    def layer(w,b):
        nonlocal out
        for r,x in zip(w.detach().cpu().numpy(),b.detach().cpu().numpy()):
            q=max(abs(r).max()/127,1e-9); out+=struct.pack('<ff',q,x)+np.round(r/q).astype(np.int8).tobytes()
    layer(m.i.weight,m.i.bias)
    for d,p in zip(m.d,m.p): layer(d.weight[:,0],d.bias); layer(p.weight[:,:,0],p.bias)
    layer(m.o.weight[:,:,0],m.o.bias); open(f,'wb').write(out)
# classes: 0 silence,1 a,2 e,3 i,4 o,5 u,6 hiss,7 soft (m n l r v w),8 stop, -1 any voiced
V={**{c:1 for c in 'a'},**{c:2 for c in 'eæœ'},**{c:3 for c in 'iy'},**{c:4 for c in 'o'},**{c:5 for c in 'uw'},**{c:6 for c in 'szcxjßfç'},**{c:7 for c in 'mnlrv'},**{c:8 for c in 'ptkbdgqh'}}
def classes(w):
    w=''.join(c for c in unicodedata.normalize('NFKD',w.lower()) if not unicodedata.combining(c)); r=[]
    for i,c in enumerate(w):
        k=V.get(c)
        if k is None: continue
        if c=='e' and i==len(w)-1 and len(r)>1 and any(x in(1,2,3,4,5) for x in r): continue
        if c=='h' : 
            if r and r[-1] in (6,8): r[-1]=6; 
            continue
        if r and r[-1]==k: continue
        r.append(k)
    return r or [-1]
WT={1:3,2:3,3:3,4:3,5:3,6:1.3,7:1.2,8:.8,-1:3}
def words(k):
    """Each word's start and end, whether it ends a line, and its letters."""
    rows=[(float(a),float(b),c) for a,b,c in list(csv.reader(open(f'jam/annotations/words/{k}.csv')))[1:]]
    return rows,[l.strip() for l in open(f'jam/lyrics/{k}.words.txt',encoding='utf8')]
def spread(k,n):
    """Before any ear has heard it: a word's letters spread over it."""
    rows,ws=words(k); z=np.zeros(n,np.int64)
    for (a,b,_),w in zip(rows,ws):
        c=classes(w); a=int(a*100); b=min(n,int(b*100))
        if c==[-1]: z[a:b]=-1; continue
        t=np.cumsum([0]+[WT[q] for q in c])
        for q,u,v in zip(c,t[:-1],t[1:]): z[a+int((b-a)*u/t[-1]):a+int((b-a)*v/t[-1])]=q
    return z
def relabel(TAG,OUT):
    os.makedirs(OUT,exist_ok=True)
    for f in sorted(glob.glob('seen/*.i16')):
        k=os.path.basename(f)[:-4]; act=np.load(f'act/{TAG}-{k}.npy').astype(np.float64); rows,ws=words(k); n=len(act); z=np.zeros(n,np.int64); lp=act[:,3:]; pr=lp-.7*np.log(np.exp(lp).mean(0))[None]
        for (a,b,_),w in zip(rows,ws):
            c=classes(w); a=int(a*100);b=min(n,int(b*100)); 
            if b<=a: continue
            if c==[-1]: z[a:b]=-1; continue
            S=c+[0]; T=b-a; m=len(S)
            if T<len(c): z[a:b]=np.array(c)[(np.arange(T)*len(c)/T).astype(int)]; continue
            D=np.full(m,-1e9);D[0]=pr[a,S[0]];bk=np.zeros((T,m),np.int8)
            for t in range(1,T):
                s1=np.concatenate([[-1e9],D[:-1]]); bk[t]=s1>D; D=np.maximum(D,s1)+pr[a+t,S]
            s=m-1 if D[m-1]>D[m-2] else m-2
            for t in range(T-1,-1,-1): z[a+t]=S[s]; s-=bk[t,s]
        np.save(f'{OUT}/{k}.npy',z)
def load():
    r=[]
    for f in sorted(glob.glob('seen/*.i16')):
        k=os.path.basename(f)[:-4]; x=np.fromfile(f,'<i2').reshape(-1,80).astype(np.float32)/2000; n=len(x)
        rows=words(k)[0]; y=np.zeros((n,3),np.float32); new=True
        for a,b,e in rows:
            c=int(round(a*100)); y[int(a*100):int(b*100)+1,1]=1
            for o,v in ((-3,.1),(-2,.4),(-1,.8),(0,1),(1,.8),(2,.4),(3,.1)):
                if 0<=c+o<n: y[c+o,0]=max(y[c+o,0],v); y[c+o,2]=max(y[c+o,2],v*new)
            new=e not in('nan','')
        z=np.load(f'{LAB}/{k}.npy')[:n] if LAB else spread(k,n); z=np.pad(z,(0,n-len(z))); r.append((k,x,y,rows,z))
    return r
if __name__=='__main__' and sys.argv[1]=='relabel': relabel(sys.argv[2],sys.argv[3])
elif __name__=='__main__':
    os.makedirs('act',exist_ok=True); os.makedirs('bins',exist_ok=True)
    D=load(); order=np.random.RandomState(1).permutation(len(D)); test=set(order[fold::5]) if fold<5 else set()
    tr=[D[i] for i in range(len(D)) if i not in test]; te=[D[i] for i in test]
    m=Ear().to(dev); opt=torch.optim.AdamW(m.parameters(),3e-3,weight_decay=1e-2); L=600;B=32;steps=EP*80
    sch=torch.optim.lr_scheduler.OneCycleLR(opt,4e-3,total_steps=steps); t=time.time()
    for s in range(steps):
        xs=[];ys=[];zs=[]
        for _ in range(B):
            k,x,y,_r,z=tr[np.random.randint(len(tr))]; a=np.random.randint(0,len(x)-L); q=x[a:a+L]
            if SH and np.random.rand()<.6:
                sh=np.random.uniform(-SH,SH); i0=np.clip(np.arange(40)+sh,0,39); lo=np.floor(i0).astype(int); hi=np.minimum(lo+1,39); fr=(i0-lo).astype(np.float32); q=np.concatenate([q[:,lo]*(1-fr)+q[:,hi]*fr,q[:,40+lo]*(1-fr)+q[:,40+hi]*fr],1)
            g=np.random.randn(1,80).astype(np.float32)*.2+np.interp(np.arange(80)%40,[0,13,26,39],np.random.randn(4)*.4).astype(np.float32)
            xs.append(q*np.random.uniform(.8,1.2)+g);ys.append(y[a:a+L]);zs.append(z[a:a+L])
        x=torch.tensor(np.stack(xs),dtype=torch.float32,device=dev);y=torch.tensor(np.stack(ys),device=dev);zt=torch.tensor(np.stack(zs),device=dev)
        o=m(x); pw=lambda v:torch.tensor(v,device=dev)
        l=F.cross_entropy(o[...,3:].reshape(-1,9),zt.reshape(-1),ignore_index=-1)*.5+F.binary_cross_entropy_with_logits(o[...,0],y[...,0],pos_weight=pw(4.))+.3*F.binary_cross_entropy_with_logits(o[...,1],y[...,1])+.6*F.binary_cross_entropy_with_logits(o[...,2],y[...,2],pos_weight=pw(8.))
        opt.zero_grad();l.backward();opt.step();sch.step()
    m.eval().cpu(); torch.save(m.state_dict(),f'act/{TAG}-{fold}.pt'); export(m,f'bins/{TAG}-{fold}.bin')
    acc=[]
    with torch.no_grad():
        for k,x,y,_r,z in te:
            o=m(torch.tensor(x)[None])[0]; q=z>0; acc.append((o[:,4:].argmax(1).numpy()[q]+1==z[q]).mean())
            np.save(f'act/{TAG}-{k}.npy',torch.cat([torch.sigmoid(o[:,:3]),F.log_softmax(o[:,3:],1)],1).numpy())
    print(TAG,fold,'loss %.3f'%l.item(),'sounds %.2f'%(np.mean(acc) if acc else 0),'%.0fs'%(time.time()-t),flush=True)
