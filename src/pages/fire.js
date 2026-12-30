// Fireworks made of stars. Every star knows its whole way from the start, so while they burn there is nothing to work out but the time.
//   const F=fire(canvas,most)   gives nothing back when it can't be drawn. most: how many points there can be at once
//   F.size(w,h,scale)   F.shell({x,y,from,at,r,kind,ink,say})   goes up from the point `from` at the time `at`, and opens at x, y as wide as r. say(): it opens now
//   kinds: 'ball', 'ring', 'willow', 'galaxy'. Without `from` it opens at once   F.draw(t)   says whether anything still burns   F.clear()   F.stop()
const FIRES=[[1,.74,.30],[1,.36,.50],[1,.90,.70],[.46,.66,1],[1,.52,.26]];
const fire=(c,most=16000)=>{const g=c.getContext('webgl',{alpha:true,premultipliedAlpha:true,antialias:false,powerPreference:'low-power'});if(!g)return null;
const make=(k,t)=>{const s=g.createShader(k);g.shaderSource(s,t);g.compileShader(s);return s},p=g.createProgram();
g.attachShader(p,make(g.VERTEX_SHADER,`attribute vec4 o,v,k;attribute vec2 w;uniform vec2 size;uniform float t,px;varying vec3 c;
void main(){float age=t-o.z-v.w,f=age/o.w;if(f<=0.||f>=1.){gl_Position=vec4(9.,9.,0.,1.);gl_PointSize=0.;return;}
// It flies out fast, the air holds it back, and then it only falls.
float e=(1.-exp(-v.z*age))/v.z;vec2 q=o.xy+v.xy*e;q.y+=w.x*(age-e)/v.z;float id=fract(sin(dot(v.xy,vec2(12.9898,78.233)))*43758.5);
float a=(1.-f*f*f)*(1.-.35*f)*w.y;a*=mix(1.,.35+.9*step(.5,fract(age*(9.+7.*id)+id*9.)),smoothstep(.42,.75,f)*step(k.w,6.));
c=mix(mix(vec3(1.),k.rgb,smoothstep(0.,.16,f)),k.rgb*vec3(1.,.62,.45),smoothstep(.6,1.,f))*a;
gl_Position=vec4(q/size*vec2(2.,-2.)+vec2(-1.,1.),0.,1.);gl_PointSize=max(1.5,k.w*px*(1.-.4*f));}`));
g.attachShader(p,make(g.FRAGMENT_SHADER,'precision mediump float;varying vec3 c;void main(){float d=length(gl_PointCoord-.5)*2.;if(d>1.)discard;float a=exp(-d*d*16.)*1.5+(exp(-d*d*3.2)-.0408)*.34;vec3 q=min(c*a,1.);gl_FragColor=vec4(q,max(q.r,max(q.g,q.b)));}'));
g.linkProgram(p);if(g.isContextLost()||!g.getProgramParameter(p,g.LINK_STATUS))return null;g.useProgram(p);
const N=14,buf=g.createBuffer();g.bindBuffer(g.ARRAY_BUFFER,buf);g.bufferData(g.ARRAY_BUFFER,most*N*4,g.DYNAMIC_DRAW);for(const[n,s,at]of[['o',4,0],['v',4,4],['k',4,8],['w',2,12]]){const l=g.getAttribLocation(p,n);g.enableVertexAttribArray(l);g.vertexAttribPointer(l,s,g.FLOAT,false,N*4,at*4)}
g.enable(g.BLEND);g.blendFunc(g.ONE,g.ONE);const U=n=>g.getUniformLocation(p,n),u={size:U('size'),t:U('t'),px:U('px')};let W=1,H=1,K=1,head=0,end=0,used=0,stopped=false,says=[];
const put=l=>{const n=l.length/N;if(!n||n>most)return;if(head+n>most)head=0;g.bufferSubData(g.ARRAY_BUFFER,head*N*4,new Float32Array(l));head+=n;used=Math.max(used,head)},rnd=Math.random;
const F={size(w,h,k=1){W=w;H=h;K=k;c.width=Math.max(2,Math.round(w*k));c.height=Math.max(2,Math.round(h*k));g.viewport(0,0,c.width,c.height)},
shell({x,y,from,at,r=150,kind='ball',ink=FIRES[0],say}){const l=[],add=(X,Y,t,life,vx,vy,drag,lag,col,z,fall,a)=>l.push(X,Y,t,life,vx,vy,drag,lag,...col,z,fall,a),big=Math.min(1.5,Math.max(.5,r/150));let t=at;
if(from){const T=.6+Math.min(.45,Math.abs(from[1]-y)/1600),k=1.5,s=k/(1-Math.exp(-k*T));for(let i=0;i<30;i++)add(from[0],from[1],at,T,(x-from[0])*s,(y-from[1])*s,k,i*.011,[1,.80,.52],i?7-i*.12:11,0,i?.55*(1-i/30)**1.6:1);t+=T}
if(say)says.push([t,say]);
// A flash first, then the stars, each with a few fainter ones behind it.
add(x,y,t,.5,.01,0,1,0,ink,r*2.2,0,.55);add(x,y,t,.24,.01,0,1,0,[1,1,1],r*.8,0,.9);
const willow=kind==='willow',n=Math.round((kind==='galaxy'?190:kind==='ring'?90:willow?110:150)*Math.min(1.15,.45+big*.55)),tail=willow?16:9,drag=willow?1.5:2.5,life=willow?3.4:2.3,fall=willow?92:52,lean=rnd()*6.283,ca=Math.cos(lean),sa=Math.sin(lean),flat=.34+rnd()*.4,two=FIRES[Math.floor(rnd()*FIRES.length)];
for(let i=0;i<n;i++){let X,Y,col=ink,z=7+4*rnd();
if(kind==='galaxy'){const s=(i+.5)/n,R=.13+.87*s,a=i%2*Math.PI+2.5*Math.log(R/.13)+(rnd()-.5)*.34;X=R*Math.cos(a);Y=R*Math.sin(a)*flat;[X,Y]=[X*ca-Y*sa,X*sa+Y*ca];col=s<.30?[1,.84,.55]:i%7===0?[1,.34,.50]:ink}
else if(kind==='ring'){const a=i/n*6.283;X=Math.cos(a);Y=Math.sin(a)*flat;[X,Y]=[X*ca-Y*sa,X*sa+Y*ca];if(i%3===0){const q=.38*Math.sqrt(rnd()),b=rnd()*6.283;X=q*Math.cos(b);Y=q*Math.sin(b);col=two}}
else{const h=rnd()*2-1,a=rnd()*6.283,q=Math.sqrt(1-h*h),v=.84+.16*rnd();X=q*Math.cos(a)*v;Y=h*v;if(i%6===0)col=[1,.95,.86]}
const L=life*(.72+.4*rnd());for(let j=0;j<tail;j++)add(x,y,t,L,X*r*drag,Y*r*drag,drag,j*(willow?.030:.021),col,j?z*.8:z,fall,j?.42*(1-j/tail)**1.7:1)}
put(l);end=Math.max(end,t+life*1.15+.5);return t},
draw(t){if(stopped)return false;says=says.filter(([at,f])=>{if(t<at)return true;f();return false});g.clearColor(0,0,0,0);g.clear(g.COLOR_BUFFER_BIT);if(t>end){head=used=0;return false}g.uniform2f(u.size,W,H);g.uniform1f(u.t,t);g.uniform1f(u.px,K*Math.min(1.35,.7+H/2200));g.drawArrays(g.POINTS,0,used);return true},
clear(){says=[];end=0;head=used=0;if(!stopped){g.clearColor(0,0,0,0);g.clear(g.COLOR_BUFFER_BIT)}},stop(){F.clear();stopped=true;g.getExtension('WEBGL_lose_context')?.loseContext()}};return F};
