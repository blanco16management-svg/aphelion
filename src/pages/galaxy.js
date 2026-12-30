// The galaxy: the same one as on the iPhone and in the film. A map of gas, old stars, birth clouds and dust is made once by the
// graphics chip. Each line of sight walks through it for the soft part, and sharp single stars lie on top. Nothing is downloaded.
//   const G=galaxy(canvas,{ready,part})   gives nothing back when it can't be drawn. ready() is called with the first picture
//   test: true tries out how fast this computer is before the first picture. G.slow: it has to save, so others on the page should too. Nothing as long as that isn't known
//   black: true draws it on pure black instead of the color of the pages
//   G.go(seat,speed)   glides there. G.sit(seat) is there at once
//   G.pour(seat,slow)  begins as the logo, which opens and pours out into the arms
//   G.build={core,all,spots:[[x,z,how much]]}   lights only a part of it. Null lights all
//   G.touch(x,y), G.release()   turn it by hand, like a record. G.lean(x,y) follows the mouse
//   G.music=music   moves with what music.js says
//   G.next(shape,then), G.swap()   makes another galaxy a little at a time, and puts it in the place of this one
//   G.before=f(dt)   right before each picture. G.place(seat) from in there is a camera you move yourself
//   G.sink=[x,y,ring,black]   a black hole there, that bends the light around it. G.busy: every picture counts
//   G.motes=.2   fine dust close by, that shows how deep it all is when you look around
//   G.over=draw   draws something of its own on top, with G.gl and the numbers of the camera
//   G.size(w,h,scale), G.energy, G.light, G.spin, G.wake(), G.stop(), G.still
const SEAT={x:0,y:0,z:0,around:0,above:.127,far:173,roll:0,zoom:2.4,sx:0,sy:0,gas:.9,stars:1,sky:1,color:1,wx:0,wy:0,ww:1,wh:1,calm:0,blur:0},SEATS=Object.keys(SEAT);
/// The places it is seen from, for a page of this size. y is where its middle lies, and words is the quiet place below, from and to.
function seats(w,h){const low=h<=640,u=Math.min(w*.62,h*.72),s=(o,y,a,b)=>({...SEAT,sx:w/2,sy:h*y,wx:w/2,wy:h*(a+b)/2,ww:Math.min(w,900),wh:h*(b-a),...o}),S={
home:s({above:.52,around:.5,roll:-.16,far:170,zoom:u*.0061,calm:.8},.30,.55,.92),
hello:s({above:.60,around:.5,roll:-.16,far:170,zoom:u*.0062,calm:low?.9:.8},low?.25:.31,low?.46:.58,.94),
engine:s({above:.30,around:1.35,roll:.10,far:74,zoom:u*.0100,calm:.9},.18,.34,1),
favorites:s({above:.74,around:2.5,roll:-.10,far:150,zoom:u*.0058,calm:.9},.20,.40,1),
import:s({above:.42,around:3.3,roll:.12,far:120,zoom:u*.0068,calm:.9},.20,.38,1),
lock:s({above:.50,around:3.9,roll:-.20,far:240,zoom:u*.0040,calm:.8},.21,.42,1),
done:s({above:.34,around:5.2,roll:-.12,far:190,zoom:u*.0060,calm:.9},.26,.50,.92),
quiet:s({above:.09,around:.10,far:175,zoom:Math.max(w*.72,h*.8)*.0060,color:0,gas:.10,stars:.5,calm:.86},.90,.12,.80)};
S.typing={...S.home,far:230,zoom:S.home.zoom*.8,above:.40,gas:.12,stars:.20,sky:.5,sy:S.home.sy-18};S.leaving={...S.home,far:84,zoom:S.home.zoom*2.1,above:.64,around:.85,gas:.62,calm:0};return S}
const GALAXY=(()=>{
const HEAD=`#version 300 es
precision highp float;precision highp int;precision highp sampler3D;
uniform vec4 U[19];
#define EYE U[0].xyz
#define RIGHT U[1].xyz
#define UP U[2].xyz
#define FRONT U[3].xyz
#define VIEW U[4]
#define AT U[5]
#define G U[6]
#define LIGHT U[7]
#define ZONE U[8]
#define CALM U[9]
#define LENS U[10]
#define DRIFT U[11]
#define LOGO U[12]
#define HOLE U[13]
#define WAVE U[14]
#define FORCE U[15]
#define BAND U[16]
#define TINT U[17]
#define SINK U[18]
const float REACH=132.;
// Waves from the middle outwards, one for each beat: how strong they are this far out.
float ripple(float r){vec4 k=(r-WAVE)/8.5;return dot(exp(-k*k),FORCE);}
vec2 turned(vec2 p,float a){float c=cos(a),s=sin(a);return vec2(p.x*c-p.y*s,p.x*s+p.y*c);}
float dice(uint n){n=(n<<13u)^n;n=n*(n*n*15731u+789221u)+1376312589u;return float(n&0x7fffffffu)/2147483647.;}
float grain(int x,int y,int k){uint n=uint(x)*374761393u+uint(y)*668265263u+uint(k)*2246822519u;n=(n^(n>>13))*1274126177u;n^=n>>16;n*=2654435769u;return float((n^(n>>15))&0xffffffu)/16777215.;}
vec2 before(vec2 p){float k=max(G.y,.02);return turned(p,-(G.x+G.z*(1.-k)*(1.-k)))/k;}
vec2 place(vec2 p){return p/(REACH*2.)+.5;}
float quiet(vec2 px){vec2 q=abs(px-ZONE.xy)/max(ZONE.zw,vec2(1));return 1.-CALM.x*(1.-smoothstep(.25,1.9,length(q*q)));}
vec3 picture(vec3 c,float color){float top=max(c.r,max(c.g,c.b)),was=top;if(top>1e-6){top=1.-exp(-top);c*=top/was;c=mix(c,vec3(top),.42*smoothstep(.62,1.,top));}
float grey=dot(c,vec3(.25,.6,.15));c=max(mix(vec3(grey),c,1.22*color),0.);c=c*c/(c+.022);return pow(c,vec3(1./2.2));}
`,FULL=HEAD+`void main(){vec2 k=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(k*2.-1.,0,1);}`,
MAP=HEAD+`uniform float W;uniform vec4 K;out vec4 o;
float ns(vec2 p,int k,int per){ivec2 i=ivec2(floor(p));vec2 f=p-floor(p);f=f*f*f*(f*(f*6.-15.)+10.);int a=i.y,b=i.y+1;if(per>0){a=((a%per)+per)%per;b=((b%per)+per)%per;}
return mix(mix(grain(i.x,a,k),grain(i.x+1,a,k),f.x),mix(grain(i.x,b,k),grain(i.x+1,b,k),f.x),f.y);}
float cloud(vec2 p,int k,int n){float s=0.,w=.5,t=0.;for(int i=0;i<n;i++){s+=ns(p,k+i,0)*w;t+=w;w*=.52;p=turned(p,.6)*2.03;}return s/t;}
float strand(vec2 p,int k,int per,int n){float s=0.,w=.5,t=0.,was=1.;for(int i=0;i<n;i++){float r=1.-abs(ns(p,k+i,per)*2.-1.);r*=r;s+=r*w*(.35+.65*was);t+=w;was=r;w*=.56;p*=2.;per*=2;}return s/t;}
void main(){vec2 p=(gl_FragCoord.xy/W*2.-1.)*REACH;float r=length(p)+1e-4;vec2 q=turned(p,-K.y*log(max(r,2.5)/8.)),S=K.zw;
vec2 bend=vec2(cloud(q*.045+3.1+S,1,5),cloud(q*.045+27.7+S,9,5))-.5;q+=bend*(3.+r*.42);
float th=atan(q.y,q.x),u=log(max(r,1.))*3.2+bend.x*.7,v=th/6.2831853,a4=cos(K.x*th),big=mod(K.x,2.)>.5?.8:.62+.38*cos(K.x*.5*th),arm=exp((a4-1.)*1.7),core=exp((a4-1.)*5.);
float lump=cloud(q*.11+S,21,6),fine=cloud(q*.42+9.+S,33,5),hair=strand(vec2(u*1.6+S.x,v*14.),41,14,6),hair2=strand(vec2(u*2.6+v*20.+S.y,v*22.),61,22,5);
// The bends push some of it past 122, where the gas ends. It has to be gone before that, or there is a line.
float edge=(1.-smoothstep(78.,122.,r+bend.y*40.))*(1.-smoothstep(98.,121.,r)),inner=smoothstep(5.,17.,r);
float young=big*(arm*(.06+3.1*pow(lump,2.6))*(.22+1.7*hair*hair+.35*hair)+.035*hair2*lump)*exp(-r/62.)*inner*edge;
float old=exp(-r/19.)*(.42+.75*arm)*(.60+.80*lump)*edge;
float spot=smoothstep(.56,.80,fine)*smoothstep(.38,.62,lump),pink=big*core*spot*(.4+hair)*1.9*exp(-r/70.)*inner*edge;
float lane=exp((cos(K.x*(th+.08*(lump-.5))+.84)-1.)*6.5),dust=(lane*(.35+2.9*hair*(.4+fine))+1.15*pow(hair2,2.2)*smoothstep(.32,.68,lump)+.30*hair*hair)*exp(-r/74.)*smoothstep(2.5,9.,r)*edge;
o=vec4(young,old,pink,dust);}`,
LUMP=HEAD+`uniform float W;out vec4 o;void main(){vec3 g=vec3(floor(gl_FragCoord.xy),W);float s=0.,w=.5,t=0.;int cell=16;
for(int q=0;q<4;q++){int per=64/cell;vec3 p=g/float(cell),f=fract(p);ivec3 i=ivec3(p);f=f*f*(3.-2.*f);float c[8];
for(int k=0;k<8;k++){ivec3 j=(i+ivec3(k&1,(k>>1)&1,k>>2))%per;c[k]=grain(j.x+j.z*97,j.y,100+q);}
s+=w*mix(mix(mix(c[0],c[1],f.x),mix(c[2],c[3],f.x),f.y),mix(mix(c[4],c[5],f.x),mix(c[6],c[7],f.x),f.y),f.z);t+=w;w*=.55;cell/=2;}o=vec4(s/t);}`,
GAS=HEAD+`uniform vec3 INK[7];uniform sampler2D map,glow;uniform sampler3D lump;out vec4 o;
void main(){vec2 px=gl_FragCoord.xy-VIEW.xy/2.-AT.xy;vec3 d=normalize(RIGHT*px.x+UP*px.y+FRONT*VIEW.z),e=EYE;o=vec4(0,0,0,1);
const float H=9.;float t0=.05,t1=900.;if(abs(d.y)>1e-4){float a=(-H-e.y)/d.y,b=(H-e.y)/d.y;t0=max(t0,min(a,b));t1=min(t1,max(a,b));}else if(abs(e.y)>H)return;
float A=max(dot(d.xz,d.xz),1e-5),M=dot(e.xz,d.xz),C=dot(e.xz,e.xz)-122.*122.,D=M*M-A*C;if(D<=0.)return;float sq=sqrt(D);t0=max(t0,(-M-sq)/A);t1=min(t1,(-M+sq)/A);if(t1<=t0)return;
float a=abs(d.y)>1e-4?clamp((-e.y/d.y-t0)/(t1-t0),0.,1.):0.,mid=mix(t0,t1,a),jit=fract(52.9829189*fract(dot(gl_FragCoord.xy,vec2(.06711056,.00583715))));const int N=34;
vec3 col=vec3(0),T=vec3(1);
for(int i=0;i<N;i++){float x=(float(i)+jit)/float(N)-a,t,dt;if(x>0.){float k=x/max(1.-a,1e-4);t=mid+(t1-mid)*k*k;dt=(t1-mid)*2.*k/max(1.-a,1e-4)/float(N);}else{float k=-x/max(a,1e-4);t=mid-(mid-t0)*k*k;dt=(mid-t0)*2.*k/max(a,1e-4)/float(N);}
vec3 p=e+d*t;vec2 q=before(p.xz);float r=length(q),lift=ripple(r),y=abs(p.y-lift*2.6),lod=log2(max(1.,t/VIEW.z/(REACH*2./1024.)*.8));
float n1=textureLod(lump,vec3(q.x,p.y*1.6,q.y)*.030,0.).r,n2=textureLod(lump,vec3(q.x,p.y*1.3,q.y)*.135,0.).r,rough=.25+1.5*smoothstep(.25,.75,n1*.55+n2*.45);
vec4 m=textureLod(map,place(q+(vec2(n1,n2)-.5)*p.y*1.5),lod);
float bulge=exp(-sqrt(r*r+p.y*p.y*2.4)/4.6)*1.25+exp(-sqrt(r*r+p.y*p.y*1.6)/1.5)*3.2;bulge*=(1.+BAND.x*.75)*(1.-smoothstep(5.5,H,abs(p.y)));m.r*=1.+BAND.y*.45;m.b*=1.+BAND.z*1.3;
vec3 lit=INK[0]*(m.r*.42*exp(-y/1.1)*rough)+INK[1]*(m.g*.046*exp(-y/2.1))+INK[2]*(m.b*.85*exp(-y/.9)*rough)+INK[6]*bulge*.085
+(INK[3]*m.r*.20*exp(-y/.9)+INK[4]*(m.g*.040*exp(-y/1.8)+bulge*.05)+INK[5]*m.b*.30*exp(-y/.7))*LENS.w;
lit*=1.+lift*1.25;if(LOGO.w>.5)lit*=.012+textureLod(glow,place(q),0.).r*1.3333;
float thick=m.a*exp(-y/.75)*rough*1.7;T*=exp(-thick*dt*vec3(.60,.98,1.50));col+=T*lit*dt;if(max(T.r,T.g)<.01)break;}
o=vec4(min(col*TINT.rgb*LIGHT.x,vec3(60)),1);}`,
SHOW=HEAD+`uniform sampler2D gas;out vec4 o;
void main(){vec2 s=vec2(textureSize(gas,0)),at=gl_FragCoord.xy-VIEW.xy/2.;
// A black hole bends the light that passes it: behind it you see what lies around it, and right on its edge everything at once, as a ring.
if(SINK.z>0.){vec2 d=at-SINK.xy;at-=d*SINK.z*SINK.z/max(dot(d,d),1.);}vec2 uv=at/VIEW.xy+.5,p=uv*s-.5,f=fract(p),i=floor(p)+.5,a=f*f,b=a*f,w0=(1.-f)*(1.-f)*(1.-f)/6.,w1=(4.-6.*a+3.*b)/6.,w3=b/6.,w2=1.-w0-w1-w3,g0=w0+w1,g1=w2+w3,h0=(i-1.+w1/g0)/s,h1=(i+1.+w3/g1)/s;
vec3 c=(textureLod(gas,vec2(h0.x,h0.y),0.).rgb*g0.x+textureLod(gas,vec2(h1.x,h0.y),0.).rgb*g1.x)*g0.y+(textureLod(gas,vec2(h0.x,h1.y),0.).rgb*g0.x+textureLod(gas,vec2(h1.x,h1.y),0.).rgb*g1.x)*g1.y;
float k=quiet(gl_FragCoord.xy-VIEW.xy/2.);c=picture(c*LIGHT.z*k*k,LIGHT.w);uvec2 q=uvec2(gl_FragCoord.xy);c+=(dice(q.x+q.y*4099u)-.5)/255.;o=vec4(max(c,0.),1);}`,
POINT=`out vec3 color;out float wide;void none(){gl_Position=vec4(9,9,0,1);gl_PointSize=1.;color=vec3(0);wide=1.;}
void put(vec2 c,float w,vec3 k){if(SINK.z>0.){vec2 d=c-SINK.xy;float b=max(length(d),.01);c=SINK.xy+d/b*(b+sqrt(b*b+4.*SINK.z*SINK.z))*.5;}gl_Position=vec4(c*2./VIEW.xy,0,1);wide=w+1.;gl_PointSize=wide;color=k;}
vec3 seen(vec3 w){return vec3(dot(w,RIGHT),dot(w,UP),dot(w,FRONT));}
`,SUNS=HEAD+POINT+`layout(location=0)in vec4 a;layout(location=1)in vec4 b;uniform sampler2D map,glow;uniform vec2 ring[128];
float soft(float x){x=clamp(x,0.,1.);return x*x*x*(x*(x*6.-15.)+10.);}
void main(){vec3 at=a.xyz*140.;uint i=uint(gl_VertexID);float power=a.w*9.,k=G.y,white=0.,high=at.y*k;vec2 q=at.xz,xz=turned(q,G.x+G.z*(1.-k)*(1.-k))*k;
if(LOGO.x>=0.){float h=dice(i*5u+7u),h2=dice(i*5u+9u),r=max(length(q),.15),g=atan(q.y,q.x),wind=.5*h2-1.55*log(max(r,6.)/6.),f=soft((LOGO.x-.16-.22*h*h-.16*(1.-clamp(r/90.,0.,1.)))/.94);
float t=fract((g+wind+LOGO.z)/6.2831853)*128.;int j=int(t);vec2 e=mix(ring[j&127],ring[(j+1)&127],fract(t));float from=sqrt(mix(e.x*e.x,e.y*e.y,h2))*LOGO.y,d=exp(mix(log(from),log(r),f)),to=g+wind*(1.-f)+G.x;xz=d*vec2(cos(to),sin(to))+HOLE.xy*(1.-f);high=at.y*f;white=pow(1.-f,4.);}
float lift=ripple(length(q));high+=lift*(3.4+1.6*sin(float(i)));
vec3 w=vec3(xz.x,high,xz.y),p=seen(w-EYE);if(p.z<.3){none();return;}
vec2 c=p.xy/p.z*VIEW.z+AT.xy;if(abs(c.x)>VIEW.x*.53||abs(c.y)>VIEW.y*.52){none();return;}
vec3 d=EYE-w;float dist=length(d);d/=dist;float L=min(dist,(2.2+abs(w.y))/max(abs(d.y),.03)),tau=0.;
for(int j=0;j<4;j++){vec3 e=w+d*L*(float(j)+.5)/4.;tau+=textureLod(map,place(before(e.xz)),1.).a*exp(-abs(e.y)/.75)*L/4.;}
float r=length(q),wave=exp(-pow((r-G.w)/7.,2.))*LENS.z,pt=VIEW.w,close=62./(dist+14.),size=AT.z*(1.+.35*lift)*pt*(.95+1.25*pow(power,.33))*clamp(sqrt(close),.75,1.9),coc=min(LENS.x*VIEW.z*abs(1./p.z-1./LENS.y),pt*22.),W=size+coc;
float glint=1.+(.35+.5*BAND.z)*sin(AT.w*(.7+1.9*dice(i*3u+1u))+6.28*dice(i*3u+2u)),light=power*close*pow(size/W,2.)*smoothstep(.3,3.,p.z)*(1.+1.8*wave+1.7*lift)*glint*(1.+BAND.x*.9*exp(-r/9.));if(white>0.)W=mix(W,1.15*pt,white);if(W<1.7){light*=W*W/2.89;W=1.7;}
vec3 own=pow(b.rgb,vec3(2.2));if(LOGO.w>.5){float g=textureLod(glow,place(q),0.).r*1.3333;own=mix(vec3(dot(own,vec3(.3,.6,.1)))*.20,own,clamp(g,0.,1.))*(1.+1.2*max(g-1.,0.));}
vec3 l=own*TINT.rgb*light*exp(-tau*vec3(.60,.98,1.50))*LIGHT.y*LIGHT.z*pow(quiet(c),2.);if(max(l.r,l.b)<.004&&white<.01){none();return;}
put(c,W,mix(picture(l,LIGHT.w),vec3(.97),white));}`,
SUN=HEAD+`in vec3 color;in float wide;out vec4 o;void main(){float r=length(gl_PointCoord-.5)*wide;o=vec4(color*clamp(wide*.5-r,0.,1.),1);}`,
FAR=HEAD+POINT+`void main(){uint i=uint(gl_VertexID);float h1=dice(i*5u+11u),h2=dice(i*5u+12u),h3=dice(i*5u+13u),h4=dice(i*5u+14u),y=h1*2.-1.,r=sqrt(1.-y*y),q=h2*6.2832;vec3 v=seen(vec3(r*cos(q),y,r*sin(q)));
if(v.z<.05){none();return;}vec2 c=v.xy/v.z*VIEW.z+AT.xy;if(abs(c.x)>VIEW.x*.51||abs(c.y)>VIEW.y*.51){none();return;}
float W=max((.55+1.1*h3*h3*h3)*VIEW.w,1.6),glint=1.+.4*sin(AT.w*(.5+1.5*h3)+6.28*h4),light=(.06+.42*h4*h4)*CALM.w*glint*quiet(c);put(c,W,mix(vec3(1),h3<.4?vec3(.75,.86,1):vec3(1,.93,.84),LIGHT.w)*light);}`,
DUST=HEAD+`out vec2 p;out vec3 color;out vec2 half_;void main(){gl_Position=vec4(9,9,0,1);p=vec2(0);color=vec3(0);half_=vec2(1);uint n=uint(gl_InstanceID);int i=gl_VertexID;
float h1=dice(n*7u+1u),h2=dice(n*7u+2u),h3=dice(n*7u+3u),h4=dice(n*7u+4u),L=CALM.z;vec3 w=fract((vec3(h1,h2,h3)*L-EYE)/L)*L-L/2.,b=w+DRIFT.xyz,v=vec3(dot(w,RIGHT),dot(w,UP),dot(w,FRONT)),z=vec3(dot(b,RIGHT),dot(b,UP),dot(b,FRONT));if(v.z<L*.02||z.z<L*.02)return;
vec2 c=v.xy/v.z*VIEW.z,e=z.xy/z.z*VIEW.z,m=e-c;float len=length(m),most=VIEW.y*.22;if(len>most){m*=most/len;len=most;}
vec2 way=len>.01?m/len:vec2(1,0),side=vec2(-way.y,way.x);float W=clamp(VIEW.z*L*.0011/v.z,.55*VIEW.w,2.6*VIEW.w),dist=length(w);vec2 k=vec2(i&1,i>>1)*2.-1.,s=vec2(len/2.+W/2.+1.,W/2.+1.),px=c+m/2.+way*k.x*s.x+side*k.y*s.y+AT.xy;
float light=(.2+.8*h4*h4)*CALM.y*(1.-smoothstep(L*.30,L*.48,dist))*smoothstep(L*.02,L*.09,v.z)*pow(W/(W+len),.45)*quiet(c+AT.xy);
gl_Position=vec4(px*2./VIEW.xy,0,1);p=k*s;half_=vec2(len/2.,W/2.);color=mix(vec3(1),h3<.5?vec3(.66,.80,1):h3<.8?vec3(1,.84,.66):vec3(1,.62,.70),LIGHT.w)*light;}`,
SPECK=HEAD+`in vec2 p;in vec3 color;in vec2 half_;out vec4 o;void main(){vec2 q=vec2(max(abs(p.x)-half_.x,0.),p.y);o=vec4(color*clamp(half_.y+.5-length(q),0.,1.),1);}`;
// The logo, as how far its inner and outer edge are from the middle of the hole, all the way around. Its width is one. From design/logo.py.
const RING=(()=>{const A=470,B=A*.715,a=A-131,b=B-112,u=Math.PI/4,W=2*Math.sqrt((A*A+B*B)/2),out=new Float32Array(256);
for(let i=0;i<128;i++){const t=i/128*2*Math.PI-Math.PI*0+u,c=Math.cos(t),s=Math.sin(t),q=c*c/(A*A)+s*s/(B*B),p=-85*c/(A*A),k=85*85/(A*A)-1;out[2*i]=1/Math.sqrt(c*c/(a*a)+s*s/(b*b))/W;out[2*i+1]=(-p+Math.sqrt(p*p-q*k))/q/W}
return{edges:out,hole:[-85*Math.cos(u)/W,85*Math.sin(u)/W]}})();
return{HEAD,FULL,MAP,LUMP,GAS,SHOW,SUNS,SUN,FAR,DUST,SPECK,RING}})();
// Without a graphics chip the processor would have to draw it, seconds of work for every new tab. There a ready-made picture
// takes its place, with the same controls. pictures/make.mjs in microsoft-store makes the two, on black, so nobody sees where they end.
const STILL={galaxy:['{{still}}',3.3,331,720],quiet:['{{quiet}}',5.2,150,300]};
// Many screens on Windows show dark tones a good deal lighter than a Mac does. There the galaxy is darker, and next to black behind words.
const shade=()=>/Windows/.test(navigator.userAgent),hush=c=>shade()?1-(1-c)*.3:c;
let chip_;const chip=()=>chip_??=able();
function able(){const g=document.createElement('canvas').getContext('webgl2');if(!g)return false;const e=g.getExtension('WEBGL_debug_renderer_info'),name=String(g.getParameter(e?e.UNMASKED_RENDERER_WEBGL:g.RENDERER)),ok=(g.getExtension('EXT_color_buffer_float')||g.getExtension('EXT_color_buffer_half_float'))&&!/swiftshader|basic render|llvmpipe|software/i.test(name);g.getExtension('WEBGL_lose_context')?.loseContext();return!!ok}
function picture(canvas,ready){const x=canvas.getContext('2d'),I={},no=()=>{};let W=1,H=1,k=1,s=null,said=false;
const draw=()=>{if(!s)return;const n=s.color<.5?'quiet':'galaxy',[url,zoom,mid,high]=STILL[n];if(!I[n]){I[n]=new Image();I[n].onload=draw;I[n].src=url}if(!I[n].naturalWidth)return;
const f=s.zoom/zoom,b=me.build,a=s.wy-s.wh/2,z=s.wy+s.wh/2,t=Math.max(1,z-a+140);x.setTransform(k,0,0,k,0,0);x.fillStyle='#08090a';x.fillRect(0,0,W,H);x.globalAlpha=(shade()?.7:1)*Math.min(1,me.light*s.stars*(n==='quiet'?2:1)*(b?.12+.88*Math.max(b.all,b.core*.5+Math.min(.4,(b.spots||[]).length*.05)):1));x.globalCompositeOperation='screen';x.drawImage(I[n],s.sx-600*f,s.sy-mid*f,1200*f,high*f);x.globalCompositeOperation='source-over';x.globalAlpha=1;
const g=x.createLinearGradient(0,a-70,0,z+70);for(const[p,o]of[[0,0],[100/t,hush(s.calm)],[1-100/t,hush(s.calm)],[1,0]])g.addColorStop(Math.min(1,Math.max(0,p)),`rgba(8,9,10,${o})`);x.fillStyle=g;x.fillRect(0,a-70,W,t);if(!said){said=true;ready()}};
const sit=o=>{s=o;draw()},me={energy:0,light:1,spin:0,build:null,still:true,small:1,draw,wake:draw,sit,place:sit,go:sit,pour:sit,size(w,h,r){W=w;H=h;k=r;canvas.width=Math.max(1,Math.round(w*r));canvas.height=Math.max(1,Math.round(h*r));draw()},spot:p=>[s.sx+p[0]*s.zoom,s.sy+p[1]*s.zoom*Math.sin(s.above)],ring:no,lean:no,turn:no,at:no,touch:no,release:no,step:no,stop(){s=null}};return me}
// Another galaxy: how many arms, how tightly they wind, where in the noise it lies, and the colors of its arms, its middle and its clouds.
const SHAPE={arms:4,wind:1.85,at:[0,0],ink:null};
// Colors for the arms, the middle and the clouds. The first is the galaxy you know.
const INKS={home:[[.16,.38,1],[1,.66,.34],[1,.13,.30]],emerald:[[.07,.72,.60],[1,.80,.48],[1,.36,.20]],ember:[[1,.27,.11],[1,.74,.40],[1,.07,.36]],ice:[[.27,.70,1],[.84,.91,1],[.22,.40,1]],violet:[[.46,.20,1],[1,.62,.70],[1,.15,.70]],
gold:[[1,.58,.16],[1,.86,.62],[.24,.52,1]],rose:[[1,.26,.46],[1,.80,.68],[.44,.28,1]],sea:[[.05,.40,.92],[.56,.96,.90],[.10,1,.74]],silver:[[.52,.60,.76],[1,.90,.80],[.92,.22,.28]],dusk:[[.24,.26,1],[1,.54,.30],[1,.42,.12]],
// Only for people who were here in the first days of a year (newyear.rs).
newyear:[[1,.50,.11],[1,.80,.58],[1,.12,.36]]};
/// The one you made for the home screen, from what is kept of it.
function mineOf(kept){let k={};try{k=JSON.parse(kept)||{}}catch{}const n=(v,a,b,d)=>typeof v==='number'&&v>=a&&v<=b?v:d;return{ink:INKS[k.ink]?k.ink:'home',arms:n(k.arms,2,6,4),wind:n(k.wind,.8,3,1.85),at:Array.isArray(k.at)&&k.at.length===2&&k.at.every(v=>Math.abs(v)<200)?k.at:[0,0]}}
const shapeOf=m=>({arms:m.arms,wind:m.wind,at:m.at,ink:m.ink==='home'?null:INKS[m.ink]});
function inks(k){const i=k.ink;if(!i)return{gas:[.16,.38,1,1,.66,.34,1,.13,.30,.42,.58,1,1,.72,.46,1,.36,.46,1,.62,.29],young:[[118,164,255],[214,228,255]],hot:[[255,128,92],[255,176,120]],old:[[255,190,128],[255,232,204]],pink:[[255,84,120],[255,160,176]],core:[[255,168,92],[255,226,184]],far:[[255,200,150],[230,236,255]]};
const pale=(c,v)=>c.map(x=>x+(1-x)*v),dot=(c,v)=>{const t=Math.max(...c);return pale(c.map(x=>(x/t)**.45),v).map(x=>x*255)},[a,b,c]=i;return{gas:[...a,...b,...c,...pale(a,.3),...pale(b,.18),...pale(c,.26),...b],young:[dot(a,0),dot(a,.65)],hot:[dot(c,.1),dot(b,.2)],old:[dot(b,0),dot(b,.55)],pink:[dot(c,0),dot(c,.45)],core:[dot(b,0),dot(b,.5)],far:[dot(b,.3),[230,236,255]]}}
function galaxy(canvas,{ready=()=>{},part=.07,fine=1024,gasAt=4,keep=false,shape=SHAPE,least=3,key='galaxy',test=false,black=false}={}){if(!chip())return picture(canvas,ready);
const g=canvas.getContext('webgl2',{antialias:false,alpha:false,depth:false,powerPreference:'low-power',preserveDrawingBuffer:keep});if(!g||!g.getExtension('EXT_color_buffer_float')&&!g.getExtension('EXT_color_buffer_half_float'))return null;
const deep=shade()?.48:1,calm=matchMedia('(prefers-reduced-motion:reduce)').matches,par=g.getExtension('KHR_parallel_shader_compile'),T=g.TEXTURE_2D,seat=n=>SEATS.map(k=>k==='far'||k==='zoom'?Math.log(n[k]):n[k]),open=v=>Object.fromEntries(SEATS.map((k,i)=>[k,k==='far'||k==='zoom'?Math.exp(v[i]):v[i]]));
// ── the parts, compiled beside the page so nothing waits for them ──
const make=(v,f,names)=>{const p=g.createProgram();for(const[t,s]of[[g.VERTEX_SHADER,v],[g.FRAGMENT_SHADER,f]]){const o=g.createShader(t);if(!o)continue;g.shaderSource(o,s);g.compileShader(o);g.attachShader(p,o)}g.linkProgram(p);return{p,names,at:{}}};
const X=GALAXY,P={map:make(X.FULL,X.MAP,['W','K']),lump:make(X.FULL,X.LUMP,['W']),gas:make(X.FULL,X.GAS,['map','lump','glow','INK']),show:make(X.FULL,X.SHOW,['gas']),suns:make(X.SUNS,X.SUN,['map','glow','ring']),far:make(X.FAR,X.SUN,[]),dust:make(X.DUST,X.SPECK,[])};
const tex=(n,kind,how,filter=g.LINEAR,wrap=g.CLAMP_TO_EDGE)=>{const t=g.createTexture();g.activeTexture(g.TEXTURE0+n);g.bindTexture(kind,t);how();g.texParameteri(kind,g.TEXTURE_MIN_FILTER,filter);g.texParameteri(kind,g.TEXTURE_MAG_FILTER,g.LINEAR);for(const w of[g.TEXTURE_WRAP_S,g.TEXTURE_WRAP_T,...kind===T?[]:[g.TEXTURE_WRAP_R]])g.texParameteri(kind,w,wrap);return t};
const frame=g.createFramebuffer(),none=g.createVertexArray(),U=new Float32Array(76);let all,map,lump,glow,small,sw=0,sh=0,count=0,dead=false,up=false;
const use=(o)=>{g.useProgram(o.p);if(o.at.U)g.uniform4fv(o.at.U,U)};
function wait(){if(dead)return;for(const k in P)if(par&&!g.getProgramParameter(P[k].p,par.COMPLETION_STATUS_KHR))return setTimeout(wait,16);
for(const k in P){const o=P[k];if(!g.getProgramParameter(o.p,g.LINK_STATUS)){if(!g.isContextLost())console.error('galaxy',k,g.getProgramInfoLog(o.p),...g.getAttachedShaders(o.p).map(s=>g.getShaderInfoLog(s)));return}for(const n of['U',...o.names])o.at[n]=g.getUniformLocation(o.p,n)}
g.bindVertexArray(none);g.bindFramebuffer(g.FRAMEBUFFER,frame);g.disable(g.BLEND);
map=tex(0,T,()=>g.texStorage2D(T,Math.log2(fine)+1,g.RGBA16F,fine,fine),g.LINEAR_MIPMAP_LINEAR);g.framebufferTexture2D(g.FRAMEBUFFER,g.COLOR_ATTACHMENT0,T,map,0);if(g.checkFramebufferStatus(g.FRAMEBUFFER)!==g.FRAMEBUFFER_COMPLETE)return;
g.viewport(0,0,fine,fine);use(P.map);g.uniform1f(P.map.at.W,fine);g.uniform4f(P.map.at.K,shape.arms,shape.wind,...shape.at);g.drawArrays(g.TRIANGLES,0,3);g.activeTexture(g.TEXTURE0);g.generateMipmap(T);
lump=tex(1,g.TEXTURE_3D,()=>g.texStorage3D(g.TEXTURE_3D,1,g.R8,64,64,64),g.LINEAR,g.REPEAT);g.viewport(0,0,64,64);use(P.lump);for(let i=0;i<64;i++){g.framebufferTextureLayer(g.FRAMEBUFFER,g.COLOR_ATTACHMENT0,lump,0,i);g.uniform1f(P.lump.at.W,i);g.drawArrays(g.TRIANGLES,0,3)}
glow=tex(2,T,()=>g.texStorage2D(T,1,g.R8,48,48));small=g.createTexture();
// The map is read back once, to scatter the single stars where the light is. The page goes on meanwhile.
// It takes a few milliseconds at a time, so a page that is just coming in never waits for a hundred thousand stars.
const n=256;const got=px=>{const work=scatter(px,n,shape);work.next();(function some(){if(dead)return;const t=performance.now();let v;do v=work.next(3000);while(!v.done&&performance.now()-t<5);v.done?there(v.value):setTimeout(some,0)})()},there=made=>{all=stars(made);paint(shape);
for(const k of['gas','suns']){g.useProgram(P[k].p);g.uniform1i(P[k].at.map,0);if(k==='gas')g.uniform1i(P[k].at.lump,1);g.uniform1i(P[k].at.glow,2)}g.uniform2fv(P.suns.at.ring,X.RING.edges);g.useProgram(P.show.p);g.uniform1i(P.show.at.gas,3);
up=true;const begin=()=>{began=performance.now();draw();ready();wake()};test&&!known?trial(begin):begin()};back(map,n,got)}
const paint=k=>{g.useProgram(P.gas.p);g.uniform3fv(P.gas.at.INK,inks(k).gas)};
function back(t,n,then){const b=g.createBuffer();g.bindFramebuffer(g.FRAMEBUFFER,frame);g.framebufferTexture2D(g.FRAMEBUFFER,g.COLOR_ATTACHMENT0,T,t,Math.log2(fine/n));g.bindBuffer(g.PIXEL_PACK_BUFFER,b);g.bufferData(g.PIXEL_PACK_BUFFER,n*n*16,g.STREAM_READ);g.readPixels(0,0,n,n,g.RGBA,g.FLOAT,0);g.bindBuffer(g.PIXEL_PACK_BUFFER,null);const s=g.fenceSync(g.SYNC_GPU_COMMANDS_COMPLETE,0);g.flush();
(function look(){if(dead)return;const y=g.clientWaitSync(s,0,0);if(y===g.TIMEOUT_EXPIRED)return setTimeout(look,8);const px=new Float32Array(n*n*4);g.bindBuffer(g.PIXEL_PACK_BUFFER,b);g.getBufferSubData(g.PIXEL_PACK_BUFFER,0,px);g.bindBuffer(g.PIXEL_PACK_BUFFER,null);g.deleteBuffer(b);then(px)})()}
// ── the next galaxy, made in small pieces while this one is on screen, so nothing ever stops for it ──
// Someone who waits for it gets it sooner, and doesn't mind a smaller number of pictures meanwhile.
let coming=null;function next(k,then,soon=false){if(!up||dead||coming)return;const me_=coming={k,ready:false},t=g.createTexture(),PARTS=soon?6:24,REST=soon?4:40;let i=0;g.activeTexture(g.TEXTURE5);g.bindTexture(T,t);g.texStorage2D(T,Math.log2(fine)+1,g.RGBA16F,fine,fine);for(const[a,v]of[[g.TEXTURE_MIN_FILTER,g.LINEAR_MIPMAP_LINEAR],[g.TEXTURE_MAG_FILTER,g.LINEAR],[g.TEXTURE_WRAP_S,g.CLAMP_TO_EDGE],[g.TEXTURE_WRAP_T,g.CLAMP_TO_EDGE]])g.texParameteri(T,a,v);
const strip=()=>{if(dead)return;const h=Math.ceil(fine/PARTS);g.bindFramebuffer(g.FRAMEBUFFER,frame);g.framebufferTexture2D(g.FRAMEBUFFER,g.COLOR_ATTACHMENT0,T,t,0);g.viewport(0,0,fine,fine);g.disable(g.BLEND);g.bindVertexArray(none);g.enable(g.SCISSOR_TEST);g.scissor(0,i*h,fine,h);use(P.map);g.uniform1f(P.map.at.W,fine);g.uniform4f(P.map.at.K,k.arms,k.wind,...k.at);g.drawArrays(g.TRIANGLES,0,3);g.disable(g.SCISSOR_TEST);
if(++i<PARTS)return setTimeout(strip,REST);setTimeout(()=>{if(dead)return;g.activeTexture(g.TEXTURE5);g.bindTexture(T,t);g.generateMipmap(T);setTimeout(()=>back(t,256,px=>{const work=scatter(px,256,k);(function some(){if(dead)return;const v=work.next(soon?16000:4000);if(!v.done)return setTimeout(some,soon?4:24);me_.map=t;me_.stars=v.value;setTimeout(()=>{if(dead)return;me_.all=stars(v.value);me_.stars=null;me_.ready=true;then?.()},REST)})()}),REST)},REST)};strip()}
/// The next one takes this one's place, at once.
function swap(){const c=coming;if(!c?.ready)return false;coming=null;g.activeTexture(g.TEXTURE0);g.bindTexture(T,c.map);g.deleteTexture(map);map=c.map;const old=all;all=c.all;g.deleteBuffer(old.buffer);g.deleteVertexArray(old);paint(c.k);return true}
// ── the stars: only the brightest of a much larger number, the same ones every time ──
function*scatter(px,n,k_){const ink=inks(k_);let s=0x2f6e2b1;const rnd=()=>{s=s+0x6D2B79F5|0;let t=Math.imul(s^s>>>15,1|s);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296},gauss=()=>Math.sqrt(-2*Math.log(Math.max(rnd(),1e-7)))*Math.cos(6.2831853*rnd());
const sums=[0,1,2].map(c=>{const o=new Float32Array(n*n);let t=0;for(let i=0;i<n*n;i++)o[i]=t+=px[i*4+c];return o}),from=c=>{const o=sums[c],w=rnd()*o[n*n-1];let a=0,b=n*n-1;while(a<b){const m=a+b>>1;if(o[m]<w)a=m+1;else b=m}return[((a%n+rnd())/n*2-1)*132,(((a/n|0)+rnd())/n*2-1)*132]};
count=Math.round(1820000*part);let room=yield;const D=new ArrayBuffer(count*12),I=new Int16Array(D),C=new Uint8Array(D),ball=(d,f)=>{const u=rnd()*2-1,q=rnd()*6.2831853,r=Math.sqrt(1-u*u);return[d*r*Math.cos(q),d*u*f,d*r*Math.sin(q)]};
for(let i=0;i<count;i++){if(--room<0)room=(yield)-1;const k=rnd()*182;let x,y,z,a,b,base,top;
if(k<82){[x,z]=from(0);y=gauss()*.75;[a,b]=rnd()<.05?ink.hot:ink.young;base=.05;top=9}else if(k<144){[x,z]=from(1);y=gauss()*1.6;[a,b]=ink.old;base=.036;top=3.5}else if(k<151){[x,z]=from(2);y=gauss()*.6;[a,b]=ink.pink;base=.075;top=6}
else if(k<179){[x,y,z]=ball(-2.5*Math.log(Math.max(rnd()*rnd()*rnd(),1e-9)),.66);[a,b]=ink.core;base=.026;top=3}else{[x,y,z]=ball(12+90*rnd()**1.6,.8);[a,b]=ink.far;base=.05;top=2}
const m=rnd(),w=Math.min(top,base*Math.max(rnd()*part,1e-5)**-.8);I[i*6]=x/140*32767;I[i*6+1]=y/140*32767;I[i*6+2]=z/140*32767;I[i*6+3]=w/9*32767;for(let j=0;j<3;j++)C[i*12+8+j]=a[j]+(b[j]-a[j])*m}
return D}
function stars(D){const a=g.createVertexArray(),b=g.createBuffer();g.bindVertexArray(a);g.bindBuffer(g.ARRAY_BUFFER,b);g.bufferData(g.ARRAY_BUFFER,D,g.STATIC_DRAW);g.enableVertexAttribArray(0);g.vertexAttribPointer(0,4,g.SHORT,true,12,0);g.enableVertexAttribArray(1);g.vertexAttribPointer(1,4,g.UNSIGNED_BYTE,true,12,8);g.bindVertexArray(null);a.buffer=b;return a}
// ── moving ──
let W=1,H=1,scale=1,goal=seat(SEAT),first=goal,v1=goal.map(()=>0),second=goal,v2=v1,speed=3.2,turn=.4,time=0,wave=99,strong=0,form=-1,formed=1,held=0,logo=40,flick=0,grip=null,was=null,drift=[0,0,0],rush=0,dusty=1,lx=0,ly=0,mx=0,my=0,E=0,began=0,lit=null,cells=new Uint8Array(2304);
// What this computer managed the last time, so the next one starts right and doesn't stutter first. Once a week it may try more.
const KEEP=key,THRIFT=/Windows/.test(navigator.userAgent),learned=(()=>{try{const[l,t]=JSON.parse(KEEP&&localStorage[KEEP]);return Math.max(0,Math.min(least,l)-(Date.now()-t>6048e5?1:0))}catch{return 0}})();
const known=(()=>{try{return!!(KEEP&&localStorage[KEEP])}catch{return false}})();
/// How long a picture takes here, before anybody sees one. The setup is the first thing on a new computer, when nothing was learned about it yet,
/// and it used to stutter until it had found out. The first picture doesn't count, because programs are often only finished with it. What comes out
/// isn't kept: a chip that was asleep a moment ago looks slower than it is.
let trying=false;function trial(then){trying=true;const was=me.light,from=performance.now();let n=0,best=1e9;(function one(){if(dead)return;const t=performance.now();me.light=0;draw();me.light=was;const s=g.fenceSync(g.SYNC_GPU_COMMANDS_COMPLETE,0);g.flush();
(function look(){if(dead)return;const now=performance.now(),took=now-t;if(!g.isContextLost()&&took<500&&g.clientWaitSync(s,0,0)===g.TIMEOUT_EXPIRED)return setTimeout(look,2);g.deleteSync(s);if(n++)best=Math.min(best,took);if(n<4&&now-from<700||n<2)return one();
// What each level costs, next to the first. The page itself needs a part of every sixtieth of a second as well.
const cost=[1,.88,.55,.38,.25,.17];let l=0;while(l<least&&best*cost[l]>13)l++;trying=false;if(l>level){level=l;if(dims)me.size(...dims)}then()})()})()}
const learn=()=>{if(KEEP)try{localStorage[KEEP]=JSON.stringify([level,Date.now()])}catch{}};
let raf=0,last=0,seen=performance.now(),pace=1,slow=0,level=learned,tick=0,gap=16.7,dims=null;
let weak=false;
const eyes=s=>{const c=Math.cos(s.above),q=[c*Math.sin(s.around),Math.sin(s.above),c*Math.cos(s.around)],f=q.map(v=>-v),r=[Math.cos(s.around),0,-Math.sin(s.around)],u=[r[1]*f[2]-r[2]*f[1],r[2]*f[0]-r[0]*f[2],r[0]*f[1]-r[1]*f[0]],a=Math.cos(s.roll),b=Math.sin(s.roll);return{eye:[s.x+q[0]*s.far,s.y+q[1]*s.far,s.z+q[2]*s.far],right:r.map((v,i)=>v*a+u[i]*b),up:u.map((v,i)=>v*a-r[i]*b),front:f}};
const now=()=>{const s=open(second);s.around+=lx*.05;s.above+=ly*.035;const M=me.music;if(M&&M.on){s.zoom*=1+.075*M.lift*M.level+.012*M.pulse;s.above-=.05*M.lift*M.level;s.gas*=1+.18*M.lift*M.level}return s};
function step(dt){const M=me.music,B=M&&M.on?M:null;time+=dt*pace*(1+(B?B.high*1.6:0));E+=(me.energy-E)*Math.min(1,dt*1.4);
const want=form>=0&&form<.13?first:goal,glide=(x,v,to)=>{const nx=x.slice(),nv=v.slice();for(let i=0;i<x.length;i++){const w=speed*2*(i>13&&i<19?3:1),e=Math.exp(-w*dt),d=x[i]-to[i],t=(v[i]+w*d)*dt;nx[i]=to[i]+(d+t)*e;nv[i]=(v[i]-w*t)*e}return[nx,nv]};
[first,v1]=glide(first,v1,want);[second,v2]=glide(second,v2,first);let quick=0;
if(form>=0){const t=Math.max(0,form-.12);quick=-46*t*Math.exp(-3.4*t)*formed;form+=dt*formed;if(form>1.6)form=-1}else dusty=Math.min(1,dusty+dt*.8);
wave+=dt;if(!grip){turn+=((B?me.spin*(1.6+(B.bpm||100)/120*3.2*B.level)*(1+B.pulse*2.2):me.spin*pace*(1+E*3))+quick+flick)*dt;flick*=Math.exp(-dt*1.3)}
const k=1-Math.exp(-dt*5);lx+=(mx-lx)*k;ly+=(my-ly)*k;shine(dt);const s=now(),e=eyes(s).eye;if(was){const v=e.map((x,i)=>(x-was[i])/Math.max(dt,.001));drift=v.map(x=>x*.045);rush+=(Math.min(1,Math.hypot(...v)/Math.max(s.far*.9,1))-rush)*(1-Math.exp(-dt*12))}was=e}
const resting=()=>!me.busy&&!me.music?.on&&Math.abs(me.spin)<.2&&rush<.01&&wave>2&&form<0&&!grip&&Math.abs(flick)<.05&&!(lit&&lit.moving)&&first.every((v,i)=>Math.abs(v-second[i])<.002&&Math.abs(v-goal[i])<.002);
// ── building it: which parts have light ──
function shine(dt){const b=me.build;if(!b&&form<0){lit=null;return}
if(b){lit??={core:0,all:0,spots:new Map()};const k=1-Math.exp(-dt*5.5),q=1-Math.exp(-dt*2.6),o=[lit.core,lit.all];let move=false;lit.core+=(b.core-lit.core)*k;lit.all+=(b.all-lit.all)*q;const want=new Map((b.spots||[]).map(p=>[p[0]+','+p[1],p]));
for(const[i,p]of want){const v=lit.spots.get(i)||[p[0],p[1],0],d=p[2]-v[2];v[2]+=d*k;move||=Math.abs(d)>.002;lit.spots.set(i,v)}for(const[i,v]of lit.spots)if(!want.has(i)){v[2]*=1-k;move=true;if(v[2]<.004)lit.spots.delete(i)}lit.moving=move||Math.abs(o[0]-lit.core)+Math.abs(o[1]-lit.all)>.0004}
if(!up)return;const edge=form<0?400:Math.max(0,form-.30)*190;for(let y=0;y<48;y++)for(let x=0;x<48;x++){const p=(x+.5)/48*264-132,q=(y+.5)/48*264-132,r=Math.hypot(p,q),o=Math.min(1,Math.max(0,(edge-r)/46));let v=.75;
if(b){v=lit.core/(1+(r/17)**4)*.95;for(const s of lit.spots.values()){const f=1-((p-s[0])**2+(q-s[1])**2)/1500;if(f>0)v+=s[2]*f*f*.75}v=Math.min(1,Math.max(v,lit.all*.75))}cells[y*48+x]=v*o*o*(3-2*o)*255}
g.activeTexture(g.TEXTURE2);g.pixelStorei(g.UNPACK_ALIGNMENT,1);g.texSubImage2D(T,0,0,0,48,48,g.RED,g.UNSIGNED_BYTE,cells)}
// ── drawing ──
// With fewer dots on the screen every star covers more of it, so each gets a little less light.
function sky(w,h,k){const s=now(),e=eyes(s),put=(i,...v)=>U.set(v,i*4);put(0,...e.eye);put(1,...e.right);put(2,...e.up);put(3,...e.front);put(4,w,h,s.zoom*s.far*k,k);put(5,s.sx*k-w/2,h/2-s.sy*k,.40,time);put(6,turn,1,3,wave*96);
put(7,s.gas*1.9*(1+E*.12),s.stars*1.5*(1+E*.25)*Math.min(1,.66+.17*k),me.light*deep,s.color);put(8,s.wx*k-w/2,h/2-s.wy*k,s.ww/2*k,s.wh/2*k);put(9,hush(s.calm+(.94-s.calm)*Math.min(1,rush*1.6)*Math.min(1,s.calm*4)),Math.max(Math.min(1,rush*2.2),me.motes*Math.min(1,s.stars))*me.light*dusty,Math.min(90,Math.max(14,s.far*.55)),s.sky*me.light*Math.sqrt(deep));
put(10,s.blur,s.far,strong*Math.exp(-wave*1.1),me.small);put(11,...drift);put(12,form,logo,held,me.build||form>=0?1:0);put(13,X.RING.hole[0]*logo,X.RING.hole[1]*logo);const M=me.music;if(M&&M.on){put(14,...M.radius);put(15,...M.force);put(16,M.low,M.mid,M.high,M.lift);put(17,...M.tint,M.pulse)}else{put(14,-99,-99,-99,-99);put(15,0,0,0,0);put(16,0,0,0,0);put(17,1,1,1,0)}const K=me.sink;K?put(18,K[0]*k-w/2,h/2-K[1]*k,K[2]*k,K[3]*k):put(18,0,0,0,0);return s}
function draw(){if(!up||dead||g.isContextLost())return;const w=canvas.width,h=canvas.height,q=gasAt*(level>1?1.5:1),a=Math.max(1,Math.round(w/q)),b=Math.max(1,Math.round(h/q));g.bindVertexArray(none);
if(a!==sw||b!==sh){sw=a;sh=b;g.deleteTexture(small);small=tex(3,T,()=>g.texStorage2D(T,1,g.RGBA16F,a,b))}
const s=sky(a,b,scale*a/w);if(s.gas>.002){g.bindFramebuffer(g.FRAMEBUFFER,frame);g.framebufferTexture2D(g.FRAMEBUFFER,g.COLOR_ATTACHMENT0,T,small,0);g.viewport(0,0,a,b);g.disable(g.BLEND);use(P.gas);g.drawArrays(g.TRIANGLES,0,3)}
g.bindFramebuffer(g.FRAMEBUFFER,null);g.viewport(0,0,w,h);black?g.clearColor(0,0,0,1):g.clearColor(8/255,9/255,10/255,1);g.clear(g.COLOR_BUFFER_BIT);g.enable(g.BLEND);g.blendFunc(g.ONE,g.ONE_MINUS_SRC_COLOR);sky(w,h,scale);
if(s.gas>.002){use(P.show);g.drawArrays(g.TRIANGLES,0,3)}g.bindVertexArray(all);use(P.suns);g.drawArrays(g.POINTS,0,Math.round(count*[1,.75,.5,.35,.22,.14][level]));g.bindVertexArray(none);
if(s.sky>.002){use(P.far);g.drawArrays(g.POINTS,0,2600)}if(me.over){me.over(U);g.bindVertexArray(none)}if(rush>.01||me.motes&&level<2){use(P.dust);g.drawArraysInstanced(g.TRIANGLE_STRIP,0,4,1400)}}
function loop(t){raf=0;if(dead||document.hidden||!up||me.still||weak)return;const quiet=resting();
// Sixty a second is enough, also on a screen that could show twice as many.
gap+=(Math.min(40,t-tick)-gap)*.1;tick=t;if(gap<12&&t-last<15.8-gap/2){raf=requestAnimationFrame(loop);return}
// Turning slowly needs only thirty. And with next to no stars left, thirty at an even pace look better than forty that come and go.
if((quiet||level>3)&&t-last<26){raf=requestAnimationFrame(loop);return}
const dt=Math.min(.1,(t-last)/1000||.016);last=t;pace+=((performance.now()-seen<(THRIFT?20000:75000)||me.energy||me.busy||me.music?.on?1:0)-pace)*Math.min(1,dt*.8);me.before?.(dt,t);step(dt);draw();
// Too slow for a while: fewer stars. Still too slow with the fewest: it stands still.
if(!quiet||dt>.045){if(dt>.028&&performance.now()-began>900){if((slow+=dt<.1?1:3)>20){slow=0;if(level<least){level++;learn();if(dims)me.size(...dims)}else if(dt>.045){weak=true;return wake()}}}else if(slow)slow--}
if(!resting())raf=requestAnimationFrame(loop);else if(pace>.01)nap()}
// Between two slow pictures nothing asks the screen for the next one: every question wakes the page, Aphelion and the graphics chip.
function nap(){raf=1;setTimeout(()=>{raf=dead?0:requestAnimationFrame(loop)},24)}
function wake(){seen=performance.now();if(!up||dead||trying)return;if(me.still||calm||weak){first=goal;second=goal;v1=goal.map(()=>0);v2=v1;form=-1;was=null;shine(9);draw();return}if(!raf&&!document.hidden){last=performance.now();raf=requestAnimationFrame(loop)}}
document.addEventListener('visibilitychange',wake);
const under=(x,y)=>{const s=now(),e=eyes(s),k=1/(s.zoom*s.far),d=e.front.map((v,i)=>v+e.right[i]*(x-s.sx)*k+e.up[i]*(s.sy-y)*k);if(d[1]*e.eye[1]>=-1e-6)return null;const t=e.eye[1]/d[1];return[e.eye[0]-d[0]*t,e.eye[2]-d[2]*t]};
const me={motes:0,energy:0,light:1,spin:-.012,sink:null,busy:false,build:null,still:false,music:null,over:null,gl:g,small:1,wake,draw,
size(w,h,r){dims=[w,h,r];r*=[1,1,.8,.66,.5,.4][level];W=w;H=h;scale=r;canvas.width=Math.max(1,Math.round(w*r));canvas.height=Math.max(1,Math.round(h*r));if(up&&!raf)draw()},
sit(s){goal=seat(s);first=goal;second=goal;v1=goal.map(()=>0);v2=v1;was=null;wake()},go(s,v=3.2){goal=seat(s);speed=v;wake()},
pour(to,slow=false,px=96){const s={...to,above:Math.PI/2,around:0,roll:0,gas:0,sky:0,calm:0};me.sit(s);goal=seat(to);form=0;formed=slow?.72:1;held=turn;dusty=0;logo=px/s.zoom;speed=slow?1.9:2.7;wake()},
next,swap,get level(){return level},get slow(){return up&&!trying?weak||level>1:performance.now()>1700||undefined},place(s){goal=first=second=seat(s);v1=v2=goal.map(()=>0);seen=performance.now()},
ring(p=1){const s=seen,rest=THRIFT?20000:75000;wave=0;strong=p;wake();
// A wave doesn't mean that somebody came back: it wakes up for it, and rests again.
if(performance.now()-s>rest-5000)seen=performance.now()-rest+5000},lean(x,y){mx=x;my=y;wake()},turn(a){turn=a},get angle(){return turn},at(t){time=t},
touch(x,y){const q=under(x,y);if(!q)return;const a=Math.atan2(q[1],q[0]),t=performance.now();if(!grip){grip={a,t};flick=0;return wake()}let d=a-grip.a;d-=Math.round(d/6.2831853)*6.2831853;d*=Math.min(1,Math.hypot(...q)/22);d=Math.max(-.5,Math.min(.5,d));turn+=d;flick+=(Math.max(-7,Math.min(7,d/Math.max(.004,(t-grip.t)/1000)))-flick)*.35;grip={a,t};wake()},
release(){if(grip&&performance.now()-grip.t>90)flick=0;grip=null},
spot(p){const s=now(),e=eyes(s),c=Math.cos(turn),n=Math.sin(turn),w=[p[0]*c-p[1]*n-e.eye[0],-e.eye[1],p[0]*n+p[1]*c-e.eye[2]],dot=a=>w[0]*a[0]+w[1]*a[1]+w[2]*a[2],k=s.zoom*s.far/Math.max(.5,dot(e.front));return[s.sx+dot(e.right)*k,s.sy-dot(e.up)*k]},
step(dt){step(dt);draw()},stop(){dead=true;cancelAnimationFrame(raf);document.removeEventListener('visibilitychange',wake);g.getExtension('WEBGL_lose_context')?.loseContext()}};
wait();return me}
