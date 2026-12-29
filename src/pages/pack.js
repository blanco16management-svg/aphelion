// The end of Aphelion Wrapped: a sealed foil pack with one card in it. You cut it open along the top, peel the wrapper off and the card turns over.
// The card is yours alone: your galaxy, your type and your numbers, printed on foil that shines in all colors when you tilt it.
//   const P=pack(C,{art,tone,arms,tier,print,wrap,tell})   C: the stage of cinema.js. art: a canvas with your galaxy. print(kind): paints the card and gives back its canvases. wrap: the same for the pack
//   tier: how rare it is, 0 to 4. You see it in the light that comes out of the pack before you see it on the card. Without wrap there is no pack, only the card: P.show(from) and P.leave(to), or P.hold(o) and you move it, and P.drop() at the end. PACK.ready: its foil is there
//   P.arrive()   it comes flying. P.down(x,y), P.move(x,y), P.up()   the hand. P.open()   does it by itself
//   P.frame(dt,t) moves everything, P.list() is what to film, P.look() how. P.again() after what is printed changed. P.picture(w,h,high) a photo of the card
//   tell(what): 'sealed','cutting','cut','peeling','peeled','turned'
const PACK=(()=>{const S=SHOW,{cloth,ink,crowd,luck,GLOW,NOISE,LIGHT}=CINEMA;
/// Half as wide and half as high as the pack is, where its sealed ends begin, and where you cut. The card is 2.5 by 3.5, like every trading card.
const W=1.42,H=2.36,SEAL=2.03,CUT=1.87,CW=2.5,CH=3.5,THICK=.032;
// How the foil lies: thin at its sealed ends, round where the card is, with folds that run in from the ends. Then what your hand did to it.
const FORM=`
uniform float side,strip,gape,roll;uniform vec4 fold;uniform vec3 bend;const float W=${W},SEAL=${SEAL},CUT=${CUT};
vec3 form(vec2 p){float ax=min(1.,abs(p.x)/W),ay=abs(p.y),far=max(0.,SEAL-ay),fx=pow(max(0.,1.-pow(ax,3.4)),.6),fy=smoothstep(0.,.95,far);
float z=.012+.175*fx*fy+(sin(p.x*11.+sin(p.x*4.7+p.y)*1.7)*.5+sin(p.x*23.+1.7)*.24)*.017*exp(-far*2.4)*step(ay,SEAL)*fx;
// Cut open, its mouth stands apart a little.
if(strip<.5)z+=gape*.10*exp(-(CUT-p.y)*2.2)*(1.-ax*ax);vec3 q=vec3(p,z*side);
// The strip that is already cut bends up and towards you, and the rest still holds it.
if(strip>.5&&bend.z>0.){float d=bend.x<0.?bend.y-p.x:p.x-bend.y;if(d>0.){float a=min(d*bend.z,2.2),r=d-a/bend.z,on=sin(a)/bend.z+r*cos(a),off=(1.-cos(a))/bend.z+r*sin(a);q.x=bend.y+(bend.x<0.?-on:on);q.z+=off*.72;q.y+=off*.50;}}
// The wrapper rolls off around a line that follows your hand.
if(roll>0.){float s=dot(fold.xy-q.xy,fold.zw);if(s>0.){float f=s/roll,h=q.z;if(f<3.14159265){q.xy+=fold.zw*(s-roll*sin(f));q.z=roll*(1.-cos(f))+h*cos(f);}else{float b=s-3.14159265*roll;q.xy+=fold.zw*(s+b);q.z=2.*roll-h+.05*b*b;}}}
return q;}`;
// How foil that was handled looks: the wrinkles are a photo of real foil (Foil003 from ambientCG, public domain). Only the long folds that run in from the
// pressed ends, and the fine ribs of those ends, are drawn on top, because every pack has them in the same place.
const FOIL=new Image,ready=new Promise(ok=>{FOIL.onload=()=>ok(true);FOIL.onerror=()=>ok(false);FOIL.src='{{foil}}'}),CREASE=NOISE+`uniform sampler2D foil;
float high(vec2 u){vec2 p=(u-.5)*vec2(${2*W},${2*H});float e=${SEAL}-abs(p.y),x=p.x+.10*noise(vec2(p.x*2.,p.y*1.4)),h=(abs(fract(x*3.1+.3*sign(p.y))-.5)*.030+abs(fract(x*7.3)-.5)*.011)*exp(-e*2.3)*(.35+noise(vec2(x*4.,sign(p.y)*7.)));
return mix(h,abs(fract(p.y*17.)-.5)*.020+noise(p*vec2(9.,2.))*.006,smoothstep(${SEAL-.02},${SEAL+.02},abs(p.y)));}
void main(){float e=.0011;vec2 k=vec2(${2*W},${2*H}),p=(uv-.5)*k;float h=high(uv),x=high(uv+vec2(e,0)),y=high(uv+vec2(0,e)),flat_=1.-smoothstep(${SEAL-.02},${SEAL+.02},abs(p.y))*.8;
vec2 a=texture(foil,p*vec2(.27,.21)+.13).xy*2.-1.,b=texture(foil,p.yx*vec2(.55,-.55)+.61).xy*2.-1.;vec3 n=normalize(vec3(vec2(-(x-h)/(e*k.x),-(y-h)/(e*k.y))+(a*.80+vec2(b.y,-b.x)*.18)*flat_,1.));o=vec4(n*.5+.5,1);}`;
// How the foil of each tier breaks the light, after the holographic effects of pokemon-cards-css by Simon Goellner (GPL-3.0): upright bars for Rare,
// slanted metal lines under bands of color for Epic, stepped diamonds for Legendary. p: where on the card. t: how it is tilted.
const HOLO=`
float tri(float x,float c,float w){return max(0.,1.-abs(x-c)/w);}
vec3 pastel(float x){return mix(vec3(1),.5+.5*cos(6.2831853*(x+vec3(0.,.33,.67))),.80);}
vec3 holo(vec2 p,vec2 t,float k,vec3 rank){if(k<1.5)return vec3(0);
if(k<2.5){float a=fract(p.x*1.30+t.x*.62+t.y*.14),b=fract(p.x*1.85-t.x*.40-t.y*.20),v=tri(a,.214,.085)+tri(a,.300,.05)+.8*(tri(b,.300,.11)+tri(b,.420,.07));return pastel(p.y*1.05+p.x*.38+t.x*.8+t.y*.9)*v;}
if(k<3.5){float d=dot(p,vec2(.73,.95)),a=fract(d*2.3+t.x*.95-t.y*.55),b=fract(d*3.4-t.x*1.25+t.y*.65),v=pow(tri(a,.375,.36),1.7)+.75*pow(tri(b,.375,.36),1.7);return pastel(p.y*1.5-t.y*1.5+p.x*.2-t.x*.3)*v;}
vec2 q=vec2(p.x+p.y*1.4,p.x-p.y*1.4)*2.7+vec2(t.x*1.5+t.y,t.x*1.5-t.y),f=floor(abs(fract(q)-.5)*2.*6.)/6.;return mix(rank*1.25,pastel(dot(p,vec2(.57,.82))*1.3-t.x*1.5-t.y),.42)*pow(abs(f.x-f.y),1.3)*1.35;}
`;
/// Something flat that only adds light.
const sheetOf=(w,h,f,uni,z=0)=>{const m=new S.Mesh(new S.PlaneGeometry(w,h),ink({...GLOW,uniforms:uni,vertexShader:'in vec3 position;in vec2 uv;out vec2 p;void main(){p=uv;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1);}',fragmentShader:NOISE+'in vec2 p;'+f}));m.position.z=z;m.renderOrder=5;m.frustumCulled=false;return m};
/// The light behind a card, with the wave that runs out of it when it turns over.
const halo_=(tone,time,z=-1.6)=>sheetOf(15,15,`uniform float age,power,time;uniform vec3 tone;void main(){vec2 q=(p-.5)*15.;float r=length(q),a=atan(q.y,q.x);vec2 e_=q/max(r,.001);float ray=pow(noise(e_*3.4+vec2(time*.10,3.))*.6+noise(e_*8.+vec2(9.,-time*.16))*.6,3.);vec3 c=mix(vec3(1),tone,.6)*(exp(-r*r*.16)*.34+ray*exp(-r*.62)*1.5)*power;
if(age>0.){float k=1.-exp(-age*2.6),e=(r-k*9.)/(.02+.055*k);c+=mix(vec3(1),tone,.6)*(exp(-e*e)*.75+exp(-abs(e)*.25)*.16)*exp(-age*2.8);}o=vec4(c,0.);}`,{age:{value:0},power:{value:0},time,tone},z);
/// Sparks that fly out from behind it, n of them.
const burst_=(tone,age,n)=>{const rnd=luck(5),g=new S.BufferGeometry,d=new Float32Array(n*4),s=new Float32Array(n*3);for(let i=0;i<n;i++){const a=rnd()*6.2832,z=rnd()*1.5-.5,v=2.5+9*rnd()**2;d.set([Math.cos(a),Math.sin(a),z,v],i*4);s.set([rnd(),rnd(),rnd()],i*3)}g.setAttribute('position',new S.BufferAttribute(new Float32Array(n*3),3));g.setAttribute('dir',new S.BufferAttribute(d,4));g.setAttribute('seed',new S.BufferAttribute(s,3));
const m=new S.Points(g,ink({...GLOW,uniforms:{age,px:{value:1},tone},vertexShader:'in vec4 dir;in vec3 seed;uniform float age,px;out vec3 s;out float a;void main(){float k=1.6+1.6*seed.x,d=dir.w*(1.-exp(-age*k))/k*1.6;vec3 p=vec3(dir.xy*d*vec2(1.1,1.),dir.z*d*.8-.3);p.y-=age*age*.28*(.3+seed.y);p.x+=sin(age*2.+seed.z*30.)*.06*age;float life=2.2+2.6*seed.y;a=age>0.?max(0.,1.-age/life)*min(1.,age*14.):0.;s=seed;gl_Position=projectionMatrix*viewMatrix*vec4(p,1);gl_PointSize=a>0.?px*(1.6+3.4*pow(seed.x,4.))/gl_Position.w*13.:0.;}',
fragmentShader:'in vec3 s;in float a;uniform float age;uniform vec3 tone;void main(){float r=length(gl_PointCoord-.5)*2.;vec3 c=s.z<.45?mix(tone,vec3(1),.2):s.z<.8?vec3(1.,.93,.82):vec3(1.,.72,.34);o=vec4(c*smoothstep(1.,.05,r)*a*(2.2+6.*exp(-age*3.))*(.65+.35*sin(age*9.+s.x*40.)),0.);}'}));m.frustumCulled=false;m.renderOrder=6;return m};
/// The card without anything on it.
const board=()=>{const shape=new S.Shape,r=.13,x=CW/2,y=CH/2;shape.moveTo(-x+r,-y);shape.lineTo(x-r,-y);shape.absarc(x-r,-y+r,r,-Math.PI/2,0);shape.lineTo(x,y-r);shape.absarc(x-r,y-r,r,0,Math.PI/2);shape.lineTo(-x+r,y);shape.absarc(-x+r,y-r,r,Math.PI/2,Math.PI);shape.lineTo(-x,-y+r);shape.absarc(-x+r,-y+r,r,Math.PI,Math.PI*1.5);const g=new S.ExtrudeGeometry(shape,{depth:THICK,bevelEnabled:false,curveSegments:10});g.translate(0,0,-THICK/2);return g};
function pack(C,{art,tone,arms=4,tier=0,print,wrap,tell=()=>{}}){const {R}=C,rank=new S.Color(TIERS[tier][1]),leak={value:tier?rank:C.tone.value},scene=new S.Scene,camera=new S.PerspectiveCamera(26,1,.5,80),root=new S.Group,sheets=new S.Group,strips=new S.Group,front=new S.Group,back=new S.Group,flip=new S.Group;
scene.add(root);root.add(sheets,flip);sheets.add(strips,front,back);scene.environment=C.env;const key=new S.DirectionalLight(0xffffff,1.1),rim=new S.DirectionalLight(new S.Color(...tone),1.2);key.position.set(-3,4,7);rim.position.set(5,-1,4);scene.add(key,rim);
const u={gape:{value:0},roll:{value:0},fold:{value:new S.Vector4(0,9,0,-1)},bend:{value:new S.Vector3(-1,-W,0)},hot:{value:0},lit:{value:0},time:{value:0},tone:C.tone},paper=wrap?.(),A=paper&&cloth(paper.ink),M=paper&&cloth(paper.mask,false),rough=paper&&cloth(FOIL,false);if(rough)rough.wrapS=rough.wrapT=S.RepeatWrapping;const crease=paper&&C.paint(640,1064,CREASE,{foil:{value:rough}});rough?.dispose();
const foil=(side,strip)=>{const m=new S.MeshPhysicalMaterial({map:A,emissiveMap:A,emissive:0xffffff,emissiveIntensity:.24,metalnessMap:M,roughnessMap:M,metalness:1,roughness:1,normalMap:crease,normalScale:new S.Vector2(.85,.85),envMapIntensity:.5,clearcoat:.5,clearcoatRoughness:.12,iridescence:.6,iridescenceIOR:1.6,iridescenceThicknessMinimum:240,iridescenceThicknessMaximum:420,side:S.DoubleSide});
m.onBeforeCompile=s=>{Object.assign(s.uniforms,{gape:u.gape,fold:u.fold,bend:u.bend,hot:u.hot,lit:u.lit,tone:leak,roll:side>0&&!strip?u.roll:{value:0},side:{value:side},strip:{value:strip?1:0}});
s.vertexShader=s.vertexShader.replace('#include <common>','#include <common>\nvarying vec2 at;varying float deep;'+FORM).replace('#include <beginnormal_vertex>','vec3 q0=form(position.xy),qx=form(position.xy+vec2(.004,0.)),qy=form(position.xy+vec2(0.,.004));vec3 objectNormal=normalize(cross(qx-q0,qy-q0));at=position.xy;').replace('#include <begin_vertex>','vec3 transformed=q0;deep=q0.z;');
s.fragmentShader=s.fragmentShader.replace('#include <common>','#include <common>\nvarying vec2 at;varying float deep;uniform float side,strip,hot,lit;uniform vec3 bend,tone;')
.replace('#include <map_fragment>',`#include <map_fragment>
if(abs(at.y)>${H}-.062*abs(fract(at.x*8.8)-.5)*2.)discard;bool in_=gl_FrontFacing==(side<0.);float heal=bend.x<0.?bend.y-at.x:at.x-bend.y;if(in_)diffuseColor.rgb=vec3(.40,.415,.45);else if(side<0.)diffuseColor.rgb*=.8;`)
.replace('#include <metalnessmap_fragment>','#include <metalnessmap_fragment>\nif(in_){metalnessFactor=1.;roughnessFactor=.24;}')
// Printed foil keeps its own colors, and only the bare metal plays with the light.
.replace('#include <lights_physical_fragment>','#include <lights_physical_fragment>\nmaterial.iridescence*=in_?.55:.10+.5*smoothstep(.7,1.,texelMetalness.b);')
// Where it was just cut it glows, and cools down behind your hand.
.replace('#include <emissivemap_fragment>',`#include <emissivemap_fragment>
if(in_)totalEmissiveRadiance=vec3(0.);else totalEmissiveRadiance+=diffuseColor.rgb*texelMetalness.r*.26;float near=abs(at.y-${CUT}),glow=heal>0.?exp(-heal*1.5)*hot:0.;totalEmissiveRadiance+=mix(vec3(1.,.36,.08),vec3(1.,.86,.62),glow)*(exp(-near*95.)*16.+exp(-near*13.)*.9)*glow;
if(in_&&strip<.5)totalEmissiveRadiance+=mix(vec3(1),tone,${tier?.9:.6})*lit*.16*exp(-(${CUT}-at.y)*.9);
// Before anybody cuts, a dashed line shows where.
if(!in_&&side>0.&&heal<=0.){float dash=step(.42,fract(at.x*7.))*(1.-smoothstep(.006,.011,near));totalEmissiveRadiance+=vec3(.95)*dash*.85;}`)};return m};
const sheet=(side,strip)=>{const lo=strip?CUT:-H,hi=strip?H:CUT,g=new S.PlaneGeometry(2*W,hi-lo,strip?120:110,strip?10:150);g.translate(0,(hi+lo)/2,0);const uv=g.attributes.uv,p=g.attributes.position;for(let i=0;i<uv.count;i++)uv.setXY(i,p.getX(i)/(2*W)+.5,p.getY(i)/(2*H)+.5);const m=new S.Mesh(g,foil(side,strip));m.frustumCulled=false;return m};
if(paper){front.add(sheet(1,false));back.add(sheet(-1,false));strips.add(sheet(1,true),sheet(-1,true))}
// ── the card ──
const cg=board();let page=print();const sky=cloth(art),K={sky:{value:sky},face:{value:cloth(page.ink)},mask:{value:cloth(page.mask,false)},rear:{value:cloth(page.rear,false)},tone:C.tone,time:u.time,flash:{value:0},wake:{value:1},arms:{value:arms},rank:{value:rank},tier:{value:tier},mid:{value:new S.Vector2(...page.mid)}};
const card=new S.Mesh(cg,ink({uniforms:K,vertexShader:`in vec3 position,normal;out vec3 l,n,k,w,v;void main(){l=position;k=normal;vec4 p=modelMatrix*vec4(position,1);w=p.xyz;n=mat3(modelMatrix)*normal;v=(inverse(modelMatrix)*vec4(cameraPosition,1)).xyz-position;gl_Position=projectionMatrix*viewMatrix*p;}`,
fragmentShader:NOISE+HOLO+`in vec3 l,n,k,w,v;uniform sampler2D sky,face,mask,rear;uniform vec3 tone,rank;uniform float time,flash,wake,arms,tier;uniform vec2 mid;
/// Stars that lie deeper than the print, so they move the other way when you tilt it.
vec3 deep(vec2 p,float N,float s){vec2 g=p*N,i=floor(g),h=hash2(i+s),d=g-i-.2-.6*h;float b=hash(i+s*3.1);float tw=.6+.4*sin(time*(1.+3.*h.x)+b*40.);return mix(vec3(.7,.82,1.),vec3(1.,.86,.7),h.y)*exp(-dot(d,d)*(620.+2400.*b))*step(.55,b)*tw*(.4+2.2*b*b);}
/// Foil that is broken into pieces, like ice. Each of them faces its own way: when it flashes, and how near its edge is.
vec3 ice(vec2 p,vec2 t){vec2 g=p*vec2(7.,9.8),i=floor(g),f=g-i,id=vec2(0);float a=9.,b=9.;for(int y=-1;y<2;y++)for(int x=-1;x<2;x++){vec2 o_=vec2(x,y),h=hash2(i+o_+7.),d=o_+.1+.8*h-f;float e=dot(d,d);if(e<a){b=a;a=e;id=i+o_;}else if(e<b)b=e;}vec2 h=hash2(id+3.);return vec3(pow(max(0.,cos(dot(t,(h-.5)*17.)+h.x*6.28+time*.16)),7.),1.-smoothstep(.0,.055,sqrt(b)-sqrt(a)),h.y);}
float foil(float s){return .36+.74*pow(.5+.5*cos(s*6.2831853),5.)+.35*pow(.5+.5*cos(s*15.1+1.3),9.);}
void main(){vec2 p=l.xy/vec2(${CW},${CH})+.5;float up=k.z;if(abs(up)<.5){float e=abs(l.z)/${THICK/2};vec3 c=mix(vec3(.62,.64,.68),rank,tier<.5?.15:.7)*(.35+.8*pow(max(0.,dot(normalize(n),normalize(vec3(-.4,.6,.7)))),2.));o=vec4(c*wake+flash,1);return;}
vec2 t=clamp(v.xy/abs(v.z),-1.4,1.4);vec3 c;
// One band of light runs over it when it is tilted, and the colors of the foil hang on it.
if(up<0.){p.x=1.-p.x;t.x=-t.x;}float s=dot(p-.5,vec2(.86,.55))*1.25-t.x*1.55-t.y*.95+.06*sin(time*.5),gl=exp(-s*s*9.),thin=exp(-(s-.36)*(s-.36)*150.)+.6*exp(-(s+.44)*(s+.44)*260.);
if(up>0.){vec4 m=texture(mask,p),f=texture(face,p);vec2 q=p-t*.045;vec3 a=texture(sky,(q-.5)*.93+.5).rgb;a*=a*1.1+.55;float lum=dot(a,vec3(.3,.55,.15));
vec2 d=(p-mid)*vec2(${CW},${CH});float r=length(d),an=atan(d.y,d.x),arm=an*arms/6.2831853+log(r+.08)*1.55;
c=a*1.12+(deep(p-t*.10,17.,1.)*.55+deep(p-t*.17,10.,7.)*.8)*(1.-m.b);c*=mix(1.,.15,m.b);
vec3 hue=vec3(1.06,.74,1.12)*rainbow(r*.42+dot(t,vec2(1.15,.8))+.12*sin(arm*6.2831853)+p.y*.35);float turn=pow(.5+.5*cos(6.2831853*(arm-t.x*2.2+t.y*1.4)),3.);
float keep=1.-.80*m.b,crisp=exp(-s*s*34.),rich=tier<.5?.34:tier<1.5?.66:tier<2.5?1.:1.18;if(tier>3.5)hue=mix(hue,rank*1.5,.34);c+=rich*hue*(gl*(.012+1.15*lum)+crisp*(.075+.9*lum)+turn*(.012+.60*lum)*(.35+gl)*(tier>1.5?.5:1.))*keep*.70;c+=holo(p,t,tier,rank)*(.020+1.05*lum)*(.30+1.25*gl)*keep*.45;
// Glitter: every grain faces its own way, and catches the light for a moment.
{vec2 g=p*vec2(210.,294.),i=floor(g),h=hash2(i);float e=hash(i+31.),z=sin(dot(t,(h-.5)*95.)+e*40.+time*.35);vec2 b=g-i-.5;c+=mix(vec3(1),hue,.55)*pow(max(0.,z),34.)*step(.62,e)*exp(-dot(b,b)*9.)*(.30+2.1*gl)*keep*keep*min(1.35,tier*.5);}
if(tier>2.5){vec3 k_=ice(p,t);float on=mix(1.,.30,m.b);c+=mix(hue,rank*1.4,tier>3.5?.55:.25)*(k_.x*(.075+.85*lum)+k_.y*(.018+.10*k_.x+.30*gl*lum))*on;}
// The last tier has rays of gold that turn with your hand.
if(tier>3.5){float w=pow(.5+.5*cos(an*16.+t.x*9.-t.y*6.+time*.22),9.);c+=rank*w*(.030+.42*lum+.16*gl)*smoothstep(.12,.9,r)*mix(1.,.38,m.b);}
// The drawing of your type floats a little above the galaxy.
float line=texture(mask,p+t*.012).g;c+=mix(vec3(1),mix(tone,vec3(1),.35),.35)*line*(1.9+2.2*gl);
// Words in metal never go dark: the light only makes them a little brighter.
float shine=foil(s*.9+hash(floor(p.yy*900.))*.05);c=mix(c,f.rgb,f.a);vec3 metal=mix(mix(vec3(.80,.83,.90),rank,tier<.5?.2:.84)*shine*(1.30+.12*tier),mix(vec3(.97,.97,.98),rank,tier<.5?.1:.30)*(1.02+.22*shine),f.a)+hue*.30*gl*rich*keep;if(tier>2.5)metal+=mix(rank,vec3(1),.5)*exp(-pow(fract(an/6.2831853+time*.07)-.5,2.)*900.)*(tier-1.6);c=mix(c,metal,m.r);}
else{vec4 m=texture(rear,p);vec2 d=(p-.5)*vec2(${CW},${CH});float r=length(d);vec3 hue=rainbow(r*.5-dot(t,vec2(1.2,.9))+time*.02);c=vec3(.0085,.0095,.012)+tone*.05*exp(-r*r*.9)+deep(p-t*.12,20.,3.)*.55;c+=hue*m.g*(.10+1.5*gl);c=mix(c,(mix(vec3(.85,.88,.95),rank,tier<.5?.1:.6)*foil(s)+hue*.35*gl)*1.25,m.r);}
// Clear lacquer over all of it.
c+=vec3(1.,.985,.96)*(gl*.050+thin*.10)*(up>0.?1.-.75*texture(mask,p).b:1.);c=c*wake+flash*mix(vec3(1),tone,.25);o=vec4(c,1);}`}));flip.add(card);
// ── light: out of the open pack, behind the card, sparks and the burst ──
const beam=sheetOf(7,4.6,`uniform float lit,time;uniform vec3 tone,bend;void main(){vec2 q=vec2((p.x-.5)*7.,p.y*4.6);if(q.y<=0.)discard;float a=(q.x)/(q.y*.55+${W}*.92),k=noise(vec2(a*5.+3.,time*.35))*.6+noise(vec2(a*13.-time*.2,7.))*.5;float w=1.-smoothstep(.55,1.05,abs(a));float x=q.x/(1.+q.y*.42),open_=bend.x<0.?smoothstep(-.1,.35,bend.y-x):smoothstep(-.1,.35,x-bend.y);
vec3 c=mix(vec3(1.,.95,.86),mix(tone,vec3(1),.08),smoothstep(0.,${tier?.9:2.6},q.y));o=vec4(c*w*k*k*exp(-q.y*1.05)*smoothstep(0.,.06,q.y)*open_*lit*${[1.2,1.4,1.6,2,2.6][tier].toFixed(1)},0.);}`,{lit:u.lit,time:u.time,tone:leak,bend:u.bend},.02);beam.position.y=CUT+2.24;if(paper)sheets.add(beam);
const halo=halo_(leak,u.time);scene.add(halo);
const NS=260,sp=new Float32Array(NS*3),sv=new Float32Array(NS*3),sl=new Float32Array(NS),sg=new S.BufferGeometry;sg.setAttribute('position',new S.BufferAttribute(sp,3));sg.setAttribute('life',new S.BufferAttribute(sl,1));let sn=0,busy=0;const dot=`out vec4 o;`;
const sparks=new S.Points(sg,ink({...GLOW,uniforms:{px:{value:1}},vertexShader:'in vec3 position;in float life;uniform float px;out float a;void main(){a=life;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1);gl_PointSize=life>0.?px*(1.2+3.2*life)/gl_Position.w*13.:0.;}',fragmentShader:'in float a;void main(){float r=length(gl_PointCoord-.5)*2.;o=vec4(mix(vec3(1.,.30,.06),vec3(1.,.88,.66),a)*smoothstep(1.,.0,r)*(1.+7.*a)*min(1.,a*5.),0.);}'}));sparks.frustumCulled=false;sparks.renderOrder=6;root.add(sparks);
const rnd=luck(5),spark=(x,y,z,vx,vy,vz)=>{const i=sn++%NS;sp.set([x,y,z],i*3);sv.set([vx,vy,vz],i*3);sl[i]=.55+.45*rnd();busy=1.4};
const burst=burst_(leak,halo.material.uniforms.age,[500,900,1300,1900,2800][tier]);scene.add(burst);
// ── moving ──
const N={x:0,y:0,z:-60,rx:.5,ry:-2.4,rz:.35,s:1,cz:0,cry:Math.PI,crx:0,crz:0,sx:0,sy:0,sz:0,srz:0,srx:0,by:0,bz:0,brx:0,power:0,wake:.55,flash:0,shake:0,tall:4.72,low:0,side:0},GLOWS=[.10,.13,.16,.20,.27][tier];let state='away',mx=0,my=0,tx=0,ty=0,vx=0,vy=0,hand=null,edge=0,goal=0,from=0,beat=0,D=0,dirx=0,vD=0,Dto=null,hot=0,age=-1,px=1,vw=1,vh=1,spinx=0,vsp=0,grab=null,asked=0,auto=null,held=null;
const say=s=>{state=s;tell(s)},line=(o,to,ms,ease='outExpo',delay=0)=>S.animate(o,{...to,duration:ms,ease,delay}),tick=h=>click(h);
const ray=new S.Raycaster,v2=new S.Vector2,inv=new S.Matrix4,v3=new S.Vector3,v4=new S.Vector3;
/// Where the hand is on the pack.
const at=(x,y,z=.17)=>{v2.set(x/vw*2-1,1-y/vh*2);ray.setFromCamera(v2,camera);inv.copy(root.matrixWorld).invert();v3.copy(ray.ray.origin).applyMatrix4(inv);v4.copy(ray.ray.direction).transformDirection(inv);const k=(z-v3.z)/v4.z;return[v3.x+v4.x*k,v3.y+v4.y*k]};
const begin=side=>{if(!from){from=side;u.bend.value.x=side;edge=goal=side*W;u.bend.value.y=edge}};
function cutDone(){if(state!=='cutting')return;hand=null;edge=goal=-from*(W+.1);say('cut');tick(1.5);send('feel');N.shake=1;line(u.bend.value,{z:1.1},520,'outQuad');const d=-from;line(N,{sx:d*2.1,srz:-d*2.4},1050,'outQuad');S.createTimeline().add(N,{sy:1.5,sz:1.6,srx:1.2,duration:330,ease:'outQuad'}).add(N,{sy:-9,duration:820,ease:'inQuad'}).then?.(()=>{strips.visible=false});line(u.gape,{value:1},900,'outElastic(1,.6)');line(u.lit,{value:1.15},700);line(N,{wake:.8},800)}
function peelDone(){if(state!=='peeling')return;hand=null;Dto=null;say('peeled');tick(1.3);send('feel');const o={d:D};S.animate(o,{d:13,duration:620,ease:'inOutSine',onUpdate(){D=o.d;fold()}});line(N,{by:-8.5,bz:2.6,brx:-.7},980,'inQuad',170);line(u.lit,{value:0},700);setTimeout(()=>{front.visible=false;turn()},900)}
/// The back of the card, a moment of waiting, and then it turns over. The rarer it is the longer you wait, and the more light there is.
function turn(){const w=[0,0,240,850,1700][tier];if(w)for(let i=0,at=760,by=230;at<1120+w;i++){const h=Math.min(.75,.16+i*.05);setTimeout(()=>{tick(h);send('feel')},at);at+=by;by=Math.max(55,by*.88)}S.createTimeline({onComplete(){back.visible=false}}).add(N,{cz:1.1,crx:-.10,duration:900,ease:'outBack(1.4)'},0).add(back.position,{y:-9,z:-3,duration:950,ease:'inQuad'},120).add(back.rotation,{x:.9,duration:950,ease:'inQuad'},120).add(N,{power:[.8,.9,1,1.4,1.9][tier],duration:1000+w,ease:'inQuad'},350).add(N,{cry:Math.PI*1.13,crx:.12,duration:620+w,ease:'inOutSine'},520).add(N,{shake:.45+.14*tier,duration:500+w,ease:'inQuad'},640)
.add(N,{cry:-Math.PI*2*(tier>2?2:1),duration:tier>2?1700:1250,ease:'outExpo'},1180+w).add(N,{crx:0,duration:900,ease:'outBack(2)'},1180+w).add(N,{wake:1,tall:CARD.tall,low:CARD.low,cz:0,duration:1100,ease:'outExpo'},1220+w).add(N,{flash:2+.4*tier,duration:90,ease:'outQuad'},1200+w).add(N,{flash:0,duration:900,ease:'outExpo'},1290+w).add(N,{power:GLOWS,duration:1800,ease:'outQuad'},1300+w);
setTimeout(()=>{age=0;N.shake=1.2+.3*tier;tick(1.8);send('feel');say('turned')},1215+w);setTimeout(()=>tick(.7),1420+w);setTimeout(()=>tick(.45),1700+w)}
/// Folds the wrapper so that the edge you hold is where your hand is.
function fold(){const w=Math.hypot(dirx,1),nx=dirx/w,ny=-1/w,r=Math.min(.27,D/Math.PI*.82+.004),gx=-Math.sign(dirx||1)*W*Math.min(1,Math.abs(dirx)*2.2),s=(D+Math.PI*r)/2;u.roll.value=D>.01?r:0;u.fold.value.set(gx+nx*s,CUT+ny*s,nx,ny)}
const CARD={tall:5.7,low:0};
const P={scene,camera,tier,get state(){return state},get up(){return N.wake},card,
size(w,h,k){vw=w;vh=h;px=k*h/900;camera.aspect=w/h;sparks.material.uniforms.px.value=burst.material.uniforms.px.value=px},
/// How much of the height the pack takes, how much the card, and how far above the middle the card lies.
seat(packs,cards,up,high=0,side=0){N.side=side;P.packs=4.72/packs;CARD.tall=CH/cards;CARD.low=up;if(state==='turned'){N.tall=CARD.tall;N.low=up}else{N.tall=P.packs;N.low=high}},packs:6.6,
arrive(){if(state!=='away')return;say('coming');N.tall=P.packs;S.createTimeline().add(N,{z:0,duration:1900,ease:'outExpo'},0).add(N,{rx:0,rz:0,duration:2100,ease:'outExpo'},0).add(N,{ry:0,duration:2500,ease:'outExpo'},0);setTimeout(()=>{tick(1.2);N.shake=.7},620);setTimeout(()=>{if(state==='coming')say('sealed')},1500)},
/// Only the card, for the album: it comes from one side and goes to the other.
show(from=1){state='turned';sheets.visible=false;Object.assign(N,{x:from*4.5,z:-7,rx:0,rz:-from*.12,ry:from*1.9,cry:0,cz:0,crx:0,wake:.35,power:0,tall:CARD.tall,low:CARD.low});S.createTimeline().add(N,{x:0,z:0,rz:0,duration:1100,ease:'outExpo'},0).add(N,{ry:0,duration:1500,ease:'outExpo'},0).add(N,{wake:1,duration:500,ease:'outQuad'},0).add(N,{power:GLOWS,duration:900,ease:'outQuad'},250)},
/// The same, but somebody else moves it: `o` says where it is, and is read before every picture.
hold(o){state='turned';held=o;sheets.visible=false;Object.assign(N,{x:0,z:0,rx:0,ry:0,rz:0,cry:0,cz:0,crx:0,wake:1,power:0,tall:CARD.tall,low:CARD.low})},flash(v){N.flash=v;line(N,{flash:0},700)},
leave(to=1){state='gone';line(N,{x:-to*6,z:-6,ry:-to*1.6,wake:0,power:0},420,'inQuad')},
drop(){scene.traverse(o=>{o.geometry?.dispose();for(const m of[].concat(o.material||[]))m.dispose()});for(const k of['sky','face','mask','rear'])K[k].value.dispose()},
down(x,y){if(state==='turned'){grab={x,y,was:spinx};return true}const p=at(x,y);if(state==='sealed'||state==='cutting'){if(Math.abs(p[1]-CUT)>.75||Math.abs(p[0])>W+1.1)return false;begin(p[0]<0?-1:1);hand={x:p[0]};if(state==='sealed')say('cutting');P.move(x,y);return true}
if(state==='cut'||state==='peeling'){if(Math.abs(p[0])>W+.5||Math.abs(p[1])>H+.4)return false;hand={x:p[0],y:p[1],d:D};if(state==='cut')say('peeling');Dto=null;return true}return false},
move(x,y){mx=x/vw*2-1;my=1-y/vh*2;if(grab){vsp=(x-grab.x)*.0085-spinx+grab.was;spinx=grab.was+(x-grab.x)*.0085;return}if(!hand)return;const p=at(x,y);if(state==='cutting'){const g=Math.max(-W-.1,Math.min(W+.1,p[0]));goal=from<0?Math.max(goal,g):Math.min(goal,g)}
else if(state==='peeling'){const dx=p[0]-hand.x,dy=hand.y-p[1],d=Math.max(0,Math.hypot(dx,Math.max(0,dy))*(dy>0||Math.abs(dx)>.3?1:0));D=Math.min(9,hand.d+d*1.25);if(d>.05)dirx+=(Math.max(-1.1,Math.min(1.1,dx/Math.max(.35,dy)))-dirx)*.35;fold();if(D>4.9)peelDone()}},
up(){if(grab){grab=null;return}if(!hand)return;hand=null;if(state==='peeling'){if(D>2.6)peelDone();else Dto=0}},
/// Without a hand: for the keyboard, and whoever would rather watch.
open(){if(auto)return;const go=()=>{if(state==='sealed'||state==='cutting'){begin(from||-1);if(state==='sealed')say('cutting');auto={v:goal};S.animate(auto,{v:-from*(W+.1),duration:950,ease:'inOutSine',onUpdate(){goal=auto.v}});setTimeout(()=>{auto=null;setTimeout(P.open,700)},1200)}
else if(state==='cut'){say('peeling');dirx=.25;auto={d:D};S.animate(auto,{d:5,duration:900,ease:'inSine',onUpdate(){D=auto.d;fold()},onComplete(){auto=null;peelDone()}})}};go()},
get cut(){return from?Math.min(1,Math.max(0,(from<0?edge+W:W-edge)/(2*W))):0},get peel(){return Math.min(1,D/5)},
frame(dt,t){u.time.value=t;const calm=hand||auto?.25:1,rest=state==='turned'||state==='gone';
// The cut follows the hand, a little behind it, and every bit of it can be heard.
if(state==='cutting'){const was=edge;edge+=(goal-edge)*(1-Math.exp(-dt*22));const v=Math.abs(edge-was);u.bend.value.y=edge;u.bend.value.z=Math.min(.62,P.cut*.72);u.lit.value+=(P.cut*.7-u.lit.value)*Math.min(1,dt*8);if(v>.0008){hot+=(1-hot)*Math.min(1,dt*20);for(let i=0;i<Math.min(9,1+v*70);i++)spark(edge,CUT,.12+rnd()*.05,from*(1.4+3.6*rnd())+(rnd()-.5)*1.4,(rnd()-.25)*2.8,.6+2.6*rnd());beat+=v;if(beat>.105){beat=0;tick(.22+.16*rnd());if(rnd()<.6)send('feel')}}if(P.cut>.985)cutDone()}hot*=Math.exp(-dt*(state==='cutting'?1.1:2.6));u.hot.value=hot;
if(Dto!==null&&!hand){vD+=(-150*(D-Dto)-17*vD)*dt;D=Math.max(0,D+vD*dt);fold();if(D<.004&&Math.abs(vD)<.05){D=0;vD=0;Dto=null;fold();if(state==='peeling')say('cut')}}
if(state==='peeling'&&hand){beat+=Math.abs(D-asked);if(beat>.34){beat=0;tick(.14);}asked=D}
if(busy>0){busy-=dt;for(let i=0;i<NS;i++)if(sl[i]>0){sl[i]-=dt*1.35;sv[i*3+1]-=5.4*dt;const q=Math.exp(-dt*1.5);for(let j=0;j<3;j++){sv[i*3+j]*=q;sp[i*3+j]+=sv[i*3+j]*dt}}sg.attributes.position.needsUpdate=sg.attributes.life.needsUpdate=true}
if(age>=0){age+=dt;if(age>6)age=-1}halo.material.uniforms.age.value=Math.max(0,age);burst.visible=age>=0;halo.material.uniforms.power.value=N.power;
// It leans towards the mouse, and never lies quite still.
const reach=rest?1:.62*calm,ax=-my*.30*reach+Math.sin(t*.83)*.045*calm,ay=mx*.42*reach+Math.sin(t*.61+1)*.085*calm,f=(x,v,to,k,z)=>{v+=(-k*k*(x-to)-2*z*k*v)*dt;return[x+v*dt,v]};[tx,vx]=f(tx,vx,ax,rest?11:8,.62);[ty,vy]=f(ty,vy,ay,rest?11:8,.62);
if(rest&&!grab){const to=Math.round((spinx+vsp*7)/Math.PI/2)*Math.PI*2;if(Math.abs(vsp)>.0005||Math.abs(spinx-to)>.0005){vsp+=(-60*(spinx-to)*dt-9.5*vsp)*dt;spinx+=vsp*(dt*60)}}
N.shake*=Math.exp(-dt*5.5);const j=N.shake*.05;if(held){root.position.set(held.x,held.y,held.z);root.rotation.set(held.rx,held.ry,held.rz);flip.position.z=0;flip.rotation.set(0,held.spin,0);}else root.position.set(N.x+Math.sin(t*71)*j,N.y+Math.sin(t*.9)*.045+Math.cos(t*83)*j,N.z);if(!held)root.rotation.set(N.rx+tx*(rest?.55:1),N.ry+ty*(rest?.55:1),N.rz+Math.sin(t*.47)*.012);
strips.position.set(N.sx,N.sy,N.sz);strips.rotation.set(N.srx,0,N.srz);front.position.set(0,N.by,N.bz);front.rotation.x=N.brx;if(!held)flip.position.z=N.cz,flip.rotation.set(N.crx+(rest?tx*.45:0),N.cry+(rest?ty*.45+spinx:0),N.crz);K.flash.value=N.flash;K.wake.value=N.wake;scene.environmentRotation.set(ty*.5,t*.05+tx*.4+ty*.9,0);
const d=N.tall/2/Math.tan(camera.fov*Math.PI/360),wide=Math.max(1,3.4/(N.tall*camera.aspect));camera.position.set(0,0,d*wide);camera.setViewOffset(vw,vh,N.side*vw,N.low*vh,vw,vh);camera.updateMatrixWorld();root.updateMatrixWorld()},
look(o={}){return{glow:.7,split:.004+N.shake*.030,...o}},list(){return[[scene,camera]]},
again(){const p=print();K.face.value.image=p.ink;K.mask.value.image=p.mask;K.face.value.needsUpdate=K.mask.value.needsUpdate=true},
/// Tilted a little, so that the foil shines. `lean`: how much of that.
picture(w,h,high,lean=1){const hidden=[sheets,halo,burst,sparks].map(o=>[o,o.visible]);for(const[o]of hidden)o.visible=false;const keep=[root.position.clone(),root.rotation.clone(),flip.position.clone(),flip.rotation.clone(),K.wake.value,K.flash.value];root.position.set(0,0,0);root.rotation.set(0,0,0);flip.position.set(0,0,0);flip.rotation.set(.10*lean,-.20*lean,.035*lean);K.wake.value=1;K.flash.value=0;const cam=new S.PerspectiveCamera(22,w/h,.5,80);cam.position.z=CH/high/2/Math.tan(11*Math.PI/180);cam.updateMatrixWorld();cam.updateProjectionMatrix();scene.updateMatrixWorld(true);const c=C.photo(w,h,[[scene,cam]],{glow:.8});
root.position.copy(keep[0]);root.rotation.copy(keep[1]);flip.position.copy(keep[2]);flip.rotation.copy(keep[3]);K.wake.value=keep[4];K.flash.value=keep[5];for(const[o,v]of hidden)o.visible=v;return c}};
scene.traverse(o=>{if(o.isMesh||o.isPoints)o.frustumCulled=false});burst.visible=false;return P}
return{pack,ready,halo:halo_,burst:burst_,board,HOLO,W,H,CUT,SEAL,CW,CH}})();
