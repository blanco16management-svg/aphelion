// The same as words.js of the website, where it comes from, with gold added for rare names.
// Headings made of stars: loose stars gather into the letters, and then the letters are there. When you leave, they fall apart again.
// The heading itself stays normal text, so it can be read aloud, found and copied. The stars only show how it comes and goes.
//   const D=words()   gives nothing back when it can't be drawn
//   D.show(heading,ahead,from,stay,gold)   gold: 1 for a rare name. ahead: it comes from below. from: a place that throws them out.
//   A shape instead of words: data-shape on it, as an SVG path on a grid of 24. D.dim(heading,.3) turns its light down.
//   data-line instead: a thick line with round ends, `thickness|how far right|path`, on a grid of 600 by 1160. After it changed, D.turn(heading) lets
//   the dust of the old one flow over into the new one. near, as the last word to show(): it comes from that close by, and the canvas stays small.
//   words(true): for a page that scrolls. The dust then lies on the page itself, and never comes after it.
//   stay: a place that lights it. Then it doesn't become letters but stays stardust, that glitters and makes way for the mouse. D.hide(heading,ahead,into). into: a place that takes them all in. D.forget(heading) after its text or its place changed
const words=(()=>{
const VERT=`#version 300 es
precision highp float;layout(location=0)in vec2 a;layout(location=1)in vec4 s;layout(location=2)in vec2 b;uniform vec4 V,P,K,M;uniform vec3 T_;uniform vec2 N;uniform float Au,Li;out vec4 c;
vec2 turn(vec2 v,float a){float x=cos(a),y=sin(a);return vec2(v.x*x-v.y*y,v.x*y+v.y*x);}
void main(){vec2 T=T_.xy,home=a+P.xy,mid=P.zw,p=home;float light,big=.75+1.1*pow(s.z,6.),age=K.y>3.5?2.:K.x;
if(K.y>3.5){
// From one number to the next: the grains let go one after the other, swing out and settle in the new one.
float t=clamp((K.x-s.x*.5)/1.,0.,1.),e=t*t*t*(t*(t*6.-15.)+10.),q=sin(3.14159*t);vec2 u=b+P.xy,d=home-u;p=mix(u,home,e)+vec2(-d.y,d.x)*q*(s.y-.35)*.8+turn(vec2(1,0),s.w*6.2831853+t*2.2)*q*V.w*(.03+.36*s.y*s.y*s.y);
p+=vec2(sin(K.w*2.1+s.x*40.),cos(K.w*1.7+s.y*40.))*.35;float i=float(gl_VertexID);light=mix(step(i,N.x-.5),step(i,N.y-.5),e);}
else if(K.y<.5){
// Coming: every star has its own way there. It swings in, slows down and stays.
float t=clamp((K.x-s.x*.42)/.98,0.,1.),e=1.-pow(1.-t,3.4),q=1.-e;vec2 d=home-mid;float far=(.25+1.1*s.y)*V.w;vec2 from=mid+d*(1.+.5*s.w)+turn(vec2(far,0.),s.w*6.2831853+1.3)*vec2(1.25,.72)+vec2(0,K.z*V.w*.22);
p=mix(from,home,e);p=mix(p,mid+turn(p-mid,(.9+.5*s.y)*q*q),step(.001,q));p+=vec2(sin(K.w*2.1+s.x*40.),cos(K.w*1.7+s.y*40.))*(.35+4.*q);
light=smoothstep(0.,.22,t)*(.55+.45*e);big*=1.+.6*q;}
else if(K.y>2.5){
// Thrown out of the middle when the galaxy opens. They fly past, turn around and find their place.
float t=clamp((K.x-s.x*.30)/1.12,0.,1.),e=1.-pow(1.-t,3.2);vec2 d=home-T;p=T+turn(d,(1.-e)*(s.y-.5)*2.6)*e+turn(vec2(1,0),s.w*6.2831853)*sin(min(1.,t*1.12)*3.14159)*V.w*(.12+.75*s.y*s.y)*(1.-.55*e);light=smoothstep(0.,.10,t)*(.6+.4*e);big*=1.+.7*(1.-e);}
else if(K.y>1.5){
// Into the black hole: each star lets go, winds itself in and is gone.
float t=clamp((K.x-s.x*.34)/.86,0.,1.),e=t*t*(.55+.45*t);vec2 d=home-T;p=T+turn(d,(2.2+1.3*s.y)*e*e)*(1.-e)+turn(vec2(1,0),s.w*6.2831853)*sin(t*3.14159)*V.w*.05;light=1.-smoothstep(.86,.99,e);big*=1.+.5*t-.9*e*t;}
else{
// Going: they let go a little after each other, and what you fly past comes towards you.
float t=max(0.,K.x-s.x*.16),e=1.-exp(-t*3.1);vec2 d=home-mid;p=home+d*e*(.45+.7*s.y)*(K.z>0.?-.25:1.)+turn(vec2(1,0),s.w*6.2831853)*e*V.w*(.05+.16*s.y*s.y)+vec2(0,K.z*V.w*.20*e*(.4+s.y));p=mid+turn(p-mid,.22*e*(s.w-.3));light=1.-smoothstep(.18,.92,t);big*=1.+.8*e;}
// Stardust that stays: fine grains, lit by the middle of the galaxy. Some float around the letters, and a few let go and are drawn up to it.
float stay=step(1.,M.w)*smoothstep(.95,1.6,age);vec3 lit=vec3(1);if(M.w>0.){float w=K.w,near=exp(-dot((p-T)*vec2(.62,1.),(p-T)*vec2(.62,1.))/(T_.z*T_.z*.42));lit=mix(vec3(.66,.79,1.),vec3(1.,.86,.62),smoothstep(.0,.62,near));
float far=fract(s.x*91.7+s.w*13.);p+=stay*vec2(sin(w*.9+s.x*41.),cos(w*.7+s.y*53.))*(.25+(far>.90?1.2+7.*pow(s.y,3.):.25));float glint=.5+.5*sin(w*(.8+2.6*s.x)+s.z*70.),grain=(.62+.62*s.y)*(far>.90?.6:1.);
if(far<.035){float f=fract(w*(.045+.05*s.x)+s.x*17.);vec2 up=T-p;p+=stay*(up/max(length(up),1.)*f*f*120.+vec2(sin(w*.5+s.x*30.),cos(w*.4+s.w*30.))*9.*f);grain=mix(1.,smoothstep(0.,.12,f)*(1.-f)*(1.-f),stay);}
light*=mix(1.,grain*(.72+.34*glint),stay);big=mix(big,.50+.52*s.z,stay);if(far>.035&&far<.062){big=mix(big,clamp(V.w*.042,2.6,8.5),stay);light*=mix(1.,.060,stay);}if(s.z>.9915&&far>.07){float x=pow(glint,5.);big+=stay*1.7*x;light=mix(light,max(light,x),stay);}
vec2 d=p-M.xy;float r=length(d)+.01,q=exp(-r*r/3400.)*M.z;p+=(d/r*26.+vec2(-d.y,d.x)/r*22.)*q*(.35+1.1*s.x);}
light*=Li;
gl_Position=vec4(p.x/V.x*2.-1.,1.-p.y/V.y*2.,0,1);gl_PointSize=big*V.z*1.95;
vec3 k=s.w<.10?vec3(1.,.62,.68):s.w<.34?vec3(.66,.79,1.):s.w<.46?vec3(1.,.86,.62):vec3(1.);c=vec4(mix(k,vec3(.97),(K.y<.5||K.y>2.5?smoothstep(.75,1.25,age):1.-smoothstep(0.,.3,K.x))*(M.w>0.?.45:1.))*mix(vec3(1),lit,min(1.,M.w)*smoothstep(.3,1.3,age+(K.y>.5&&K.y<2.5?1.:0.))),light);float y=dot(c.rgb,vec3(.3,.6,.1));c.rgb=mix(c.rgb,mix(vec3(1.,.66,.24),vec3(1.,.90,.62),s.y)*y*1.16,Au);}`,
FRAG=`#version 300 es
precision mediump float;in vec4 c;out vec4 o;void main(){float r=length(gl_PointCoord-.5)*2.,a=c.a*smoothstep(1.,.2,r);o=vec4(c.rgb*a,a);}`;
return(rolls=false)=>{if(!window.WebGL2RenderingContext)return null;const canvas=document.createElement('canvas');canvas.id='dust';canvas.hidden=true;canvas.setAttribute('aria-hidden','true');let g=null,prog,at=null;
// It begins when the first heading is asked for, so the galaxy goes first. Without graphics the headings are simply there.
const start=()=>{if(g!==null)return g;g=canvas.getContext('webgl2',{alpha:true,premultipliedAlpha:true,antialias:false,depth:false})||false;if(!g)return g;prog=g.createProgram();for(const[t,s]of[[g.VERTEX_SHADER,VERT],[g.FRAGMENT_SHADER,FRAG]]){const o=g.createShader(t);if(!o)return g=false;g.shaderSource(o,s);g.compileShader(o);g.attachShader(prog,o)}g.linkProgram(prog);document.body.append(canvas);return g};
// Compiled beside the page, and asked for with the first picture.
const par=()=>g.getExtension('KHR_parallel_shader_compile'),done=()=>{const p=par();return!p||g.getProgramParameter(prog,p.COMPLETION_STATUS_KHR)},look=()=>{if(!g.getProgramParameter(prog,g.LINK_STATUS))console.error('words',g.getProgramInfoLog(prog));at=Object.fromEntries(['V','P','K','M','T_','N','Au','Li'].map(n=>[n,g.getUniformLocation(prog,n)]))};
const made=new Map,live=new Map,FINE=matchMedia('(hover:hover)').matches;let k=1,raf=0,last=0;
/// Where the letters are. Each is drawn where the page itself has put it, and stars are thrown at them until there are enough.
function make(h,stay,old){if(!start())return null;const box=h.getBoundingClientRect(),st=getComputedStyle(h);if(!box.width)return null;const size=parseFloat(st.fontSize),c=document.createElement('canvas'),q=Math.min(1.5,900/size),pad=8;c.width=Math.ceil((box.width+2*pad)*q);c.height=Math.ceil((box.height*1.3+2*pad)*q);const x=c.getContext('2d',{willReadFrequently:true});x.scale(q,q);x.font=`${st.fontWeight} ${st.fontSize} ${st.fontFamily}`;x.fillStyle='#fff';x.textBaseline='alphabetic';const up=x.measureText('A'),asc=up.fontBoundingBoxAscent??size*.96;
const shape=h.dataset.shape,bar=h.dataset.line;if(bar){const[nib,far,d]=bar.split('|'),z=box.height/1160;x.translate(pad+(box.width-600*z)/2,pad);x.scale(z,z);x.translate(+far,944);x.lineWidth=+nib;x.lineCap=x.lineJoin='round';x.strokeStyle='#fff';x.stroke(new Path2D(d))}
else if(shape){const z=Math.min(box.width,box.height)/24;x.save();x.translate(pad+(box.width-24*z)/2,pad+(box.height-24*z)/2);x.scale(z,z);x.fill(new Path2D(shape),'evenodd');x.restore()}
else{const walk=document.createTreeWalker(h,NodeFilter.SHOW_TEXT),r=document.createRange();for(let n;n=walk.nextNode();)for(let i=0;i<n.length;i++){const s=n.data[i];if(!s.trim())continue;r.setStart(n,i);r.setEnd(n,i+1);const b=r.getBoundingClientRect(),desc=up.fontBoundingBoxDescent??size*.24;x.fillText(s,b.left-box.left+pad,b.top-box.top+pad+(b.height-asc-desc)/2+asc)}}
const w=c.width,H_=c.height,px=x.getImageData(0,0,w,H_).data,on=[];for(let i=3,j=0;i<px.length;i+=4,j++)if(px[i]>110)on.push(j);if(!on.length)return null;
const area=on.length/q/q,n=Math.round(stay?Math.min(FINE?130000:48000,area*(devicePixelRatio>1.4?4.2:2.6)):Math.min(FINE?26000:11000,Math.max(2200,area*.62))),all=old?Math.max(n,old.n):n,A=new Float32Array(all*6);for(let i=0,o=0;i<all;i++){const j=on[Math.floor(Math.random()*on.length)];A[o++]=(j%w+Math.random())/q-pad;A[o++]=(Math.floor(j/w)+Math.random())/q-pad;if(old&&i<old.n)for(let k=2;k<6;k++)A[o++]=old.A[i*6+k];else for(let k=0;k<4;k++)A[o++]=Math.random()}
const v=g.createVertexArray(),b=g.createBuffer();g.bindVertexArray(v);g.bindBuffer(g.ARRAY_BUFFER,b);g.bufferData(g.ARRAY_BUFFER,A,g.STATIC_DRAW);g.enableVertexAttribArray(0);g.vertexAttribPointer(0,2,g.FLOAT,false,24,0);g.enableVertexAttribArray(1);g.vertexAttribPointer(1,4,g.FLOAT,false,24,8);
let was=null;if(old){const B=new Float32Array(all*2),X=old.at[0]-box.left,Y=old.at[1]-box.top;for(let i=0;i<all;i++){const j=i%old.n*6;B[2*i]=old.A[j]+X;B[2*i+1]=old.A[j+1]+Y}was=g.createBuffer();g.bindBuffer(g.ARRAY_BUFFER,was);g.bufferData(g.ARRAY_BUFFER,B,g.STATIC_DRAW);g.enableVertexAttribArray(2);g.vertexAttribPointer(2,2,g.FLOAT,false,0,0)}g.bindVertexArray(null);// A name so large that there aren't enough grains for it gets larger ones.
return{v,b,n,all,was,from:old?.n,at:[box.left,box.top],A:bar?A:null,big:stay?Math.min(2,Math.max(1,Math.sqrt(area*2.6/n))):1}}
const of=(h,stay)=>{if(!made.has(h))made.set(h,make(h,stay));return made.get(h)};
// The mouse, and when somebody was last here. Nobody there: the dust lies still until somebody comes back.
// `long`: for how many milliseconds it goes on glittering then. A short time, and only a mouse that comes close wakes it again.
let mx=-999,my=-999,px=-999,py=-999,near=0,seen=performance.now(),odd=0,slow=0,wasT=0,long=45000,zone=null;const over=R=>px>R.left-60&&px<R.right+60&&py>R.top-60&&py<R.bottom+60;
if(FINE)addEventListener('pointermove',e=>{if(e.pointerType==='mouse'){if(px<-900){mx=e.clientX;my=e.clientY}px=e.clientX;py=e.clientY;if(long>999||!zone||near>.02||over(zone))touch()}},{passive:true});
const touch=()=>{seen=performance.now();if(live.size)wake()};addEventListener('scroll',touch,{passive:true});addEventListener('keydown',touch);
/// The canvas is only as large as it has to be: the whole page while stars fly, and just the name while its dust lies there.
let box={x:0,y:0,w:0,h:0},lies='';function size(rest){const q=Math.min(devicePixelRatio||1,FINE?2:2.5),b={x:0,y:0,w:innerWidth,h:innerHeight};if(rest){b.x=Math.floor(Math.max(0,rest.left-90)/8)*8;b.y=Math.floor(rest.top-90);b.w=Math.min(innerWidth-b.x,Math.ceil((rest.width+190)/32)*32);b.h=Math.ceil(rest.height+170)}
if(b.w!==box.w||b.h!==box.h||q!==k){k=q;canvas.width=Math.round(b.w*q);canvas.height=Math.round(b.h*q);canvas.style.width=b.w+'px';canvas.style.height=b.h+'px'}const to=`${b.x+(rolls?scrollX:0)}px ${b.y+(rolls?scrollY:0)}px`;if(to!==lies)canvas.style.translate=lies=to;box=b}
const around=l=>{let a=1e9,b=1e9,c=-1e9,d=-1e9;for(const h of l){const r=h.getBoundingClientRect();a=Math.min(a,r.left);b=Math.min(b,r.top);c=Math.max(c,r.right);d=Math.max(d,r.bottom)}return{left:a,top:b,right:c,bottom:d,width:c-a,height:d-b}};
const FULL=1.02,DONE=1.5;
function draw(t){raf=0;
// Asked too early, everything on the page would stand still until the program is there.
if(!at&&!g.isContextLost()&&!done()){last=t;raf=requestAnimationFrame(draw);return}
const all=[...live],rest=all.length&&all.every(([,a])=>a.stay&&!a.out&&a.t>1.9&&a.light===a.want&&!a.turn)?all.map(l=>l[0]):null,tight=rest||all.length&&all.every(([,a])=>a.near)&&all.map(l=>l[0]);
// Lying there, every other picture is enough, unless the mouse is in it.
if(rest&&near<.02&&(odd^=1)&&t-last<30){raf=requestAnimationFrame(draw);return}
const dt=Math.min(.05,(t-last)/1000||.016);if(rest){slow=t-last>70?slow+1:Math.max(0,slow-1);if(slow>25)for(const[,a]of all){a.stay=false;a.t=FULL}}last=t;if(!at)look();const R=tight&&around(tight);size(R);const{w:W,h:H}=box;
zone=R||null;if(R){const q=1-Math.exp(-dt*9),on=over(R);mx+=(px-mx)*q;my+=(py-my)*q;near+=((on?1:0)-near)*(1-Math.exp(-dt*5))}
canvas.hidden=false;g.viewport(0,0,canvas.width,canvas.height);g.clearColor(0,0,0,0);g.clear(g.COLOR_BUFFER_BIT);g.useProgram(prog);g.enable(g.BLEND);g.blendFunc(g.ONE,g.ONE_MINUS_SRC_COLOR);
for(const[h,a]of live){const m=of(h,a.stay);a.t+=dt;if(a.turn&&(a.turn+=dt)>1.52)a.turn=0;if(!m||a.t>(a.out?a.into?1.25:1.15:DONE)&&!a.stay){live.delete(h);if(!a.out)h.classList.add('solid');continue}if(!a.out&&a.t>FULL)h.classList.add(a.stay?'dusty':'solid');
const r=h.getBoundingClientRect();a.at=[r.left,r.top];const fade=a.out||a.stay?1:1-Math.min(1,Math.max(0,(a.t-FULL-.12)/.34)),x=r.left-box.x,y=r.top-box.y;if(r.bottom<-300||r.top>innerHeight+300)continue;g.uniform4f(at.V,W,H,k*m.big*(fade<1?Math.max(.01,fade):1),a.near||Math.min(620,Math.max(r.width,260)*.8));g.uniform4f(at.P,x,y,x+r.width/2,y+r.height/2);g.uniform1f(at.Au,a.gold||0);const dl=a.want-a.light;a.light=Math.abs(dl)<.01?a.want:a.light+dl*Math.min(1,dt*(a.want?9:16));g.uniform1f(at.Li,a.light);g.uniform4f(at.K,a.turn||a.t,a.turn?4:a.out?a.into?2:1:a.into?3:0,a.way,t/1000%1000);g.uniform2f(at.N,m.from||0,m.n);g.uniform4f(at.M,mx-box.x,my-box.y,near,a.stay&&!a.out?1:a.was?.999:0);const to=a.into||a.stay||a.was;if(to){const[X,Y]=to();g.uniform3f(at.T_,X-box.x,Y-box.y,Math.max(Math.min(620,Math.max(r.width,260)*.8),1.35*Math.hypot(x+r.width/2+box.x-X,y+r.height/2+box.y-Y)))}g.bindVertexArray(m.v);g.drawArrays(g.POINTS,0,a.turn?m.all:m.n)}
g.bindVertexArray(null);if(!live.size){canvas.hidden=true;return}// A mouse that only lies there has pushed the dust aside by then, and it stays like that until the mouse moves again.
if(!document.hidden&&!(rest&&(near<.02?t-seen>long:long<1e3&&t-seen>long+1500)))raf=requestAnimationFrame(draw)}
const wake=()=>{if(!raf){last=performance.now();raf=requestAnimationFrame(draw)}};
document.addEventListener('visibilitychange',()=>{if(!document.hidden)return live.size?wake():0;for(const[h,a]of live)if(a.stay)a.t=Math.max(a.t,1.9);else{if(!a.out)h.classList.add('solid');live.delete(h)}});
canvas.addEventListener('webglcontextlost',()=>{for(const h of made.keys()){h.classList.remove('dusty');h.classList.add('solid')}live.clear();canvas.hidden=true});
return{set long(v){long=v},show(h,ahead,into,stay=false,gold=0,light=1,near=0){if(!start()||g.isContextLost()||document.hidden)return h.classList.add('solid');h.classList.remove('solid');live.set(h,{t:0,out:false,way:ahead?1:-1,into,stay,gold,light,want:light,near,turn:0});touch()},
/// What it says has changed. This doesn't count as somebody being here: it wakes up for it and rests again.
turn(h){const a=live.get(h),old=made.get(h);if(!a||a.out||!old)return this.forget(h);if(document.hidden||!old.A)this.forget(h);else{old.at=a.at||old.at;const m=make(h,a.stay,old);this.forget(h);if(!m)return;made.set(h,m);a.t=Math.max(a.t,1.9);a.turn=.001}wake()},
/// Something may stand somewhere else now, or is on its way there: the dust goes along.
look(){seen=Math.max(seen,performance.now()-Math.max(0,long-700));if(live.size)wake()},
dim(h,v){const a=live.get(h);if(a){a.want=v;touch()}},
hide(h,ahead,into){const was=live.get(h),there=h.classList.contains('solid')||h.classList.contains('dusty');h.classList.remove('solid','dusty');if(!there&&!(was&&!was.out&&was.t>.5))return live.delete(h);if(!g||g.isContextLost()||document.hidden)return void live.delete(h);live.set(h,{t:0,out:true,way:ahead?1:-1,into,was:was?.stay,gold:was?.gold,light:was?.light??1,want:was?.want??1,near:was?.near});touch()},
ready(h,stay){of(h,stay)},forget(h){for(const[e,m]of h?[[h,made.get(h)]]:[...made])if(m){g.deleteBuffer(m.b);if(m.was)g.deleteBuffer(m.was);g.deleteVertexArray(m.v)}h?made.delete(h):made.clear()},
/// No more dust: what still lies there goes, and the letters themselves stand in its place.
clear(){for(const h of live.keys()){h.classList.remove('dusty');h.classList.add('solid')}live.clear();canvas.hidden=true},
/// It is no longer on the page.
drop(h){this.forget(h);live.delete(h)}}}})();
/// The headings of pages that come one after the other: each gathers from stardust and becomes sharp letters. With `stay` it remains dust.
/// Without a graphics chip, on a slow computer, or with reduced motion, the words come in as plain text.
const starry=G=>{const D=!G?.next||SERENE?null:words();if(!D)return null;document.body.classList.add('starry');addEventListener('resize',()=>D.forget());
// How fast it is, is known by the time the first title comes.
let plain=null;const off=()=>{if(plain===null){const s=G.slow;if(s===undefined)return false;plain=s;if(plain){D.clear();document.body.classList.remove('starry');document.body.classList.add('lean')}}return plain};const mid=()=>[innerWidth/2,innerHeight*.26],of=s=>s?.querySelector('h1');
return{get D(){return off()?null:D},show(s,ahead,stay){if(off())return;const h=of(s);if(h)D.show(h,ahead,null,stay&&mid)},hide(s,ahead){if(off())return;const h=of(s);if(h)D.hide(h,ahead)},
/// The next one is made while nothing else happens, so it is there at once.
soon(s,stay){if(!off())setTimeout(()=>{const h=of(s);if(h)D.ready(h,stay&&mid)},1300)},again(s){if(off())return;const h=of(s);D.forget(h);h.classList.remove('solid','dusty');D.show(h,true,null)}}};
