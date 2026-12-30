// A black hole the way it would really look: light runs around it in curves, so you see the disc behind it over the top and once more
// from below, and a thin ring where light went all the way around. The curves are worked out once, as a table, so each picture only looks them up.
//   const B=hole(canvas,{ready})   gives nothing back when it can't be drawn
//   B.size(w,h,r)   B.draw({far,above,around,roll,zoom,sx,sy,light,calm,wx,wy,ww,wh,open,solid},t)   open: only a round part of it, this far from its middle. solid: 0 lets what is behind show where the sky is empty. far: 1 is its edge. zoom: how wide you see, in heights of the page
//   B.shadow(far,zoom)   how large the black in the middle is, as a part of the page's height
const HOLE=(()=>{const EDGE=1.5*Math.sqrt(3),MOST=70,NB=512,NP=512,FULL=10.2;
const HEAD=`#version 300 es
precision highp float;precision highp int;
uniform vec4 V,E,C,Z,M;uniform vec3 R,O,F;uniform float S;uniform sampler2D rays,start,disc,sky;out vec4 o;
const float BC=${EDGE},MOST=${MOST}.,FULL=${FULL},IN=2.75,OUT=12.5;
float dice(uint n){n=(n<<13u)^n;n=n*(n*n*15731u+789221u)+1376312589u;return float(n&0x7fffffffu)/2147483647.;}
float grain(ivec2 p,int k){uint n=uint(p.x)*374761393u+uint(p.y)*668265263u+uint(k)*2246822519u;n=(n^(n>>13))*1274126177u;n^=n>>16;n*=2654435769u;return float((n^(n>>15))&0xffffffu)/16777215.;}
`,FULLV=`#version 300 es
void main(){vec2 k=vec2((gl_VertexID<<1)&2,gl_VertexID&2);gl_Position=vec4(k*2.-1.,0,1);}`,
// The gas of the disc, unrolled: around is x, outwards is y. Long threads, because the inside runs faster than the outside.
DISC=HEAD+`float ns(vec2 p,int k,int per){ivec2 i=ivec2(floor(p));vec2 f=p-floor(p);f=f*f*(3.-2.*f);int a=((i.x%per)+per)%per,b=(a+1)%per;return mix(mix(grain(ivec2(a,i.y),k),grain(ivec2(b,i.y),k),f.x),mix(grain(ivec2(a,i.y+1),k),grain(ivec2(b,i.y+1),k),f.x),f.y);}
void main(){vec2 p=gl_FragCoord.xy/vec2(2048,512);float a=0.,w=.5,t=0.,b=0.;int n=5;float up=9.;for(int i=0;i<6;i++){float v=ns(vec2(p.x*float(n),p.y*up+float(i)*7.3),i,n);a+=v*w;b+=(1.-abs(2.*ns(vec2(p.x*float(n*2)+.5,p.y*up*2.1+3.),i+9,n*2)-1.))*w;t+=w;w*=.62;n*=2;up*=1.9;}o=vec4(a/t,b/t,0,1);}`,
// What lies far behind: a band of stars and dust in Aphelion's colors, all the way around.
SKY=HEAD+`float ns(vec3 p,int k){ivec3 i=ivec3(floor(p));vec3 f=p-floor(p);f=f*f*(3.-2.*f);float v=0.;for(int j=0;j<8;j++){ivec3 c=ivec3(j&1,(j>>1)&1,j>>2);vec3 g=mix(1.-f,f,vec3(c));v+=g.x*g.y*g.z*grain(ivec2(i.x+c.x+(i.z+c.z)*131,i.y+c.y),k);}return v;}
float fbm(vec3 p,int k){float s=0.,w=.5;for(int i=0;i<6;i++){s+=w*ns(p,k+i);p=p*2.03+7.1;w*=.52;}return s;}
void main(){vec2 p=gl_FragCoord.xy/vec2(1024,512);float a=p.x*6.2831853,h=(p.y-.5)*3.1415927;vec3 v=vec3(cos(h)*cos(a),sin(h),cos(h)*sin(a));vec3 n=normalize(vec3(.32,.86,.38));
float y=dot(v,n)+(fbm(v*2.1+5.,3)-.5)*.34,band=exp(-y*y*26.),core=exp(-pow(length(v-normalize(cross(n,vec3(.2,.1,1)))),2.)*1.6),c=fbm(v*4.2+11.,20),d=fbm(v*7.5+31.,40);
float dust=smoothstep(.42,.72,d)*exp(-y*y*90.);vec3 l=(vec3(.10,.21,.62)*(.35+1.5*c*c)+vec3(1.,.60,.32)*core*1.25+vec3(.9,.12,.30)*pow(c,5.)*2.4)*band*(1.-.86*dust);o=vec4(sqrt(min(l*.62,1.)),1);}`,
SHOW=HEAD+`float cube(float x){return sign(x)*pow(abs(x),1./3.);}
float look(float x,float ph){return texture(rays,vec2(x,ph/FULL)).r;}
/// Single stars, by the direction the light came from. wide: how much of the sky one dot of the screen covers there.
vec3 stars(vec3 v,float wide){vec3 a=abs(v),s=vec3(0);float m=max(a.x,max(a.y,a.z));int f=a.x==m?(v.x>0.?0:1):a.y==m?(v.y>0.?2:3):(v.z>0.?4:5);vec2 q=(f<2?v.yz:f<4?v.zx:v.xy)/m;
for(int k=0;k<2;k++){float N=k==0?26.:9.;vec2 g=(q*.5+.5)*N;ivec2 i=ivec2(floor(g));float h=grain(i,f*7+k*50),x=grain(i,f*7+k*50+1),y=grain(i,f*7+k*50+2),e=grain(i,f*7+k*50+3);
vec2 d=(g-vec2(i)-.18-.64*vec2(x,y))*2./N/(1.+dot(q,q)*.35);float size=max(wide*.62,.00045+(k==0?.0004:.0009)*e),l=(k==0?.55*h*h*h+.05:.25+.75*h*h)*min(1.,pow(wide*1.1/size,1.2));
s+=l*exp(-dot(d,d)/(size*size))*(e<.5?vec3(.72,.84,1.):e<.8?vec3(1.,.90,.78):vec3(1.));}return s;}
vec3 trace(vec2 px,float dot_){vec3 d=normalize(R*px.x+O*px.y+F*V.z),P=E.xyz;float r0=E.w,dr=dot(d,P),dt=sqrt(max(1.-dr*dr,1e-10));vec3 T=(d-dr*P)/dt;
float b=r0*dt/sqrt(max(1.-1./r0,1e-4)),c=b<BC?-cube(1.-b/BC):cube((b-BC)/(MOST-BC)),x=clamp(c*.5+.5,0.,1.),at=x*${NB}.-.5;int i=int(floor(at));
vec4 A=mix(texelFetch(start,ivec2(clamp(i,0,${NB-1}),0),0),texelFetch(start,ivec2(clamp(i+1,0,${NB-1}),0),0),fract(at));
float first=atan(-P.y,T.y);if(first<0.)first+=3.14159265;vec3 col=vec3(0);float T_=1.;
if(dr<0.)for(int k=0;k<2;k++){float ph=first+float(k)*3.14159265,all=A.x+ph;if(all>FULL-.1)break;float u=look(x,all);if(u>1.05)break;if(u<-.02)break;if(u<=1./OUT||u>=1./IN)continue;
float r=1./u,g=(r-IN)/(OUT-IN);vec3 q=P*cos(ph)+T*sin(ph);float turn=atan(q.z,q.x)/6.2831853,w=.62*pow(r/IN,-1.5),t=M.x*.045+3.,l=clamp(log2(max(1.,(r0+r)/V.z*60.)),0.,5.);
// The gas winds up more and more, so there are two of it, and one fades in while the other starts over.
float a1=fract(t),a2=fract(t+.5);vec2 n1=textureLod(disc,vec2(turn+(a1-.5)*w*3.2,g*.9+.03),l).rg,n2=textureLod(disc,vec2(turn+.37+(a2-.5)*w*3.2,g*.9+.03),l).rg,n=mix(n1,n2,abs(a1*2.-1.));
float gas=smoothstep(.22,.80,n.x*.62+n.y*.46),rim=smoothstep(0.,.045,g)*pow(1.-g,1.35),heat=pow(IN/r,1.55);
// What comes towards you is brighter. The film left that away; a part of it is here.
float bz=b*dot(cross(P,T),vec3(0,1,0)),shift=sqrt(max(1.-1.5/r,.02))/max(.25,1.+sqrt(.5/(r*r*r))*bz);shift=pow(shift,2.1);
vec3 ink=mix(vec3(1.,.27,.07),mix(vec3(1.,.55,.21),vec3(1.,.87,.68),smoothstep(.46,.95,heat*sqrt(shift))),smoothstep(.10,.52,heat*sqrt(shift)));
col+=T_*ink*(.16+1.55*gas*gas)*rim*heat*shift*3.1;T_*=1.-min(.97,rim*(.40+.95*gas));if(T_<.02)break;}
// Light that went around more than once makes a ring thinner than a dot. Looked up it would fall apart into dashes, so it is drawn as a line.
if(dr<0.){float bz=b*dot(cross(P,T),vec3(0,1,0)),wide=max(dot_*r0/sqrt(max(1.-1./r0,1e-4))*.75,.0035),e=(b-BC*1.0022)/wide,side=pow(.79/max(.25,1.+.135*bz),2.1);col+=T_*exp(-e*e)*vec3(1.,.80,.58)*min(side,1.6)*.62*min(1.,.02/wide+.35);}
if(dr>=0.){vec3 v=d;vec2 uv=vec2(atan(v.z,v.x)/6.2831853,asin(clamp(v.y,-1.,1.))/3.1415927+.5);vec3 s=textureLod(sky,uv,0.).rgb;return col+s*s*M.y+stars(v,dot_)*M.y;}
if(A.y>0.){float e=A.y-A.x;vec3 v=P*cos(e)+T*sin(e);v=normalize(v);float big=max(1.,abs(A.w));vec2 uv=vec2(atan(v.z,v.x)/6.2831853,asin(clamp(v.y,-1.,1.))/3.1415927+.5);vec3 s=textureLod(sky,uv,0.).rgb;col+=T_*smoothstep(.004,.03,b/BC-1.)*(s*s*M.y+stars(v,dot_)*M.y*1.2);}
return col;}
void main(){vec2 px=gl_FragCoord.xy-V.xy/2.-C.xy;float seen=M.w>0.?1.-smoothstep(.45,1.,length(px)/M.w):1.;if(seen<=0.){o=vec4(0);return;}float one=1./V.z,b=length(px)/V.z*E.w/sqrt(max(1.-1./E.w,1e-4));vec3 c;
// Right at the ring everything is thinner than a dot, so there each dot is looked at four times.
if(b>2.2&&b<3.6&&E.w<60.){c=vec3(0);for(int i=0;i<4;i++)c+=min(trace(px+vec2(float(i&1)*.5-.25,float(i>>1)*.5-.25),one),vec3(2.4));c/=4.;}else c=trace(px,one);
c*=C.z;vec2 q=abs(gl_FragCoord.xy-V.xy/2.-Z.xy)/max(Z.zw,vec2(1));c*=1.-C.w*(1.-smoothstep(.3,1.9,length(q*q)));
c=1.-exp(-c*1.25);c=mix(c,vec3(dot(c,vec3(.25,.6,.15))),-.08);c=pow(max(c,0.),vec3(1./2.05));uvec2 g=uvec2(gl_FragCoord.xy);c+=(dice(g.x+g.y*4099u)-.5)/255.;c=max(c,vec3(8,9,10)/255.*(1.-M.z));if(S<1.)seen*=max(S,max(smoothstep(BC*1.02,BC*.99,b),smoothstep(.05,.42,max(c.r,max(c.g,c.b)))));o=vec4(c*seen,seen);}`;
/// How the light runs: u is one over the distance, for each way it can come in and each angle around the hole. And how far around it goes in all.
/// A few rays at a time, so that nothing on the page stops for it.
function table(done){const U=new Float32Array(NB*NP),whole=new Float32Array(NB),h=FULL/NP/2,f=u=>-u+1.5*u*u;let i=0;(function some(){const t0=performance.now();for(;i<NB;i++){if(performance.now()-t0>3)return setTimeout(some,6);const y=-1+2*(i+.5)/NB,b=Math.max(.02,y<0?EDGE*(1+y*y*y):EDGE+(MOST-EDGE)*y*y*y);let u=0,v=1/b,end=0;
for(let j=0;j<NP;j++){U[j*NB+i]=end?end:u;if(end)continue;for(let s=0;s<2&&!end;s++){const was=u,a1=f(u),b1=v,a2=f(u+h/2*b1),b2=v+h/2*a1,a3=f(u+h/2*b2),b3=v+h/2*a2,a4=f(u+h*b3),b4=v+h*a3;u+=h/6*(b1+2*b2+2*b3+b4);v+=h/6*(a1+2*a2+2*a3+a4);
if(u>1.3)end=1.3;else if(u<0){whole[i]=(j+s/2)*2*h+h*was/(was-u);end=-.3}}}}done(U,whole)})()}
return{EDGE,MOST,NB,NP,FULL,FULLV,DISC,SKY,SHOW,table}})();
function hole(canvas,{ready=()=>{}}={}){if(!chip())return null;const g=canvas.getContext('webgl2',{antialias:false,alpha:true,depth:false,powerPreference:'low-power'});if(!g)return null;const T=g.TEXTURE_2D,X=HOLE,{NB,NP}=X,par=g.getExtension('KHR_parallel_shader_compile');
const make=f=>{const p=g.createProgram();for(const[t,s]of[[g.VERTEX_SHADER,X.FULLV],[g.FRAGMENT_SHADER,f]]){const o=g.createShader(t);if(!o)continue;g.shaderSource(o,s);g.compileShader(o);g.attachShader(p,o)}g.linkProgram(p);return p},P=[make(X.DISC),make(X.SKY),make(X.SHOW)];
let up=false,dead=false,at={},U,whole,W=1,H=1,k=1,was=0;const first=new Float32Array(NB*4);
const tex=(n,t,a,b)=>{g.activeTexture(g.TEXTURE0+n);g.bindTexture(T,t);g.texParameteri(T,g.TEXTURE_MIN_FILTER,a);g.texParameteri(T,g.TEXTURE_MAG_FILTER,a===g.NEAREST?a:g.LINEAR);g.texParameteri(T,g.TEXTURE_WRAP_S,b);g.texParameteri(T,g.TEXTURE_WRAP_T,g.CLAMP_TO_EDGE)};
const paint=(p,w,h,t)=>{const f=g.createFramebuffer();g.bindFramebuffer(g.FRAMEBUFFER,f);g.framebufferTexture2D(g.FRAMEBUFFER,g.COLOR_ATTACHMENT0,T,t,0);g.viewport(0,0,w,h);g.useProgram(p);g.drawArrays(g.TRIANGLES,0,3);g.bindFramebuffer(g.FRAMEBUFFER,null);g.deleteFramebuffer(f)};
(function wait(){if(dead)return;for(const p of P)if(par&&!g.getProgramParameter(p,par.COMPLETION_STATUS_KHR))return setTimeout(wait,16);for(const p of P)if(!g.getProgramParameter(p,g.LINK_STATUS)){if(!g.isContextLost())console.error('hole',g.getProgramInfoLog(p),...g.getAttachedShaders(p).map(s=>g.getShaderInfoLog(s)));return}
X.table((u,l)=>{if(dead||g.isContextLost())return;U=u;whole=l;g.bindVertexArray(g.createVertexArray());const t=[0,1,2,3].map(()=>g.createTexture());
tex(0,t[0],g.LINEAR,g.CLAMP_TO_EDGE);g.texImage2D(T,0,g.R16F,NB,NP,0,g.RED,g.FLOAT,U);tex(1,t[1],g.NEAREST,g.CLAMP_TO_EDGE);g.texImage2D(T,0,g.RGBA32F,NB,1,0,g.RGBA,g.FLOAT,first);
tex(2,t[2],g.LINEAR_MIPMAP_LINEAR,g.REPEAT);g.texStorage2D(T,7,g.RGBA8,2048,512);paint(P[0],2048,512,t[2]);g.activeTexture(g.TEXTURE2);g.generateMipmap(T);tex(3,t[3],g.LINEAR,g.REPEAT);g.texStorage2D(T,1,g.RGBA8,1024,512);paint(P[1],1024,512,t[3]);
g.useProgram(P[2]);for(const n of['S','V','E','C','Z','M','R','O','F','rays','start','disc','sky'])at[n]=g.getUniformLocation(P[2],n);['rays','start','disc','sky'].forEach((n,i)=>g.uniform1i(at[n],i));up=true;ready()})})();
/// For where you are now: how far around each ray already is when it reaches you.
const reach=far=>{const u0=1/far;for(let i=0;i<NB;i++){let j=0,a=0,b=NP-1;
// It only gets closer until the middle of its way.
if(whole[i])b=Math.min(b,Math.floor(whole[i]/2/X.FULL*NP));if(U[b*NB+i]<=u0)a=b;else while(b-a>1){const m=a+b>>1;if(U[m*NB+i]<u0)a=m;else b=m}
j=a;const x=U[j*NB+i],y=U[Math.min(NP-1,j+1)*NB+i],f=y>x?Math.min(1,Math.max(0,(u0-x)/(y-x))):0;first[i*4]=(j+f+.5)/NP*X.FULL;first[i*4+1]=whole[i]?whole[i]+.5/NP*X.FULL:-1}g.activeTexture(g.TEXTURE1);g.texSubImage2D(T,0,0,0,NB,1,g.RGBA,g.FLOAT,first)};
return{get up(){return up},gl:g,size(w,h,r){W=w;H=h;k=r;canvas.width=Math.max(1,Math.round(w*r));canvas.height=Math.max(1,Math.round(h*r))},shadow:(far,zoom)=>{const s=X.EDGE*Math.sqrt(Math.max(0,1-1/far))/far;return far<=1.5||s>=1?9:zoom*Math.tan(Math.asin(s))},
draw(s,t){if(!up||dead||g.isContextLost())return;const c=Math.cos(s.above),q=[c*Math.sin(s.around),Math.sin(s.above),c*Math.cos(s.around)],f=q.map(v=>-v),r=[Math.cos(s.around),0,-Math.sin(s.around)],u=[r[1]*f[2]-r[2]*f[1],r[2]*f[0]-r[0]*f[2],r[0]*f[1]-r[1]*f[0]],a=Math.cos(s.roll||0),b=Math.sin(s.roll||0),w=canvas.width,h=canvas.height;
if(was!==s.far)reach(was=s.far);g.viewport(0,0,w,h);g.useProgram(P[2]);g.uniform4f(at.V,w,h,s.zoom*H*k,k);g.uniform4f(at.E,...q,s.far);g.uniform4f(at.C,s.sx*k-w/2,h/2-s.sy*k,s.light??1,s.calm||0);g.uniform4f(at.Z,(s.wx??W/2)*k-w/2,h/2-(s.wy??H/2)*k,(s.ww||1)/2*k,(s.wh||1)/2*k);g.uniform1f(at.S,s.solid??1);g.uniform4f(at.M,t,s.sky??1,s.black||0,(s.open||0)*k);
g.uniform3f(at.R,...r.map((v,i)=>v*a+u[i]*b));g.uniform3f(at.O,...u.map((v,i)=>v*a-r[i]*b));g.uniform3f(at.F,...f);g.drawArrays(g.TRIANGLES,0,3)},stop(){dead=true;g.getExtension('WEBGL_lose_context')?.loseContext()}}}
