// The pictures behind the home screen. Each is a small program for the graphics chip, so there is nothing to download
// and they can move with the music. T is time, E how much is playing (0 to 1), M the mouse, and A, B, C the light of the hour.
// The galaxy has a file of its own.
const SCENES={galaxy:['Galaxy',1],water:['Water',.62],field:['Field',.8],silk:['Silk',.42],picture:['Your picture',1]},GLSL={};
const HEAD=`precision highp float;uniform vec2 R,M,O;uniform float T,E;uniform vec2 I;uniform sampler2D X;uniform vec3 A,B,C;
// The music: V and W are its six bars from low to high, K its beat, low and high sounds and how loud this part is, and F the waves its beats send out.
uniform vec3 V,W;uniform vec4 K,Q,F;
float band(float x){x=clamp(x,0.,5.);return dot(V,max(1.-abs(x-vec3(0,1,2)),0.))+dot(W,max(1.-abs(x-vec3(3,4,5)),0.));}
float ripple(float r){vec4 k=(r-Q)/11.;return dot(exp(-k*k),F);}
float h(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float n(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(h(i),h(i+vec2(1,0)),f.x),mix(h(i+vec2(0,1)),h(i+1.),f.x),f.y);}
float fb(vec2 p){float a=.5,s=0.;for(int i=0;i<4;i++){s+=a*n(p);p=mat2(1.6,1.2,-1.2,1.6)*p;a*=.5;}return s;}
// The light of the hour, kept strong enough to see by.
vec3 lamp(){return mix(B*2.7,vec3(.36,.39,.45),.55);}
void done(vec3 c){c+=(h(gl_FragCoord.xy+fract(T))-.5)/170.;gl_FragColor=vec4(pow(max(c,0.),vec3(.88)),1.);}
`;
GLSL.water=`float tall(float i,float k){float w=sin(i*.31+T*.10+k)*sin(i*.113-T*.07+1.3+k*2.);float b=sin(i*1.7+T*(.4+E*1.5)+k)*sin(i*.9-T*.3);return .22+2.1*pow(abs(w),1.35)*(1.+E*.18)+(.26+E*.75)*b*b*(.5+abs(w))+band(abs(i)*.42)*(1.35+.55*sin(i*2.1+k))+ripple(abs(i)*9.)*.35;}
vec3 bars(vec3 o,vec3 d,float z,float g,float k){float t=(z-o.z)/d.z;vec3 p=o+d*t;float x=p.x/g,i=floor(x),f=abs(fract(x)-.5)*g;float H=tall(i,k),e=.012*t*.12+.006;
 float w=smoothstep(.165+e,.165-e,f)*smoothstep(H+.05,H-.05,p.y)*step(0.,p.y);float v=clamp(p.y/max(H,.01),0.,1.);float halo=exp(-max(f-.165,0.)*5.)*exp(-max(p.y,0.)*.8)*.10*smoothstep(-.05,.12,p.y);return(mix(B,B*.10,v)*w+B*halo)*exp(-p.x*p.x*.006);}
vec3 rows(vec3 o,vec3 d){return d.z<-.02?bars(o,d,-13.,1.55,2.4)*.34+bars(o,d,-5.5,.92,0.):vec3(0);}
vec3 sky(vec3 o,vec3 d){float y=max(d.y,0.),x=d.x/max(-d.z,.05);vec3 c=mix(vec3(.013,.020,.034),vec3(.005,.007,.011),smoothstep(0.,.5,y));c+=A*exp(-y*7.5)*exp(-x*x*1.2)*(1.+E*.25);c+=C*exp(-y*5.)*exp(-pow(x+1.1,2.)*2.);
 return c+rows(o,d);}
// The clock as a picture: I says where it stands and how large it is.
float ink(vec2 p,float l){p.x-=I.x;p/=I.y;vec2 u=vec2(p.x/2.3+.5,(p.y+.035)/1.15);vec2 i=step(vec2(0),u)*step(u,vec2(1));return texture2D(X,clamp(u,.004,.996),l).a*i.x*i.y;}
void main(){vec2 u=((gl_FragCoord.xy+O)*2.-R)/min(R.y,R.x/1.12);u.y-=.25;vec3 o=vec3(M.x*.45,.42+M.y*.10,3.6),d=normalize(vec3(u.x*.5-M.x*.125,u.y*.5+.015-M.y*.0278,-1.));
 vec3 c;if(d.y>=-.002)c=sky(o,d);else{float t=-o.y/d.y;vec3 p=o+d*t;vec2 v=p.xz*vec2(1.1,2.6)+vec2(T*.05,T*(.16+E*.05));float e=.02,a=fb(v),bx=fb(v+vec2(e,0)),by=fb(v+vec2(0,e)),q=(.10+E*.03)/(1.+t*.10);
  vec3 N=normalize(vec3((a-bx)/e*q*.35,1.,(a-by)/e*q)),r=reflect(d,N);r.y=abs(r.y);float F=.17+.83*pow(1.-max(dot(-d,N),0.),4.);vec3 s=sky(p,r);
  if(p.z>0.&&r.z<0.){vec3 g=p-r*(p.z/r.z);s+=ink(g.xy,1.+p.z*1.2)*vec3(.80,.83,.88)*exp(-g.y*1.2)*.8;}
  c=s*F+vec3(.003,.005,.009)+rows(o,d);c=mix(c,sky(o,d),smoothstep(-.012,-.002,d.y));}
 done(c);}`;
