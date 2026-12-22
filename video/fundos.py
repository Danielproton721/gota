import sys
from math import *
from multiprocessing import Pool
L,A=2880,1620; Z=1.5
def ss(a,b,v): t=min(max((v-a)/(b-a),0),1); return t*t*(3-2*t)
def listras(y):
    o=bytearray(); y=y/Z
    for x in range(L):
        x=x/Z; u=y*.95+x*-.22+70*sin(x*.0021+.4)+34*sin(x*.0047+y*.0016); per=132
        v=abs((u/per)%1-.5)*per; k=1.1; b=1-ss(33+k,33-k,v); s=.56-.22*(y/1080); c=int(255*(.045+(s-.045)*b)); o+=bytes((c,c,c,255))
    return bytes(o)
def campo(y):
    o=bytearray(); y=y/Z; M=lambda a,b,t:[p+(q-p)*t for p,q in zip(a,b)]
    for x in range(L):
        x=x/Z; ceu=M((.42,.66,.74),(.93,.95,.90),min(y/640,1)); n=.5+.5*sin(x*.0041+y*.012+1.8*sin(x*.0017))*cos(y*.021-x*.0023); ceu=M(ceu,(1,1,1),.55*ss(.62,1,n)*ss(520,120,y))
        c=ceu
        for base,amp,f,fa,alto,baixo in ((640,46,.0026,.9,(.55,.70,.50),(.36,.54,.34)),(735,78,.0019,2.7,(.50,.70,.24),(.20,.44,.12)),(890,60,.0023,5.0,(.42,.66,.16),(.10,.30,.07))):
            h=base+amp*sin(x*f+fa)+amp*.3*sin(x*f*2.7+fa*2); m=ss(h-1.2,h+1.2,y)
            if m>0: c=M(c,M(alto,baixo,min((y-h)/300,1) if y>h else 0),m)
        o+=bytes((int(c[2]*255),int(c[1]*255),int(c[0]*255),255))
    return bytes(o)
if __name__=='__main__':
    d=sys.argv[1]
    with Pool(7) as p:
        for n,f in (('listras',listras),('campo',campo)): open(f'{d}/{n}.raw','wb').write(b''.join(p.map(f,range(A),24)))
