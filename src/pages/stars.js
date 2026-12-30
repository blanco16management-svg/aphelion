// The stars of the introduction. They lie still in front of the light, and nothing is drawn as long as they do. With every step you move on
// a little between them, at the end you fly, and a streak of light runs from what you pressed to what comes next.
//   const Q=stars(canvas)   gives nothing back when they can't be drawn
//   Q.step(1)   a step forward, or -1 back. Q.fly(x,y,then)   faster and faster to that place, and slower until you are there. then: when you slow down
//   Q.streak(from,{left,right,y},color,secs)   from: a point. It runs up to that line and along it. Gives back how the letters in it follow
//   Q.home()   back to the middle, for whoever goes back. Q.lean=true: fewer dots, for a slow computer
const stars=c=>{const g=c.getContext('webgl',{alpha:true,premultipliedAlpha:true,antialias:false,depth:false,powerPreference:'low-power'});if(!g||g.isContextLost())return null;
const make=(v,f)=>{const p=g.createProgram();if(!p)return null;for(const[k,t]of[[g.VERTEX_SHADER,v],[g.FRAGMENT_SHADER,f]]){const s=g.createShader(k);if(!s)return null;g.shaderSource(s,t);g.compileShader(s);g.attachShader(p,s)}g.linkProgram(p);return g.getProgramParameter(p,g.LINK_STATUS)?p:null};
// Each star is a small bar with round ends. Standing still, a bar without length is a dot.
const S=make(`attribute vec4 s;attribute vec2 e;uniform vec2 size,mid;uniform float way,pull,unit,k;varying vec4 v;varying float a;
void main(){float z=.05+.95*fract(s.z-way),y=z+pull*(.35+z);vec2 p=s.xy/z*unit,q=s.xy/y*unit,d=p-q;float l=length(d);vec2 n=l>.01?d/l:vec2(1,0);float b=k*(1.0+1.55*s.w*s.w*s.w)*(1.+.7*(1.-z));
vec2 at=mid+mix(q,p,e.x)+n*(e.x*2.-1.)*b+vec2(-n.y,n.x)*e.y*b;v=vec4(e.x*(l+2.*b)-b,e.y*b,l,b);a=(.30+.70*s.w*s.w)*smoothstep(1.,.86,z)*smoothstep(.05,.10,z)*mix(1.,.80,min(1.,pull*6.));gl_Position=vec4(at/size*2.-1.,0,1);}`,
`precision mediump float;varying vec4 v;varying float a;void main(){float x=clamp(v.x,0.,v.z),r=length(vec2(v.x-x,v.y))/v.w,o=smoothstep(1.,.15,r)*a*(v.z>.5?mix(.04,1.,x*x/v.z/v.z):1.);gl_FragColor=vec4(vec3(.90,.94,1.)*o,o);}`),
// The streak: a ribbon that gets thinner to its end, and the light at its front.
R=make(`attribute vec4 s;uniform vec2 size;varying vec2 v;void main(){v=s.zw;gl_Position=vec4(s.xy/size*2.-1.,0,1);}`,
`precision mediump float;varying vec2 v;uniform vec4 ink;void main(){float r=abs(v.x),o;vec3 c;if(v.y<0.){float d=min(1.,length(vec2(v.x,v.y+3.)));o=exp(-d*d*7.)*(1.-d);c=mix(ink.rgb,vec3(1),exp(-d*d*60.));}else{o=smoothstep(1.,0.,r)*v.y*v.y;c=mix(ink.rgb,vec3(1),smoothstep(.75,.0,r)*v.y);}o*=ink.a;gl_FragColor=vec4(c*o,o);}`);
if(!S||!R)return null;
const N=1300,A=new Float32Array(N*24),I=new Uint16Array(N*6);{let q=271;const rnd=()=>(q=Math.imul(q,1664525)+1013904223>>>0)/4294967296;for(let i=0;i<N;i++){const s=[rnd()*2-1,rnd()*2-1,rnd(),rnd()];for(let j=0;j<4;j++)A.set([...s,j>>1,(j&1)*2-1],(i*4+j)*6);I.set([0,1,2,2,1,3].map(x=>i*4+x),i*6)}}
const vb=g.createBuffer(),ib=g.createBuffer(),rb=g.createBuffer();g.bindBuffer(g.ARRAY_BUFFER,vb);g.bufferData(g.ARRAY_BUFFER,A,g.STATIC_DRAW);g.bindBuffer(g.ELEMENT_ARRAY_BUFFER,ib);g.bufferData(g.ELEMENT_ARRAY_BUFFER,I,g.STATIC_DRAW);
const at=(p,...n)=>Object.fromEntries(n.map(x=>[x,g.getUniformLocation(p,x)])),u=at(S,'size','mid','way','pull','unit','k'),w=at(R,'size','ink'),as=g.getAttribLocation(S,'s'),ae=g.getAttribLocation(S,'e'),ar=g.getAttribLocation(R,'s');g.enable(g.BLEND);g.blendFunc(g.ONE,g.ONE_MINUS_SRC_ALPHA);
let k=1,raf=0,last=0,way=0,v=0,goal=0,mx=.5,my=.44,flight=null,run=null;const me={lean:false};
const size=()=>{k=me.lean?1:Math.min(2,devicePixelRatio||1);c.width=Math.round(innerWidth*k);c.height=Math.round(innerHeight*k);wake()},wake=()=>{if(!raf){last=0;raf=requestAnimationFrame(draw)}};
function draw(t){raf=0;if(g.isContextLost())return;const dt=last?Math.min(.05,(t-last)/1000):.016;last=t;let on=false;
if(flight){// Faster and faster, a moment at full speed, and then it takes its time to slow down.
const f=flight,s=(t-(f.t0??=t))/1000,go=s<.72?(s/.72)**2.4:s<1?1:Math.exp(-(s-1)*2.5);v=go*1.9;way+=v*dt;const q=1-Math.exp(-dt*3.4);mx+=(f.x-mx)*q;my+=(f.y-my)*q;if(s>1&&f.then){const h=f.then;f.then=null;h()}if(s>3.4){flight=null;goal=way;v=0}else on=true}
else{const e=Math.exp(-dt*7),d=way-goal,b=v+7*d;way=goal+(d+b*dt)*e;v=(v-7*b*dt)*e;if(Math.abs(way-goal)>.0002||Math.abs(v)>.0015)on=true;else{way=goal;v=0}}
const W=c.width,H=c.height;g.viewport(0,0,W,H);g.clearColor(0,0,0,0);g.clear(g.COLOR_BUFFER_BIT);g.useProgram(S);g.bindBuffer(g.ARRAY_BUFFER,vb);g.enableVertexAttribArray(as);g.enableVertexAttribArray(ae);g.vertexAttribPointer(as,4,g.FLOAT,false,24,0);g.vertexAttribPointer(ae,2,g.FLOAT,false,24,16);
g.uniform2f(u.size,W,H);g.uniform2f(u.mid,mx*W,(1-my)*H);g.uniform1f(u.way,way%1);g.uniform1f(u.pull,Math.min(.6,Math.abs(v)*.13));g.uniform1f(u.unit,Math.max(W,H)*.56);g.uniform1f(u.k,k);g.drawElements(g.TRIANGLES,(me.lean?N/3:N)*6,g.UNSIGNED_SHORT,0);
if(run){const r=run,x=(t-(r.t0??=t))/1000/r.secs;if(x>=1.45)run=null;else{on=true;const head=r.pass(Math.min(1,x)),out=x>1?1-(x-1)/.45:1,tail=Math.max(0,head-r.long*Math.min(1,x*3)*(x>1?out:1)),M=26,B=[];
for(let i=0;i<=M;i++){const f=i/M,[px,py,nx,ny]=r.spot(tail+(head-tail)*f),b=(1.6+3.4*f)*k*r.big;B.push(px*k+nx*b,H-(py*k+ny*b),1,f*out,px*k-nx*b,H-(py*k-ny*b),-1,f*out)}
const[hx,hy]=r.spot(head),b=46*k*r.big;const strip=B.length/4;for(const[i,j]of[[-1,-1],[1,-1],[-1,1],[1,1]])B.push(hx*k+i*b,H-(hy*k+j*b),i,j-3);
g.useProgram(R);g.bindBuffer(g.ARRAY_BUFFER,rb);g.bufferData(g.ARRAY_BUFFER,new Float32Array(B),g.DYNAMIC_DRAW);g.disableVertexAttribArray(ae===ar?as:ae);g.enableVertexAttribArray(ar);g.vertexAttribPointer(ar,4,g.FLOAT,false,16,0);g.uniform2f(w.size,W,H);g.uniform4f(w.ink,...r.color,out);g.drawArrays(g.TRIANGLE_STRIP,0,strip);g.drawArrays(g.TRIANGLE_STRIP,strip,4)}}
if(on)raf=requestAnimationFrame(draw)}
addEventListener('resize',size);size();
return Object.assign(me,{size,step(n=1){if(flight)return;goal+=n*.05;wake()},home(){flight=null;goal=way;mx=.5;my=.44;wake()},fly(x,y,then){run=null;flight={x:x/innerWidth,y:y/innerHeight,then};wake()},
streak([x,y],b,color,secs=.46){const l=b.left-26,m=b.y,r=b.right+34,P=[],D=[0],add=(a,c)=>{const o=P.at(-1);P.push([a,c]);if(o)D.push(D.at(-1)+Math.hypot(a-o[0],c-o[1]))};
// It leaves the button to the left, swings up and comes into the line from the side.
const c1=[x-(x-l)*.55,y+16],c2=[l-Math.max(90,(x-l)*.42),m];for(let i=0;i<=40;i++){const t=i/40,q=1-t;add(q*q*q*x+3*q*q*t*c1[0]+3*q*t*t*c2[0]+t*t*t*l,q*q*q*y+3*q*q*t*c1[1]+3*q*t*t*c2[1]+t*t*t*m)}const up=D.at(-1);for(let i=1;i<=24;i++)add(l+(r-l)*i/24,m);
const all=D.at(-1),pass=x=>all*(1-(1-x)**1.9)*(1-(1-x)**6*.35),spot=d=>{let i=1;while(i<D.length-1&&D[i]<d)i++;const a=P[i-1],e=P[i],f=Math.min(1,Math.max(0,(d-D[i-1])/Math.max(.001,D[i]-D[i-1]))),X=e[0]-a[0],Y=e[1]-a[1],h=Math.hypot(X,Y)||1;return[a[0]+X*f,a[1]+Y*f,-Y/h,X/h]};
run={secs,color,pass,spot,long:Math.min(520,all*.55),big:Math.min(1.25,Math.max(.8,innerHeight/900))};wake();const when=d=>{let a=0,z=1;for(let i=0;i<18;i++){const m=(a+z)/2;pass(m)<d?a=m:z=m}return z*secs};return[when(up+20),when(all-30)]}})};