// Blocks to the horizon, rising in slow hills. The ray walks from block to block; how much of one it grazes softens the edges.
GLSL.field=`float up(vec2 i){float w=sin(i.x*.44+T*.17)*sin(i.y*.40-T*.12+1.)+.5*sin(i.x*.21-i.y*.27+T*.08);w=max(w-.10,0.);float b=sin(i.x*1.3+T*(.5+E*1.8))*sin(i.y*1.1-T*(.4+E*1.5));float d=length(i-vec2(0,-T*.20-10.));return .10+w*w*1.75*(1.+E*.3)+b*b*(.08+E*.36)+ripple(d*7.)*1.15+band(d*.55)*.55*(.6+.4*sin(i.x*2.3+i.y*1.7));}
void main(){vec2 u=((gl_FragCoord.xy+O)*2.-R)/R.y;vec3 L=lamp()*(1.+K.x*.35),o=vec3(M.x*.5,3.7,-T*.20),d=normalize(vec3(u.x*.80-M.x*.03,(u.y-.60)*.74+M.y*.02,-1.));
float y=u.y-.60;vec3 back=vec3(.004,.006,.011)+A*(.75*exp(-abs(y)*8.)+.42*exp(-abs(y)*2.4))*exp(-u.x*u.x*.10),c=vec3(0);float a=0.,far=1.;
if(d.y<-.004){float t=max((o.y-2.8)/-d.y,0.);vec2 p=o.xz+d.xz*t,s=sign(d.xz),q=1./max(abs(d.xz),1e-4),i=floor(p),e=(s*(i-p)+s*.5+.5)*q+t;vec3 m=1./d;
for(int n=0;n<46;n++){float H=up(i);vec3 w=vec3(i.x+.5,H*.5-.5,i.y+.5),b=vec3(.415,H*.5+.5,.415),k=(o-w)*m,z=abs(m)*b,x=-k-z,v=-k+z;float N=max(max(x.x,x.y),x.z),F=min(min(v.x,v.y),v.z);
if(F>N&&N>0.){vec3 g=o+d*N,l=abs(g-w)/b;float r=smoothstep(.22,1.9,H),v=H-g.y,f=exp(-N*N*.0024);vec3 hue=mix(vec3(.015,.019,.028),L*(.30+.85*r),smoothstep(.0,.75,r)),s;
if(x.y>=max(x.x,x.z)){float e=max(l.x,l.z);s=hue*(.82+.35*smoothstep(.70,.93,e))*smoothstep(1.04,.93,e);}else s=(hue*(.36*exp(-v*1.8)+.75*exp(-v*26.))+vec3(.0032,.0044,.0068))*(x.z>x.x?1.:.55);
float j=clamp((F-N)/(N*.006),0.,1.)*(1.-a);c+=j*mix(back,s,f);a+=j;if(a>.985)break;}
if(e.x<e.y){t=e.x;e.x+=q.x;i.x+=s.x;}else{t=e.y;e.y+=q.y;i.y+=s.y;}if(o.y+d.y*t<0.){far=1.-exp(-t*t*.0024);break;}if(t>36.)break;}}
vec2 z2=vec2(u.x*.72,(u.y+.42)*1.05);done((c+(1.-a)*back*far)*mix(.38,1.,smoothstep(.25,1.15,length(z2))));}`;
// Folds of dark cloth, lit from two sides.
GLSL.silk=`float f(vec2 p){float t=T*.05;p=mat2(.83,.56,-.56,.83)*p;p.x+=.46*sin(p.y*1.25+t*2.1)+.20*sin(p.y*2.4-t*1.7+2.);p.y+=.28*sin(p.x*1.6+t*1.3);float s=p.x*2.5+1.5*n(p*.8+t*.7);return(sin(s)+.44*sin(s*2.1+p.y*.7+1.)+.17*sin(s*3.9-p.y*1.3+t*3.))*(1.+E*.22*sin(T*1.1+p.y*1.7)+K.y*.22+ripple(length(p)*46.)*.55);}
void main(){vec2 u=((gl_FragCoord.xy+O)*2.-R)/R.y;vec2 q=u*.92+M*.035;vec3 L=lamp();float e=.008,a=f(q);vec2 g=vec2(f(q+vec2(e,0))-a,f(q+vec2(0,e))-a)/e;vec3 N=normalize(vec3(-g*.42,1.));
float l=pow(max(dot(N,normalize(vec3(-.62,.42,.62))),0.),11.),b=pow(max(dot(N,normalize(vec3(.78,-.10,.58))),0.),9.),j=pow(max(dot(N,normalize(vec3(.2,-.8,.5))),0.),14.);
vec3 c=vec3(.0028,.0038,.0065)+vec3(.23,.28,.38)*l*(.85+E*.25+K.x*.5)+L*b*(.80+E*.35+K.x*.6)+C*j*(.9+K.z*1.6);c*=.50+.32*(a*.6+.7);c*=mix(.26,1.,smoothstep(.2,1.5,length((u+vec2(0,.2))*vec2(.8,.85))));done(c);}`;
// Sunrise, day, evening, night: the light by the hour, blended in between. Mostly grey, with a trace of its color.
const HOURS=[[0,[.022,.085,.20],[.040,.150,.360],[.030,.018,.060]],[5,[.05,.07,.17],[.07,.14,.33],[.06,.03,.07]],[7.5,[.20,.10,.07],[.16,.19,.34],[.12,.05,.05]],[11,[.05,.13,.19],[.09,.22,.36],[.02,.05,.07]],[16,[.06,.12,.19],[.09,.20,.36],[.04,.04,.07]],[19,[.17,.07,.12],[.13,.14,.38],[.11,.03,.09]],[22,[.03,.08,.20],[.05,.15,.37],[.04,.02,.08]],[24,[.022,.085,.20],[.040,.150,.360],[.030,.018,.060]]];
function hue(d=new Date()){const h=d.getHours()+d.getMinutes()/60;let i=0;while(HOURS[i+1][0]<h)i++;const f=(h-HOURS[i][0])/(HOURS[i+1][0]-HOURS[i][0]);return[1,2,3].map(j=>{const c=HOURS[i][j].map((v,k)=>v+(HOURS[i+1][j][k]-v)*f),g=.3*c[0]+.59*c[1]+.11*c[2];return c.map(v=>g*1.15+(v-g)*.2)})}
// One canvas that can show any of them. Nothing comes back when the graphics chip can't.
function stage(c){const g=c.getContext('webgl',{antialias:false,alpha:false,powerPreference:'low-power',preserveDrawingBuffer:true});if(!g)return null;
const tri=g.createBuffer(),made={},shader=(p,t,s)=>{const o=g.createShader(t);if(!o)return;g.shaderSource(o,s);g.compileShader(o);g.attachShader(p,o)},ext=g.getExtension('KHR_parallel_shader_compile');let on=null,light=hue(),off=[0,0],spot=[0,1];
g.bindBuffer(g.ARRAY_BUFFER,tri);g.bufferData(g.ARRAY_BUFFER,new Float32Array([-1,-1,3,-1,-1,3]),g.STATIC_DRAW);g.enableVertexAttribArray(0);
g.pixelStorei(g.UNPACK_FLIP_Y_WEBGL,1);g.bindTexture(g.TEXTURE_2D,g.createTexture());g.texImage2D(g.TEXTURE_2D,0,g.RGBA,1,1,0,g.RGBA,g.UNSIGNED_BYTE,new Uint8Array(4));g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MIN_FILTER,g.LINEAR);for(const w of[g.TEXTURE_WRAP_S,g.TEXTURE_WRAP_T])g.texParameteri(g.TEXTURE_2D,w,g.CLAMP_TO_EDGE);
return{
// A graphics chip that is away for a moment makes nothing. Then this one stays dark, and everything else goes on.
use(name,then){let m=made[name];if(!m){const p=g.createProgram();if(!p)return then(false);shader(p,g.VERTEX_SHADER,'attribute vec2 a;void main(){gl_Position=vec4(a,0,1);}');shader(p,g.FRAGMENT_SHADER,HEAD+GLSL[name]);g.bindAttribLocation(p,0,'a');g.linkProgram(p);m=made[name]={p,U:null}}
const ready=()=>{if(!m.U){if(ext&&!g.getProgramParameter(m.p,ext.COMPLETION_STATUS_KHR))return setTimeout(ready,12);if(!g.getProgramParameter(m.p,g.LINK_STATUS)){console.error(name,g.getProgramInfoLog(m.p));return then(false)}m.U={};for(const k of['R','M','O','T','E','I','A','B','C','V','W','K','Q','F'])m.U[k]=g.getUniformLocation(m.p,k)}then(true)};
this.pick=()=>{on=m;g.useProgram(m.p);g.vertexAttribPointer(0,2,g.FLOAT,false,0,0)};ready()},
ink(q){g.texImage2D(g.TEXTURE_2D,0,g.RGBA,g.RGBA,g.UNSIGNED_BYTE,q);g.generateMipmap(g.TEXTURE_2D);g.texParameteri(g.TEXTURE_2D,g.TEXTURE_MIN_FILTER,g.LINEAR_MIPMAP_LINEAR)},
size(w,h,ox=0,oy=0){c.width=Math.max(1,Math.round(w));c.height=Math.max(1,Math.round(h));off=[ox,oy];g.viewport(0,0,c.width,c.height)},
relight(){light=hue()},
stand(x,k){spot=[x,k]},
draw(T,E=0,x=0,y=0,m=null){if(!on)return;const U=on.U;g.uniform2f(U.R,c.width,c.height);g.uniform2f(U.O,off[0],off[1]);g.uniform2f(U.M,x,y);g.uniform2f(U.I,spot[0],spot[1]);g.uniform1f(U.T,T);g.uniform1f(U.E,E);const on_=m&&m.on,t=on_?m.tint:[1,1,1];['A','B','C'].forEach((k,i)=>g.uniform3fv(U[k],light[i].map((v,j)=>v*t[j])));const b=on_?m.bars:[0,0,0,0,0,0];g.uniform3f(U.V,b[0],b[1],b[2]);g.uniform3f(U.W,b[3],b[4],b[5]);on_?g.uniform4f(U.K,m.pulse,m.low,m.high,m.lift):g.uniform4f(U.K,0,0,0,0);on_?g.uniform4fv(U.Q,m.radius):g.uniform4f(U.Q,-99,-99,-99,-99);on_?g.uniform4fv(U.F,m.force):g.uniform4f(U.F,0,0,0,0);g.drawArrays(g.TRIANGLES,0,3)}}}
// One picture of the galaxy, made by a galaxy that is gone again right after.
function snap(x,W,H,shape=SHAPE){const c=document.createElement('canvas'),k=2,G=galaxy(c,{shape,part:.03,fine:512,gasAt:2,keep:true,ready(){x.canvas.width=W*k;x.canvas.height=H*k;x.drawImage(c,0,0,W*k,H*k);setTimeout(()=>G.stop())}});if(!G)return;const z=seats(W,H).home;G.still=true;G.light=.5;G.size(W,H,k);G.sit({...z,sy:H*.48,zoom:H*.0068,calm:0})}
// Your own picture. It is made small enough here, and stays on this computer. How light it is decides how much it is darkened behind the words.
// The field stays in the page while you choose. One that nothing holds on to can be swept away meanwhile, and then your choice reaches nobody.
// `sign` says for a moment when a file is no picture.
let field=null;
function ownPicture(then,sign){field?.remove();const i=field=document.createElement('input'),no=()=>{if(!sign||sign.dataset.was)return;sign.dataset.was=sign.textContent;sign.textContent='Can’t open that file';setTimeout(()=>{sign.textContent=sign.dataset.was;delete sign.dataset.was},3000)};i.type='file';i.accept='image/*';i.style.display='none';document.body.append(i);i.addEventListener('cancel',()=>i.remove());i.onchange=async()=>{const f=i.files[0];i.remove();if(!f)return;try{const b=await createImageBitmap(f),k=Math.min(1,3000/Math.max(b.width,b.height)),c=document.createElement('canvas'),x=c.getContext('2d',{willReadFrequently:true});
c.width=c.height=9;x.drawImage(b,0,0,9,9);const d=x.getImageData(0,0,9,9).data,light=[0,1,2].map(p=>{let s=0;for(let j=0;j<27;j++){const q=(p*27+j)*4;s+=.3*d[q]+.59*d[q+1]+.11*d[q+2]}return Math.round(s/27/255*100)/100});
c.width=Math.max(1,Math.round(b.width*k));c.height=Math.max(1,Math.round(b.height*k));x.fillStyle='#08090a';x.fillRect(0,0,c.width,c.height);x.imageSmoothingQuality='high';x.drawImage(b,0,0,c.width,c.height);window.pictured=p=>{if(!p)no();then(p)};send('picture',JSON.stringify({light,data:c.toDataURL('image/jpeg',.88)}))}catch{no();then(null)}};i.click()}
const pictureAt=p=>'aphelion://picture?'+p.at;
// Small live previews to choose from, all drawn by one hidden canvas. Returns how to stop them.
function previews(box,now,then,{shape=SHAPE,picture=null,names={}}={}){const hid=document.createElement('canvas'),s=stage(hid),W=300,H=188,all=[];let dead=false,T=31,k=0;if(s)s.size(W,H);
for(const[id,[name]]of Object.entries(SCENES)){const b=document.createElement('button'),c=document.createElement('canvas'),t=document.createElement('span');b.type='button';b.className='scene';c.width=W;c.height=H;t.textContent=names[id]||name;b.setAttribute('aria-pressed',id===now);b.append(c,t);b.onclick=()=>{const go=()=>{for(const x of box.children)x.setAttribute('aria-pressed',x===b);then(id,picture)};if(id==='picture'&&!picture)return ownPicture(p=>{if(!p)return;picture=p;face();go()},t);go()};box.append(b);const face=()=>{const x=c.getContext('2d');if(!picture){x.strokeStyle='#8a8f98';x.lineWidth=3;x.lineCap='round';x.beginPath();x.moveTo(W/2-15,H/2);x.lineTo(W/2+15,H/2);x.moveTo(W/2,H/2-15);x.lineTo(W/2,H/2+15);x.stroke();return}const m=new Image();m.onload=()=>{const k=Math.max(W/m.naturalWidth,H/m.naturalHeight),w=m.naturalWidth*k,h=m.naturalHeight*k;x.drawImage(m,(W-w)/2,(H-h)/2,w,h)};m.src=pictureAt(picture)};if(id==='picture'){face();continue}const o={b,c:c.getContext('2d'),ok:false,pick:null,hot:false};b.onpointerenter=()=>o.hot=true;b.onpointerleave=()=>o.hot=false;all.push(o);if(id==='galaxy'){o.galaxy=true;snap(o.c,W,H,shape);continue}if(s){s.use(id,y=>o.ok=y);o.pick=s.pick}}
const calm=matchMedia('(prefers-reduced-motion:reduce)').matches;
(function go(){if(dead)return;k++;T+=.04;if(s&&box.offsetParent)for(const o of all)if(o.ok&&(!o.done||!calm&&(o.hot||k%2===0))){o.pick();s.draw(T,o.hot?.8:0);o.c.drawImage(hid,0,0);o.done=true}setTimeout(()=>requestAnimationFrame(go),25)})();return Object.assign(()=>dead=true,{galaxy(shape){const o=all.find(o=>o.galaxy);if(o&&!dead)snap(o.c,W,H,shape)}})}
