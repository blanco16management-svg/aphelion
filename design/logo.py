"""Draws Aphelion's logo: an orbit that is thin where it passes close and heavy at the far end. python3 logo.py OUT"""
import math,sys,os
K=0.5522847498; FG="#F7F8F8"; BG="#08090A"
def ellipse(cx,cy,a,b,deg,ccw=False):
    t=math.radians(deg); P=lambda x,y:(cx+x*math.cos(t)-y*math.sin(t),cy+x*math.sin(t)+y*math.cos(t))
    q=[(a,0),(a,b*K),(a*K,b),(0,b),(-a*K,b),(-a,b*K),(-a,0),(-a,-b*K),(-a*K,-b),(0,-b),(a*K,-b),(a,-b*K),(a,0)]
    if ccw: q=q[::-1]
    return [P(*p) for p in q]
def mark(size=1024,fill=688,near=34,far=158,side=82,wide=.715):
    """near, far, side: how thick the orbit is there, for a mark that is `fill` long on a 1024 canvas."""
    k=size/1024; A=fill/2; B=A*wide; a=A-(near+far)/2; b=B-side; d=(far-near)/2; u=math.radians(-45); c=512
    return [[(x*k,y*k) for x,y in e] for e in (ellipse(c,c,A,B,-45),ellipse(c-d*math.cos(u),c-d*math.sin(u),a,b,-45,True))]
def d(rings,sep=" ",dec=2):
    f=lambda v:f"{v:.{dec}f}".rstrip("0").rstrip("."); out=[]
    for r in rings:
        out.append(f"M {f(r[0][0])} {f(r[0][1])}")
        for i in range(1,13,3): out.append("C "+" ".join(f"{f(x)} {f(y)}" for x,y in r[i:i+3]))
        out.append("Z")
    return " ".join(out)
def icon(rings,rx=230,bg=BG,fg=FG): return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024">'+(f'<rect width="1024" height="1024" rx="{rx}" fill="{bg}"/>' if bg else '')+f'<path fill="{fg}" d="{d(rings)}"/></svg>\n'
if __name__=="__main__":
    o=sys.argv[1]; w=lambda n,s:open(os.path.join(o,n),"w").write(s)
    small=dict(fill=760,near=78,far=190,side=108,wide=.76)
    w("icon.svg",icon(mark())); w("icon-small.svg",icon(mark(**small))); w("icon-square.svg",icon(mark(),rx=0)); w("icon-clear.svg",icon(mark(),bg=None))
    r=mark(fill=940,near=46,far=216,side=112); xs=[p for e in r for p in e]
    w("mark.svg",f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024"><path fill="currentColor" d="{d(r)}"/></svg>\n')
    g=mark(size=20,fill=900,near=96,far=236,side=132,wide=.76); w("icons-rs.txt","! "+d(g)+"\n"); print("! "+d(g))
