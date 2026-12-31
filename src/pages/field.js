// The light of the introduction: one field of points, all on black, that becomes something else with every step. Orbits around the logo, a sea,
// a stream, the edge of a planet, a sun behind the moon. They are the worlds of the opening film, but alive: they answer the mouse and what you press.
//   const F=field(canvas)   gives nothing back when it can't be drawn
//   F.to('sea',seconds)   every point goes there on its own way. It can change its mind at any time
//   F.show(0…1,seconds)   how bright. F.fly(seconds)   they rush past you. F.home()   and are back
//   F.calm=[x,y,w,h]   where words stand, in points: it is quiet there
//   F.seat(x,y)   where the logo is, with its sun
//   F.open(seconds)   it all comes out of the logo. F.aim(x)   where the light lies on the sea
//   F.touch(x,y,p)   a wave runs out from there. F.lean(x,y)   follows the mouse. F.stir=0   how wild it is, 0 to 1
//   F.slow   this computer can't draw it as finely as others. F.sleep(), F.wake(), F.stop()
const WORLDS={orbit:0,sea:1,stream:2,planet:3,sun:4};
// Each world: its dark color, its color, and its brightest points. Then the color of the soft light around it.
const INK={orbit:[[.05,.16,.62],[.30,.55,1],[1,.80,.52],[1,.60,.26]],sea:[[.02,.09,.56],[.16,.38,1],[.86,.94,1],[.10,.30,1]],stream:[[.02,.20,.34],[.16,.66,.78],[.88,1,.97],[.10,.52,.62]],planet:[[.03,.13,.42],[.34,.62,1],[1,.78,.46],[.20,.50,1]],sun:[[.34,.10,.01],[1,.52,.16],[1,.93,.80],[1,.50,.16]],gold:[[.36,.20,.03],[1,.74,.30],[1,.97,.86],[1,.68,.26]]};
const field=(c,{many=230000}={})=>{const calm=matchMedia('(prefers-reduced-motion:reduce)').matches,g=c.getContext('webgl',{alpha:false,antialias:false,depth:false});if(!g||g.isContextLost())return null;
{const i=g.getExtension('WEBGL_debug_renderer_info'),n=i?String(g.getParameter(i.UNMASKED_RENDERER_WEBGL)):'';if(/swiftshader|basic render|llvmpipe|software/i.test(n))return null}
const LIB=`precision highp float;uniform vec2 size,seat;uniform float T,M,U,stir,show,fly,open,aim;uniform int A,B;uniform vec4 calm;uniform vec2 lean;uniform vec3 KA[4],KB[4];
float h1(vec2 p){p=fract(p*vec2(.1031,.1030));p+=dot(p,p.yx+33.33);return fract((p.x+p.y)*p.x);}
float vn(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return mix(mix(h1(i),h1(i+vec2(1,0)),f.x),mix(h1(i+vec2(0,1)),h1(i+1.),f.x),f.y);}
float corona(float a){return .55+.45*cos(a+2.45)+.18*sin(a*3.+1.)+.10*sin(a*7.+T*.15);}
`;
const VS=LIB+`attribute vec4 s;uniform float dpr,run;uniform vec4 hit[3];varying vec3 ink;varying float lit;
#define TAU 6.2831853
// Where point s is in world k, from the middle of the window. x and y in points, z: how large it is, w: how bright. hot: which of its colors.
vec4 place(int k,vec4 s,out float hot){
  float w=size.x,h=size.y;vec2 p;float z=1.,b=1.;hot=0.;
  if(k==0){ // Orbits of the logo's own shape. The sun stands in one focus, and what is close to it is fast, as in the sky.
    float r=.40+1.75*pow(s.x,.82),band=.5+.5*sin(r*41.+sin(r*13.)*1.6);r+=.010*(s.y-.5)*(1.+r);float a=s.z*TAU+T*.085*pow(r,-1.5)*(1.+stir*5.);
    vec2 e=vec2(cos(a)*r+.42*r-.10,sin(a)*r*.715);p=vec2(e.x*.7071-e.y*.7071,-e.x*.7071-e.y*.7071)*U*.40+seat;
    float sun=exp(-length(p-seat)/(U*.30));b=(.05+.95*band*band)*(.30+.5*s.w+pow(s.w,24.)*3.)*(.55+1.8*sun)*exp(-r*.50)*.62;hot=clamp(.20+1.5*sun*s.w*s.w+.24*band,0.,1.);z=.8+.8*pow(s.w,24.);
  }else if(k==1){ // A sea at night. The light lies where the waves break.
    float Z=1.15+13.*s.y*s.y,X=(s.x-.5)*(1.7*w/h*Z+2.);float t=T*.42;
    vec2 q=vec2(X,Z);float n1=vn(mat2(.62,.28,-.30,.66)*q+vec2(t*.35,t*.5)),n2=vn(mat2(1.02,-.86,.88,1.0)*q+vec2(7.-t*.4,t*.65)),n3=vn(mat2(2.1,1.9,-2.,2.2)*q+vec2(t*.6,t));
    float r1=1.-abs(n1*2.-1.),r2=1.-abs(n2*2.-1.);float hh=.58*r1*r1+.24*r2*r2+.05*n3;
    p=vec2(X/Z*h*.80,h*.212+(1.02-hh*(1.+.5*stir))/Z*h*.62);float crest=pow(r1,4.)*.75+pow(r2,5.)*.6+n3*.12;float path=exp(-pow((p.x-aim*(.25+.75/Z))/(h*(.16+.42/Z)),2.));
    b=(.13+crest*1.35)*(.35+.65*s.w)*(.55+1.5*path)*smoothstep(14.5,7.,Z)*(.50+1.2/Z);hot=clamp(crest*.62+path*.22-.02,0.,1.);z=.85+.35/Z;
  }else if(k==2){ // A stream of threads, from the old place to the new one.
    float lane=floor(s.y*150.)/150.,v=.030+.050*h1(vec2(lane*971.3,3.7));float x=fract(s.x+run*v+lane*37.7)-.5;float q=x*1.25;
    float wide=.055+.62*q*q+.05*sin(q*5.+T*.2);float y=.345+.050*sin(q*4.2+T*.22+lane*1.1)+(lane-.5)*wide+.012*sin(q*16.+lane*40.+T*.7);
    p=vec2(q*w,y*h)+(vec2(s.z,s.w)-.5)*1.6;float glint=pow(.5+.5*sin(x*22.-run*1.6+lane*611.),14.);
    b=(.16+.60*pow(h1(vec2(lane*631.7,9.1)),3.)+1.5*glint)*(.4+.6*s.w)*smoothstep(.5,.34,abs(x))*.42;hot=clamp(.12+.75*glint+.3*s.w,0.,1.);z=.72+.5*glint;
  }else if(k==3){ // You fly over a planet at night. It comes towards you, with the lights of its cities.
    float R=2.05*h,cy=.5*h+R-.2*h,roll=T*.010;float f=fract(s.y+roll/.60),psi=f*.60,phi=(s.x-.5)*min(1.5,w/R*1.08);
    p=vec2(R*sin(phi),cy-R*cos(phi)*cos(psi));vec2 m=vec2(phi*17.,(psi-roll)*17.);float land=smoothstep(.47,.66,vn(m*.55+3.)*.62+vn(m*1.5)*.38);float cloud=pow(vn(m*vec2(.8,2.1)+11.),3.);float town=pow(vn(m*2.3+31.),5.)*pow(vn(mat2(6.1,3.9,-4.1,6.3)*m),3.)*land*16.;
    float rim=exp(-psi*9.);b=(.05+.20*cloud+.12*land+town*1.5*step(.45,s.z)+.85*rim*(.3+.7*exp(-phi*phi*18.)))*(.4+.7*s.w)*.42*smoothstep(0.,.03,f)*smoothstep(1.,.8,f);hot=town*step(.45,s.z)>.12?1.:clamp(.35+.3*rim+.2*cloud,0.,.62);z=.8+.3*min(town,1.);
  }else{ // The sun behind the moon.
    float R=U*.372,a=s.x*TAU,life=fract(s.y+T*(.050+.085*s.z)*(1.+stir*2.4)),rho=pow(life,1.5)*(.20+.52*s.z)*U*(1.+.55*stir);a+=.05*sin(rho/(U*.06)+s.w*6.)+T*.018;
    float ray=.5+.5*sin(a*29.+2.*sin(a*9.))*sin(a*13.+1.),K=max(corona(a),.12);p=vec2(cos(a),sin(a))*(R+rho)+vec2(0.,-.012*h);
    b=K*(.25+.95*ray)*exp(-rho/(U*(.055+.13*K)*(1.+stir)))*min(life*16.,1.)*(.4+.7*s.w)*(.30+.3*stir);hot=clamp(1.-rho/(U*.22)+.3*(s.w-.5),0.,1.);z=.8+.35*s.w;
  }
  return vec4(p,z,b);}
void main(){float ha,hb;vec4 a=place(A,s,ha),q=a;float hot=ha;vec3 k0=KA[0],k1=KA[1],k2=KA[2];float m=1.;
  if(M<1.){vec4 b=place(B,s,hb);float d=fract(s.w*7.13+s.x*3.7)*.42;m=smoothstep(d,d+.58,M);float mid=sin(m*3.14159);
    // On the way each one is blown a little aside, all of them in the same wind.
    vec2 wind=vec2(vn(b.xy/U*2.6+4.)-.5,vn(b.xy/U*2.6+19.)-.5)*U*.55*mid;q=mix(b,a,m);q.xy+=wind;q.w=mix(b.w,a.w,m)*(1.-.35*mid);hot=mix(hb,ha,m);k0=mix(KB[0],k0,m);k1=mix(KB[1],k1,m);k2=mix(KB[2],k2,m);}
  // A few never move with the others: the stars behind.
  if(s.y>.9955){float n=s.y*4000.;q=vec4((s.x-.5)*size.x,(s.z-.5)*size.y,.75+.7*pow(s.w,6.),(.28+1.0*pow(s.w,8.))*(.75+.25*sin(T*(.4+s.x)+n)));hot=.62;k2=vec3(.93,.95,1.);k1=vec3(.62,.72,1.);if(A==1||A==3)q.w*=1.-smoothstep(.10,.18,q.y/size.y);}
  float grow=mix(.16+.5*s.z*s.z,1.,open);q.xy=seat+(q.xy-seat)*grow;q.w*=smoothstep(0.,.5,open);
  vec2 p=q.xy+lean*(4.+18.*s.w*s.z);float near=0.;
  for(int i=0;i<3;i++){float o=hit[i].z;vec2 e=p-hit[i].xy;float l=length(e)/U,w=exp(-pow((l-o*.95)/.075,2.))*exp(-o*2.3)*hit[i].w;p+=e/(length(e)+1.)*w*U*.045;near+=w;}
  if(fly>0.){float k=exp(fly*(1.6+3.6*s.z));p*=k;q.z*=1.+1.6*fly*s.z;q.w*=(1.-smoothstep(.55,1.,fly))*(1.+2.*fly);}
  vec2 e=abs(p-calm.xy)/max(calm.zw,vec2(1.));float quiet=1.-.90*exp(-pow(dot(e,e),2.)*.55)*(1.-fly);
  lit=q.w*quiet*show*(1.+2.2*near);ink=hot<.5?mix(k0,k1,hot*2.):mix(k1,k2,hot*2.-1.);
  gl_Position=vec4(p/size*vec2(2,-2),0,1);gl_PointSize=max(1.35,q.z*1.45*dpr);if(lit<.004)gl_Position=vec4(3,3,3,1);}`;
const FS=`precision mediump float;varying vec3 ink;varying float lit;void main(){vec2 d=gl_PointCoord*2.-1.;float o=exp(-dot(d,d)*1.5)*lit;gl_FragColor=vec4(ink*o,1.);}`;
// The soft light around it. Without a little noise it would show as steps.
const GLOW=LIB+`uniform float dpr;
vec3 soft(int k,vec2 p,vec3 c){float w=size.x,h=size.y;if(k==0){float d=length(p-seat)/U;return vec3(.03,.10,.42)*.42*exp(-d*2.1)+c*.13*exp(-d*24.);}
if(k==1){float y=(p.y-h*.212)/h;float o=exp(-abs(y)*(y<0.?17.:60.))*exp(-pow(p.x/(w*.36),2.));return c*o*.40+vec3(.75,.88,1.)*exp(-abs(y)*420.)*exp(-pow(p.x/(w*.22),2.))*.42+c*.05*exp(-abs(y)*4.);}
if(k==2){float q=p.x/w,y=(p.y/h-.345-.050*sin(q*4.2+T*.22+.5))/(.09+.62*q*q);return c*.17*exp(-y*y*2.2)+c*.05*exp(-y*y*.25);}
if(k==3){float R=2.05*h,cy=.5*h+R-.2*h,d=(length(p-vec2(0.,cy))-R)/h,x=exp(-pow(p.x/(w*.34),2.));return d>0.?c*(.62*exp(-d*85.)+.24*exp(-d*17.))*(.18+.82*x)+vec3(.85,.95,1.)*.75*exp(-d*520.)*x:c*(.30*exp(d*26.)+.03)*(.15+.85*x);}
vec2 q=p-vec2(0.,-.012*h);float R=U*.372,a=atan(q.y,q.x),d=(length(q)-R)/U,K=max(corona(a),.10);return d>0.?c*K*(1.05*exp(-d*30./(1.+stir))+.30*exp(-d*7.5/(1.+stir)))*(1.+.5*stir)+vec3(1.,.95,.86)*K*K*.8*exp(-d*170.):c*K*.55*exp(d*150.);}
void main(){vec2 p=(gl_FragCoord.xy/dpr-size*.5)*vec2(1,-1)-lean*6.;p/=exp(fly*2.4);vec3 c=soft(A,p,KA[3])*open;if(M<1.)c=mix(soft(B,p,KB[3]),c,smoothstep(.12,.95,M));vec2 e=abs(p-calm.xy)/max(calm.zw,vec2(1.));c*=1.-.72*exp(-pow(dot(e,e),2.)*.55);
c*=show*(1.-smoothstep(0.,.7,fly));c+=(h1(gl_FragCoord.xy+fract(T)*61.)-.5)*.0072*min(1.,max(c.r,max(c.g,c.b))*24.);c=max(c,0.);gl_FragColor=vec4(c,1.);}`;
const part=(k,t)=>{const s=g.createShader(k);g.shaderSource(s,t);g.compileShader(s);if(!g.getShaderParameter(s,g.COMPILE_STATUS)&&!g.isContextLost())console.error(g.getShaderInfoLog(s));return s},make=(v,f)=>{const p=g.createProgram();if(!p)return null;g.attachShader(p,part(g.VERTEX_SHADER,v));g.attachShader(p,part(g.FRAGMENT_SHADER,f));g.bindAttribLocation(p,0,'s');g.linkProgram(p);if(!g.getProgramParameter(p,g.LINK_STATUS))return null;const at={};return{p,u:n=>at[n]??=g.getUniformLocation(p,n)}};
const dots=make(VS,FS),glow=make('attribute vec4 s;void main(){gl_Position=vec4(s.xy,0,1);}',GLOW);if(!dots||!glow)return null;
// The same field every time: nobody should get a bad one.
let seed=20270101;const dice=()=>{seed=seed+0x6D2B79F5|0;let t=Math.imul(seed^seed>>>15,1|seed);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296},D0=new Float32Array(many*4);for(let i=0;i<D0.length;i++)D0[i]=dice();
const buf=d=>{const b=g.createBuffer();g.bindBuffer(g.ARRAY_BUFFER,b);g.bufferData(g.ARRAY_BUFFER,d,g.STATIC_DRAW);return b},DOTS=buf(D0),PAGE=buf(new Float32Array([-1,-1,0,0,3,-1,0,0,-1,3,0,0]));g.enableVertexAttribArray(0);g.enable(g.BLEND);g.disable(g.DEPTH_TEST);
let W=1,H=1,dpr=1,count=many,most=2,now='orbit',was='orbit',inkA=INK.orbit,inkB=INK.orbit,mix=1,mixT=1,stop=false,asleep=false,raf=0,last=0,time=40,run=40,long=0,lx=0,ly=0,mx=0,my=0,stirred=0;const hits=[],ways={};
const val={show:0,fly:0,sx:0,sy:0,open:1,aim:0,cx:0,cy:0,cw:1,ch:1};
const F={stir:0,get slow(){return count<many*.4},get at(){return now},get count(){return count},
to(k,secs=1.7,ink=k){if(!(k in WORLDS))return;const same=k===now;if(mix<.5&&!same)was=was;else if(!same||INK[ink]!==inkA){was=now;inkB=inkA}now=k;inkA=INK[ink]||INK[k];mix=calm?1:same&&inkA===inkB?1:Math.min(mix<1&&!same?.12:0,.12);mixT=secs;F.wake()},
go(to,secs=1){const n=performance.now();for(const k in to)ways[k]={a:val[k],b:to[k],n,s:calm?1:secs*1000};F.wake()},
show(v,secs=1){F.go({show:v},secs)},fly(secs=1.5){F.go({fly:1},secs)},home(){delete ways.fly;val.fly=0;F.wake()},
set calm(z){const t={cx:z[0]-innerWidth/2,cy:z[1]-innerHeight/2,cw:z[2]/2,ch:z[3]/2};if(val.cw===1)Object.assign(val,t);else F.go(t,1)},
open(secs=2.2){val.open=0;F.go({open:1},secs)},aim(x,secs=.9){F.go({aim:x-innerWidth/2},secs)},seat(x,y,secs=0){F.go({sx:x-innerWidth/2,sy:y-innerHeight/2},secs)},touch(x,y,p=1){if(calm)return;if(hits.length>2)hits.shift();hits.push([x-innerWidth/2,y-innerHeight/2,0,p]);F.wake()},lean(x,y){mx=-x;my=y},
wake(){asleep=false;if(!raf&&!stop){last=0;raf=requestAnimationFrame(draw)}},sleep(){asleep=true},stop(){stop=true;cancelAnimationFrame(raf);g.getExtension('WEBGL_lose_context')?.loseContext()}};
const size=()=>{W=innerWidth;H=innerHeight;dpr=Math.min(devicePixelRatio||1,most);c.width=Math.max(2,Math.round(W*dpr));c.height=Math.max(2,Math.round(H*dpr))};size();addEventListener('resize',()=>{if(!stop){size();F.wake()}});
const ease=x=>x<.5?4*x*x*x:1-Math.pow(-2*x+2,3)/2;
function draw(at){raf=0;if(stop||asleep)return;const gap=last?at-last:16.7,dt=Math.min(.05,gap/1000);last=at;
for(const k in ways){const w=ways[k],x=Math.min(1,(performance.now()-w.n)/w.s);val[k]=w.a+(w.b-w.a)*(k==='fly'?x*x*(1.6-.6*x):k==='open'?1-Math.pow(1-x,4):ease(x));if(x>=1)delete ways[k]}
stirred+=(F.stir-stirred)*(1-Math.exp(-dt*3.4));if(!calm){time+=dt;run+=dt*(1+stirred*8)}if(mix<1)mix=Math.min(1,mix+dt/mixT);const q=1-Math.exp(-dt*2.6);lx+=(mx-lx)*q;ly+=(my-ly)*q;for(const h of hits)h[2]+=dt;while(hits.length&&hits[0][2]>2)hits.shift();
// A computer that is slow for a while gets fewer points, and coarser ones. Nothing about the picture says so.
long=gap>30&&gap<400?long+1:Math.max(0,long-.3);if(long>9){long=0;if(most>1&&devicePixelRatio>1){most=1;size()}else if(count>many*.2)count=Math.round(count*.6)}
g.viewport(0,0,c.width,c.height);g.clearColor(5/255,6/255,7/255,1);g.clear(g.COLOR_BUFFER_BIT);if(val.show>.002){const H3=new Float32Array(12);hits.forEach((h,i)=>H3.set(h,i*4));
for(const P of[glow,dots]){g.useProgram(P.p);const u=P.u;g.uniform2f(u('size'),W,H);g.uniform2f(u('seat'),val.sx,val.sy);g.uniform1f(u('open'),val.open);g.uniform1f(u('aim'),val.aim);g.uniform1f(u('run'),run);g.uniform1f(u('T'),time);g.uniform1f(u('M'),mix);g.uniform1f(u('U'),Math.max(Math.min(H,W*.72),Math.min(760*H/innerHeight,W*.9)));g.uniform1f(u('stir'),stirred);g.uniform1f(u('show'),val.show);g.uniform1f(u('fly'),val.fly);g.uniform1i(u('A'),WORLDS[now]);g.uniform1i(u('B'),WORLDS[was]);g.uniform4f(u('calm'),val.cx,val.cy,val.cw,val.ch);g.uniform2f(u('lean'),lx,ly);g.uniform3fv(u('KA'),inkA.flat());g.uniform3fv(u('KB'),inkB.flat());g.uniform1f(u('dpr'),dpr);
if(P===glow){g.blendFunc(g.ONE,g.ONE);g.bindBuffer(g.ARRAY_BUFFER,PAGE);g.vertexAttribPointer(0,4,g.FLOAT,false,0,0);g.drawArrays(g.TRIANGLES,0,3)}
else{g.uniform4fv(u('hit'),H3);g.bindBuffer(g.ARRAY_BUFFER,DOTS);g.vertexAttribPointer(0,4,g.FLOAT,false,0,0);g.drawArrays(g.POINTS,0,count)}}}
if(document.hidden||calm&&!Object.keys(ways).length)return;raf=requestAnimationFrame(draw)}
document.addEventListener('visibilitychange',()=>{if(!document.hidden&&!asleep)F.wake()});F.wake();return F};
