// What the album is made of, on the stage of cinema.js: all your cards standing in a row in space, a sealed pack at the end of it, and the eight goals of a card as crystals.
//   const A=ALBUM.hall(C,[{picture,tier}|{sealed}])   the row. A.to(i) turns it there, with a spring. A.hit(x,y): which of them is under the mouse
//   A.live=P   the real card (PACK) takes the place of the picture in the middle as soon as the row stands still   A.enter() drops the first one in   A.wave(power,tone)   A.dissolve(done)   it turns to embers
//   A.down(x,y), A.move(x,y), A.up()   the hand   A.frame(dt,t), A.list()
//   const G=ALBUM.stars(C)   G.place([[x,y,size],…],[cx,cy])   G.start(goals,color,tell)   they fly out of the card, tell(i) when one is there   G.stop()   G.over(i)   G.frame(dt,t), G.list()
const ALBUM=(()=>{const S=SHOW,{ink,cloth,luck,GLOW,NOISE,LIGHT}=CINEMA,{HOLO,CW,CH}=PACK,KEEP={transparent:true,blending:S.CustomBlending,blendEquation:S.AddEquation,blendSrc:S.OneFactor,blendDst:S.OneMinusSrcAlphaFactor};
// The pictures of cards were developed once already. This takes that back, so that they look the same when they are filmed again.
const RAW=`vec3 raw(vec3 y){y=mat3(.64304,.05927,.00596,.31119,.93144,.06393,.04578,.00929,.93012)*min(y,vec3(.985));vec3 a=1.-y*.983729,b=.0245786-y*.4329510,d=.000090537+y*.238081;y=(-b+sqrt(b*b+4.*a*d))/(2.*a);return max(mat3(1.76474,-.14703,-.03634,-.67578,1.16025,-.16244,-.08896,-.01322,1.19877)*y,0.)/1.18;}`;
const smooth=t=>{t=Math.min(1,Math.max(0,t));return t*t*(3-2*t)},out=t=>1-(1-Math.min(1,Math.max(0,t)))**4,spring=(x,v,to,k,z,dt)=>{v+=(-k*k*(x-to)-2*z*k*v)*dt;return[x+v*dt,v]};
function hall(C,items,{rear=null}={}){const scene=new S.Scene,camera=new S.PerspectiveCamera(26,1,.5,90),slab=PACK.board(),foil=new S.PlaneGeometry(PACK.W*2,PACK.H*2),time={value:0},tone={value:new S.Color(1,1,1)},back={value:rear?cloth(rear,false):null},halo=PACK.halo(tone,time),age=halo.material.uniforms.age;halo.position.z=-1.9;scene.add(halo);
let bursts=null,all=[],pos=0,vp=0,goal=0,T=0,vw=1,vh=1,px=1,tall=5.8,low=0,W=0,mx=0,my=0,tx=0,ty=0,vx=0,vy=0,spin=0,vs=0,grab=null,drag=null,shake=0,power=0,powerTo=0,over=-1,came=9,gone=null,live=null,still=false;
/// One of them. It is a picture on a real card, with the foil of its tier on top.
const stand=it=>{const sealed=!!it.sealed,u={pic:{value:null},back,rank:{value:new S.Color(sealed?'#dfe4f2':TIERS[it.tier||0][1])},tier:{value:sealed?-1:it.tier||0},time,dim:{value:0},far:{value:0},gone:{value:0},flash:{value:0}},m=new S.Mesh(sealed?foil:slab,ink({...KEEP,uniforms:u,
vertexShader:'in vec3 position,normal;out vec3 l,k,v;void main(){l=position;k=normal;v=(inverse(modelMatrix)*vec4(cameraPosition,1)).xyz-position;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1);}',
fragmentShader:NOISE+HOLO+RAW+`in vec3 l,k,v;uniform sampler2D pic,back;uniform vec3 rank;uniform float tier,time,dim,far,gone,flash;
void main(){bool pack=tier<0.;vec2 size=pack?vec2(${PACK.W*2},${PACK.H*2}):vec2(${CW},${CH}),p=l.xy/size+.5,t=clamp(v.xy/max(abs(v.z),.001),-1.4,1.4);vec3 c;float a=1.;
if(!pack&&abs(k.z)<.5){c=mix(vec3(.62,.64,.68),rank,tier<.5?.15:.7)*.55;}
else{bool behind=k.z<0.&&!pack;if(behind){p.x=1.-p.x;t.x=-t.x;}float s=dot(p-.5,vec2(.86,.55))*1.25-t.x*1.55-t.y*.95+.06*sin(time*.5),gl=exp(-s*s*9.),thin=exp(-(s-.36)*(s-.36)*150.);
if(behind){vec4 m=texture(back,p,far*3.);vec3 hue=rainbow(length((p-.5)*size)*.5-dot(t,vec2(1.2,.9)));c=vec3(.0085,.0095,.012)+hue*m.g*(.10+1.5*gl);c=mix(c,mix(vec3(.85,.88,.95),rank,.6)*(.6+.8*gl),m.r);}
else{vec4 q=texture(pic,p,far*2.6);a=q.a;c=raw(q.rgb/max(q.a,.001)*(pack?.90:1.));float lum=dot(c,vec3(.3,.55,.15));
if(pack){vec3 hue=pastel(p.y*.7+t.x*1.4+t.y);c*=.62+.75*gl;c+=hue*(gl*.07+thin*.10)*(.25+min(lum,1.));}
else{vec2 e=.5*size-abs(l.xy);float rim=1.-smoothstep(.035,.075,min(e.x,e.y));c*=1.+rim*(.9*gl-.25);c+=pastel(p.y*.6+t.x*1.2+t.y*.8+p.x*.3)*gl*lum*(tier<.5?.12:.34);if(far<.6)c+=holo(p,t,tier,rank)*(.012+.72*lum)*(.18+1.1*gl)*.8;}
c+=vec3(1.,.985,.96)*(gl*.035+thin*.07);}}
c=c*dim+flash*mix(vec3(1),rank,.25);
// Deleted: it burns away from one side, and what is left of an edge glows.
if(gone>0.){float n=fbm(p*vec2(5.,7.))*.55+p.y*.62+.10*noise(p*42.),d=n-gone*1.35+.08;if(d<0.)discard;c=mix(c,vec3(.01),smoothstep(.10,.0,d)*.9)+(mix(vec3(1.,.36,.08),rank,.35)*exp(-d*d*2600.)*14.+vec3(1.,.72,.38)*exp(-d*d*22000.)*22.);}
o=vec4(c*a,a);}`}));m.frustumCulled=false;const r=new S.Group;r.add(m);scene.add(r);
const it_={r,m,u,seed:Math.random()*9,up:0,ok:false,w:0,wx:0,sealed};const i=new Image;i.onload=()=>{if(!it_.dead){u.pic.value=cloth(i);it_.ok=true;A.wake()}};i.src=it.sealed||it.picture;return it_};
/// Where something stands that is o places away from the middle.
const place=o=>{const a=Math.abs(o),s=Math.sign(o),k=smooth(a);return[s*(k*W+Math.max(0,a-1)*2.4),-3.4*k-Math.max(0,a-1)*1.3,-s*k*.86]};
const ray=new S.Raycaster,v2=new S.Vector2,A={scene,camera,wake(){},get at(){return goal},get pos(){return pos},get still(){return still},get near(){return still||!drag&&Math.abs(pos-goal)<.10},get busy(){return !still||came<2||age.value>0||!!gone||Math.abs(vs)>.002||!!grab},
set live(p){live=p;if(p){p.hold(pose);A.dress()}},get live(){return live},dress(){if(live){live.size(vw,vh,px*900/vh);live.seat(.7,CH/tall,low,0,0)}},
size(w,h,k,o){vw=w;vh=h;px=k*h/900;tall=CH/o.high;low=o.low;camera.aspect=w/h;const d=tall/2/Math.tan(camera.fov*Math.PI/360)+3.4;W=Math.max(3.1,Math.min(7.4,d*Math.tan(camera.fov*Math.PI/360)*camera.aspect*.97));if(bursts)bursts.material.uniforms.px.value=px;A.dress()},
/// Turns the row. now: without a movement.
to(i,now=false){if(i!==goal)still=false;goal=i;if(now){pos=i;vp=0}spin%=Math.PI*2},
swap(list,i){const old=all;all=list.map(it=>old.find(o=>o.of===it)||Object.assign(stand(it),{of:it}));for(const o of old)if(!all.includes(o)){o.dead=true;scene.remove(o.r);o.u.pic.value?.dispose();o.m.material.dispose()}const d=pos-goal;goal=i;pos=i+d;still=false},
enter(){came=0;still=false},wave(p,hard=1,many=0){age.value=.001;powerTo=p;shake=Math.max(shake,hard);if(bursts){scene.remove(bursts);bursts.geometry.dispose();bursts.material.dispose();bursts=null}if(many){bursts=PACK.burst(tone,age,many);bursts.material.uniforms.px.value=px;scene.add(bursts)}},glow(p){powerTo=p},
flash(v=1.6){const o=all[goal];if(o)o.fl=v;live?.flash(v)},dissolve(then){const o=all[goal];if(!o)return then();gone={o,then,k:0};powerTo=0},
hit(x,y){v2.set(x/vw*2-1,1-y/vh*2);ray.setFromCamera(v2,camera);const h=ray.intersectObjects(all.map(o=>o.m),false)[0];return h?all.findIndex(o=>o.m===h.object):-1},
hover(x,y){const i=x===null?-1:A.hit(x,y);if(i!==over){over=i;if(i>=0&&all[i].sealed)all[i].wx=5}return i},
down(x,y){const i=A.hit(x,y);if(i===goal&&still){grab={x,was:spin};return'card'}drag={x,from:pos,i,far:0};return i>=0?'other':'row'},
move(x,y){mx=x/vw*2-1;my=1-y/vh*2;if(grab){const n=grab.was+(x-grab.x)*.0085;vs=n-spin;spin=n}else if(drag){drag.far=Math.max(drag.far,Math.abs(x-drag.x));if(drag.far>6){still=false;pos=Math.max(-.35,Math.min(all.length-.65,drag.from-(x-drag.x)/vw*2.4));vp=0}}},
/// Lets go. Gives back where the row should turn to.
up(){if(grab){const g=grab;grab=null;return Math.abs(vs)<.004&&Math.abs(spin-g.was)<.02?'tap':null}if(!drag)return null;const d=drag;drag=null;if(d.far<=6)return d.i>=0?d.i:null;const way=pos-d.from;return Math.max(0,Math.min(all.length-1,Math.abs(way)>.12?Math.round(d.from)+Math.sign(way)*Math.max(1,Math.round(Math.abs(way))):Math.round(d.from)))},
frame(dt,t){T=t;time.value=t;if(!drag){[pos,vp]=spring(pos,vp,goal,8.6,.80,dt);if(!still&&Math.abs(pos-goal)<.0035&&Math.abs(vp)<.03){pos=goal;vp=0;still=true}}
if(came<2)came+=dt;const calm=grab?.25:1,ax=-my*.30+Math.sin(t*.83)*.045*calm,ay=mx*.40+Math.sin(t*.61+1)*.085*calm;[tx,vx]=spring(tx,vx,ax,11,.62,dt);[ty,vy]=spring(ty,vy,ay,11,.62,dt);
if(!grab){const to=Math.round((spin+vs*7)/Math.PI/2)*Math.PI*2;if(Math.abs(vs)>.0004||Math.abs(spin-to)>.0004){vs+=(-60*(spin-to)*dt-9.5*vs)*dt;spin+=vs*(dt*60)}else{spin=to;vs=0}}
shake*=Math.exp(-dt*5.5);power+=(powerTo-power)*(1-Math.exp(-dt*3.2));if(all[goal])tone.value.lerp(all[goal].u.rank.value,came<1?1:1-Math.exp(-dt*7));halo.material.uniforms.power.value=power*(1-Math.min(1,Math.abs(pos-goal)));if(age.value>0){age.value+=dt;if(age.value>5)age.value=0}if(bursts)bursts.visible=age.value>0;
// The first one falls in from above, turning, and lands.
const j=shake*.05,k=out(came/1.15),fall=(1-k)*5.5,turn=(1-k)*Math.PI*2.4;
all.forEach((o,i)=>{const q=place(i-pos),mid=Math.max(0,1-Math.abs(i-pos)),e=smooth(mid),hot=i===over?1:0;o.up+=(hot-o.up)*(1-Math.exp(-dt*12));o.w+=dt;o.wx*=Math.exp(-dt*3.4);const w=o.sealed?Math.sin(o.w*21)*o.wx*.018:0;
o.r.position.set(q[0]+(i===goal?Math.sin(t*71)*j:0),Math.sin(t*.9+(i===goal?0:o.seed))*.045+(i===goal?Math.cos(t*83)*j+fall:0),q[1]+o.up*.55*(1-e));o.r.rotation.set(tx*e,q[2]*(1-.25*o.up)+ty*e,Math.sin(t*.47)*.012*e+w);const s=o.sealed?.74:1;o.r.scale.set(s,s,s);o.m.rotation.y=i===goal?spin*e+turn:0;
const show=o.ok?1:0;o.fade=(o.fade||0)+(show-(o.fade||0))*(1-Math.exp(-dt*7));o.u.dim.value=o.fade*(.30+.24*o.up+(.70-.24*o.up)*e)*(i===goal?Math.min(1,came*3):Math.min(1,Math.max(0,(came-.7)*1.6)));o.u.far.value=(1-e)*(1-.5*o.up);o.fl=(o.fl||0)*Math.exp(-dt*6);o.u.flash.value=o.fl;o.r.visible=o.fade>.004;o.r.renderOrder=-Math.abs(i-pos)});
if(gone){gone.k+=dt/1.25;gone.o.u.gone.value=Math.max(.0001,gone.k);if(gone.k>=1){const g=gone;gone=null;g.then()}}
const c=all[goal],on=live&&still&&came>=1.15&&!gone&&c;if(c){if(on)c.r.visible=false;c.r.updateMatrixWorld();pose.x=c.r.position.x;pose.y=c.r.position.y;pose.z=c.r.position.z;pose.rx=c.r.rotation.x;pose.ry=c.r.rotation.y;pose.rz=c.r.rotation.z;pose.spin=c.m.rotation.y}
A.shown=!!on;if(on)live.frame(dt,t);const d=tall/2/Math.tan(camera.fov*Math.PI/360),wide=Math.max(1,3.4/(tall*camera.aspect));camera.position.set(0,0,d*wide);camera.setViewOffset(vw,vh,0,low*vh,vw,vh);camera.updateMatrixWorld()},
get shake(){return shake},list(){return A.shown?[[scene,camera],...live.list()]:[[scene,camera]]},drop(){scene.traverse(o=>{o.geometry?.dispose();o.material?.dispose?.()})}},pose={x:0,y:0,z:0,rx:0,ry:0,rz:0,spin:0};
all=items.map(it=>Object.assign(stand(it),{of:it}));return A}

/// A star with four points and a ridge along each, so that it has sixteen flat sides.
const gem=()=>{const p=[],n=[],a=new S.Vector3,b=new S.Vector3,c=new S.Vector3;for(const z of[.42,-.42])for(let i=0;i<8;i++){const at=(k,v)=>{const r=k%2?.33:1,w=k*Math.PI/4;v.set(Math.sin(w)*r,Math.cos(w)*r,0)};a.set(0,0,z);at(i,b);at(i+1,c);const u=b.clone().sub(a).cross(c.clone().sub(a)).normalize();if(u.z*z<0)u.multiplyScalar(-1);for(const v of z>0?[a,c,b]:[a,b,c]){p.push(v.x,v.y,v.z);n.push(u.x,u.y,u.z)}}const g=new S.InstancedBufferGeometry;g.setAttribute('position',new S.Float32BufferAttribute(p,3));g.setAttribute('normal',new S.Float32BufferAttribute(n,3));g.instanceCount=8;return g};
function stars(C){const scene=new S.Scene,camera=new S.OrthographicCamera(0,1,0,-1,-400,400),N=8,vec=()=>Array.from({length:N},()=>new S.Vector4),A={value:vec()},B={value:vec()},Q={value:vec()},rank={value:new S.Color(1,1,1)},time={value:0},shown={value:0};
const HEAD=`uniform vec4 A[8],B[8],Q[8];`;
// Crystal: what is around it is mirrored in its sides, and it is filled with light as far as you came.
const m=new S.Mesh(gem(),ink({uniforms:{A,B,rank,time,tone:C.tone},vertexShader:HEAD.replace(',Q[8]','')+`in vec3 position,normal;out vec3 l,n;flat out vec4 a,b;void main(){a=A[gl_InstanceID];b=B[gl_InstanceID];l=position;float c=cos(b.x),s=sin(b.x),e=cos(b.w),f=sin(b.w);vec3 p=vec3(c*position.x+s*position.z,position.y,c*position.z-s*position.x);n=vec3(c*normal.x+s*normal.z,normal.y,c*normal.z-s*normal.x);p=vec3(p.x,e*p.y-f*p.z,f*p.y+e*p.z);n=vec3(n.x,e*n.y-f*n.z,f*n.y+e*n.z);gl_Position=projectionMatrix*viewMatrix*vec4(vec3(a.x,-a.y,0.)+p*a.z,1);}`,
fragmentShader:LIGHT+`in vec3 l,n;flat in vec4 a,b;uniform vec3 rank;uniform float time;void main(){vec3 m=normalize(n);if(m.z<0.)m=-m;vec3 d=vec3(0,0,-1),r=reflect(d,m);float f=.05+.95*pow(1.-m.z,3.2),got=b.z,lv=mix(-1.1,1.1,a.w),y=l.y-lv-.035*sin(l.x*9.+time*2.6+b.x)*step(.02,a.w)*(1.-got),wet=1.-smoothstep(-.015,.015,y);
vec3 q=refract(d,m,.62);float side=pow(max(0.,dot(m,normalize(vec3(-.45,.62,.64)))),2.2),deep=exp(-dot(l.xy,l.xy)*3.4);
vec3 c=studio(r)*f*.55+studio(normalize(vec3(q.xy*2.2,.55)))*.020+rank*(.012+.05*side);
c+=wet*rank*(.10+.62*side+.55*deep)*(.62+.85*got)+exp(-y*y*900.)*step(.02,a.w)*(1.-got)*rank*1.9*smoothstep(1.,.2,abs(l.x)*2.);
c+=got*(mix(rank,vec3(1),.45)*deep*.85+vec3(1)*pow(side,6.)*.8)*(1.+.8*b.y);c+=b.y*rank*(.12+.5*side);o=vec4(c,1.);}`}));m.frustumCulled=false;
/// The line of light behind one that flies.
const tg=new S.InstancedBufferGeometry;{const p=new S.PlaneGeometry(1,1);tg.index=p.index;tg.setAttribute('position',p.attributes.position);tg.instanceCount=N}
const trail=new S.Mesh(tg,ink({...GLOW,uniforms:{A,Q,rank},vertexShader:HEAD.replace('B[8],','')+`in vec3 position;out vec3 v;void main(){vec4 a=A[gl_InstanceID],q=Q[gl_InstanceID];vec2 d=a.xy-q.xy;float L=length(d);d=L>.01?d/L:vec2(1,0);vec2 p=mix(q.xy,a.xy,position.y+.5)+vec2(-d.y,d.x)*position.x*a.z*1.1;v=vec3(position.x*2.,position.y+.5,q.z);gl_Position=projectionMatrix*viewMatrix*vec4(p.x,-p.y,-50.,1);}`,fragmentShader:`in vec3 v;uniform vec3 rank;void main(){float w=1.-smoothstep(0.,mix(.15,1.,v.y),abs(v.x));o=vec4(mix(rank,vec3(1),.35)*w*w*v.y*v.y*v.z*1.7,0.);}`}));trail.frustumCulled=false;
/// Dust on the orbit that the stars lie on. Over and under the card it fades away.
const ND=900,dg=new S.BufferGeometry,ds=new Float32Array(ND*4),rnd=luck(21);for(let i=0;i<ND;i++)ds.set([rnd()*6.2832,(rnd()+rnd()+rnd()-1.5)*.9,rnd(),rnd()],i*4);dg.setAttribute('position',new S.BufferAttribute(new Float32Array(ND*3),3));dg.setAttribute('seed',new S.BufferAttribute(ds,4));
const orbit={value:new S.Vector4},dust=new S.Points(dg,ink({...GLOW,uniforms:{orbit,rank,time,shown,px:{value:1}},vertexShader:`in vec3 position;in vec4 seed;uniform vec4 orbit;uniform float time,shown,px;out float a;out float h;void main(){float w=seed.x+time*(.030+.035*seed.z)+(1.-shown)*1.6,c=cos(w),k=1.+seed.y*.10;vec2 p=orbit.xy+orbit.zw*vec2(c,sin(w))*k*mix(.45,1.,shown);a=smoothstep(.42,.86,abs(c))*shown*(.35+.65*seed.w*seed.w)*(.65+.35*sin(time*(1.+2.*seed.z)+seed.x*40.));h=seed.z;gl_Position=projectionMatrix*viewMatrix*vec4(p.x,-p.y,-90.,1);gl_PointSize=a>.004?px*(1.3+2.6*pow(seed.w,5.)):0.;}`,fragmentShader:`in float a,h;uniform vec3 rank;void main(){float r=length(gl_PointCoord-.5)*2.;o=vec4(mix(rank,vec3(.8,.88,1.),step(.6,h)*.8)*smoothstep(1.,.1,r)*a*.62,0.);}`}));dust.frustumCulled=false;scene.add(dust,trail,m);
let spots=[],mid=[0,0],goals=[],T=0,began=-1,off=-1,over=-1,tell=()=>{};const st=Array.from({length:N},(_,i)=>({k:0,ry:0,v:0,hot:0,fill:0,said:false,pop:0,done:false}));const ORDER=[0,4,1,5,2,6,3,7],DELAY=i=>.05+ORDER.indexOf(i)*.075,FLY=.62;
return{scene,camera,get busy(){return began>=0&&T-began<2.4||off>=0||st.some(s=>s.hot>.01||Math.abs(s.v)>.05)},
size(w,h,k){camera.right=w;camera.bottom=-h;camera.updateProjectionMatrix();dust.material.uniforms.px.value=k},place(l,c,rx,ry){spots=l;mid=c;orbit.value.set(c[0],c[1],rx,ry)},
start(g,color,f){goals=g;rank.value.set(color);tell=f;began=T;off=-1;for(const s of st)Object.assign(s,{k:0,fill:0,said:false,done:false,pop:0,ry:-2.6,v:0})},stop(){if(began>=0&&off<0)off=T},over(i){over=i;if(i>=0){st[i].v+=9;st[i].pop=T}},
frame(dt,t){T=t;time.value=t;const leaving=off>=0?Math.min(1,(t-off)/.26):0;if(leaving>=1){began=-1;off=-1}scene.visible=began>=0;if(began<0)return;shown.value=smooth((t-began)/1.5)*(1-leaving);
for(let i=0;i<N;i++){const s=st[i],p=spots[i],g=goals[i];if(!p||!g){A.value[i].set(0,0,0,0);Q.value[i].set(0,0,0,0);continue}const e=t-began-DELAY(i),raw=e/FLY,k=out(raw)*(1-leaving*leaving),b=out(raw-.16)*(1-leaving*leaving),side=p[0]<mid[0]?-1:1,arc=q=>Math.sin(Math.PI*q)*-46*(i%4<2?1:-1),at=q=>[mid[0]+(p[0]-mid[0])*q,mid[1]+(p[1]-mid[1])*q+arc(q)];
if(!s.said&&raw>.55&&off<0){s.said=true;s.pop=t;s.v+=7;tell(i)}const full=Math.min(1,g[1]/Math.max(1,g[2]));s.fill=full*out((e-.36)/1.15);const got=g[1]>=g[2]?smooth((e-1.0)/.35):0;if(got>.5&&!s.done){s.done=true;s.v+=8;s.pop=t}
s.hot+=((over===i?1:0)-s.hot)*(1-Math.exp(-dt*14));const rest=Math.sin(t*.7+i*1.7)*.42;s.v+=(-22*(s.ry-rest)-5.2*s.v)*dt;s.ry+=s.v*dt;const since=t-s.pop,beat=since<1.2?Math.exp(-since*5)*Math.cos(since*17)*.22:0,z=p[2]*Math.min(1,Math.max(0,raw*2.2))*(1+.20*s.hot+beat)*(1-leaving);
const a=at(k),q=at(b);A.value[i].set(a[0],a[1]+Math.sin(t*1.1+i)*1.4,Math.max(0,z),s.fill);B.value[i].set(s.ry,s.hot,got,.16+.10*Math.sin(t*.9+i*2.));Q.value[i].set(q[0],q[1],raw>0&&raw<1.1?Math.min(1,raw*5)*(1-smooth((raw-.5)/.6)):0,0)}},
list(){return began>=0?[[scene,camera]]:[]},drop(){scene.traverse(o=>{o.geometry?.dispose();o.material?.dispose?.()})}}}
return{hall,stars}})();
