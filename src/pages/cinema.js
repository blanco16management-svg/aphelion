// What Aphelion Wrapped is filmed with: a camera with real light in it, on top of three.js (libs/show.js). Everything is first drawn with far more
// light than a screen can show, then what is too bright bleeds into its surroundings, and only then it becomes a picture, like on film.
//   const C=CINEMA.stage(canvas)   gives nothing back when it can't be drawn
//   C.size(w,h,scale)   C.shoot([[scene,camera],…],{light,glow,split,edge})   split: how far the colors come apart at the edge. edge: how dark it gets there
//   C.photo(w,h,list,look)   the same, but as a canvas of its own   C.warm(scene,camera)   makes its programs before they are needed
//   CINEMA.LIGHT   the lamps around everything that shines, as a function for shaders: studio(direction)
const CINEMA=(()=>{const S=SHOW;
const NOISE=`
float hash(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
vec2 hash2(vec2 p){vec3 q=fract(vec3(p.xyx)*vec3(.1031,.1030,.0973));q+=dot(q,q.yzx+33.33);return fract((q.xx+q.yz)*q.zy);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*f*(f*(f*6.-15.)+10.);return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);}
float fbm(vec2 p){float s=0.,w=.5;for(int i=0;i<4;i++){s+=w*noise(p);p=mat2(1.6,1.2,-1.2,1.6)*p+3.7;w*=.5;}return s;}
vec3 rainbow(float x){return .5+.5*cos(6.2831853*(x+vec3(0.,.33,.67)));}
`;
// A dark room with long lamps. tone is the color of your type, so everything that shines has a little of it.
const LIGHT=`
uniform vec3 tone;
float lamp(vec3 d,vec3 c,vec3 u,vec2 s,float soft){c=normalize(c);float k=dot(d,c);if(k<=.02)return 0.;vec3 v=normalize(cross(c,u));u=cross(v,c);vec3 p=d/k-c;vec2 q=abs(vec2(dot(p,u),dot(p,v)))-s;return 1.-smoothstep(-soft,soft,max(q.x,q.y));}
vec3 studio(vec3 d){vec3 c=vec3(.022,.024,.030)+vec3(.05,.055,.07)*max(0.,d.y)+tone*.035*max(0.,-d.y);
c+=vec3(1.,.97,.93)*7.5*lamp(d,vec3(-.62,.30,.72),vec3(0,1,0),vec2(1.25,.085),.05);
c+=mix(vec3(1),tone,.75)*6.5*lamp(d,vec3(.78,.05,.60),vec3(0,1,0),vec2(1.3,.06),.045);
c+=vec3(.86,.93,1.)*4.5*lamp(d,vec3(.05,.96,.28),vec3(1,0,0),vec2(1.5,.20),.10);
c+=mix(vec3(1),tone,.4)*1.5*lamp(d,vec3(.18,-.62,.76),vec3(1,0,0),vec2(.9,.05),.05);
c+=vec3(1.,.96,.9)*9.*lamp(d,vec3(-.95,.12,-.42),vec3(0,1,0),vec2(1.2,.16),.08);
c+=mix(vec3(1),tone,.6)*9.*lamp(d,vec3(.95,.2,-.45),vec3(0,1,0),vec2(1.2,.16),.08);return c;}
`;
const FLAT=`out vec2 uv;void main(){vec2 k=vec2((gl_VertexID<<1)&2,gl_VertexID&2);uv=k;gl_Position=vec4(k*2.-1.,0,1);}`,TOP=`precision highp float;precision highp int;precision highp sampler2D;in vec2 uv;out vec4 o;`;
/// Something that covers the whole picture.
const pass=(f,u)=>new S.RawShaderMaterial({glslVersion:S.GLSL3,vertexShader:'precision highp float;precision highp int;'+FLAT,fragmentShader:TOP+f,uniforms:u,depthTest:false,depthWrite:false,blending:S.NoBlending});
/// Light on top of light: what lies behind still shows through.
const GLOW={transparent:true,depthWrite:false,blending:S.CustomBlending,blendEquation:S.AddEquation,blendSrc:S.OneFactor,blendDst:S.OneFactor,blendSrcAlpha:S.ZeroFactor,blendDstAlpha:S.OneFactor};
const ink=(o)=>new S.RawShaderMaterial({glslVersion:S.GLSL3,...o,vertexShader:'precision highp float;precision highp int;uniform mat4 modelMatrix,modelViewMatrix,projectionMatrix,viewMatrix;uniform vec3 cameraPosition;'+o.vertexShader,fragmentShader:'precision highp float;precision highp int;precision highp sampler2D;uniform mat4 viewMatrix;uniform vec3 cameraPosition;out vec4 o;'+o.fragmentShader});
/// Many of the same thing. `each`: its numbers, by name, as [how many per thing, function(i) that gives them].
const crowd=(shape,n,each)=>{const g=new S.InstancedBufferGeometry;g.index=shape.index;for(const k in shape.attributes)g.setAttribute(k,shape.attributes[k]);g.instanceCount=n;for(const k in each){const[w,f]=each[k],a=new Float32Array(n*w);for(let i=0;i<n;i++){const v=f(i);if(w===1)a[i]=v;else a.set(v,i*w)}g.setAttribute(k,new S.InstancedBufferAttribute(a,w))}return g};
/// The same chance every time, so nothing looks different when you scroll back.
const luck=s=>()=>{s=s+0x6D2B79F5|0;let t=Math.imul(s^s>>>15,1|s);t=t+Math.imul(t^t>>>7,61|t)^t;return((t^t>>>14)>>>0)/4294967296};
function stage(canvas,tone=[.45,.55,1]){if(!chip())return null;let R;try{R=new S.WebGLRenderer({canvas,alpha:true,antialias:false,depth:false,stencil:false,premultipliedAlpha:true,powerPreference:'low-power'})}catch{return null}
R.outputColorSpace=S.LinearSRGBColorSpace;R.toneMapping=S.NoToneMapping;R.setClearColor(0,0);R.autoClear=false;R.setPixelRatio(1);R.debug.checkShaderErrors=false;
const eye=new S.OrthographicCamera(-1,1,1,-1,0,1),flat=new S.Scene,none=new S.BufferGeometry;none.setDrawRange(0,3);none.setAttribute('position',new S.BufferAttribute(new Float32Array(9),3));const sheet=new S.Mesh(none);sheet.frustumCulled=false;flat.add(sheet);
const put=(m,to)=>{sheet.material=m;R.setRenderTarget(to);R.render(flat,eye)};
const v=()=>({value:null}),BRIGHT=pass(`uniform sampler2D a;void main(){vec2 d=1./vec2(textureSize(a,0));vec3 c=vec3(0);float w=0.;for(int y=-1;y<=1;y++)for(int x=-1;x<=1;x++){vec3 s=min(texture(a,uv+vec2(x,y)*d*1.5).rgb,vec3(30));float l=1./(1.+max(s.r,max(s.g,s.b)));c+=s*l;w+=l;}c/=w;float m=max(c.r,max(c.g,c.b));c*=smoothstep(.55,1.9,m);o=vec4(c,1);}`,{a:v()}),
DOWN=pass(`uniform sampler2D a;void main(){vec2 d=1./vec2(textureSize(a,0));vec3 c=texture(a,uv).rgb*4.;for(int i=0;i<4;i++)c+=texture(a,uv+(vec2(i&1,i>>1)*2.-1.)*d).rgb;o=vec4(c/8.,1);}`,{a:v()}),
UP=pass(`uniform sampler2D a,b;uniform float w;void main(){vec2 d=1./vec2(textureSize(a,0));vec3 c=vec3(0);for(int i=0;i<4;i++){vec2 k=vec2(i&1,i>>1)*2.-1.;c+=texture(a,uv+k*d*.5).rgb*2.;c+=texture(a,uv+(i<2?vec2(k.x,0):vec2(0,k.x))*d).rgb;}o=vec4(texture(b,uv).rgb+c/12.*w,1);}`,{a:v(),b:v(),w:{value:1}}),
// From light to picture. Where nothing was drawn it stays clear, so what is behind this canvas can be seen.
SHOW_=pass(`uniform sampler2D a,b;uniform float light,glow,split,edge,time;uniform vec4 veil;float hash(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
vec3 film(vec3 c){c=mat3(.59719,.07600,.02840,.35458,.90834,.13383,.04823,.01566,.83777)*c;c=(c*(c+.0245786)-.000090537)/(c*(.983729*c+.4329510)+.238081);return clamp(mat3(1.60475,-.10208,-.00327,-.53108,1.10813,-.07276,-.07367,-.00605,1.07602)*c,0.,1.);}
void main(){vec2 p=uv-.5;float r=dot(p,p);vec4 s=texture(a,uv);if(split>0.){vec2 k=p*r*split;s.r=texture(a,uv+k).r;s.b=texture(a,uv-k).b;}vec3 c=s.rgb+texture(b,uv).rgb*glow;c*=light*(1.-edge*smoothstep(.10,.62,r));c=mix(c,veil.rgb,veil.a);c=film(c*1.18);c=mix(c*12.92,1.055*pow(max(c,1e-5),vec3(1./2.4))-.055,step(.0031308,c));
float m=max(c.r,max(c.g,c.b));c+=(hash(gl_FragCoord.xy+fract(time)*91.)-.5)*(1.5+3.*smoothstep(.02,.3,m))/255.*step(.001,m);o=vec4(max(c,0.),clamp(max(s.a*min(1.,light),m),0.,1.));}`,{a:v(),b:v(),light:{value:1},glow:{value:1},split:{value:0},edge:{value:0},time:{value:0},veil:{value:new S.Vector4}});
/// All the pictures on the way to one, for this size.
const MSAA=Math.min(4,R.capabilities.maxSamples||0),reel_=(w,h,many)=>{const t=(w,h,o={})=>new S.WebGLRenderTarget(Math.max(1,Math.round(w)),Math.max(1,Math.round(h)),{type:S.HalfFloatType,format:S.RGBAFormat,minFilter:S.LinearFilter,magFilter:S.LinearFilter,depthBuffer:false,generateMipmaps:false,...o}),raw=t(w,h,{depthBuffer:true,samples:many}),down=[],up=[];for(let i=1;i<7&&h/2**i>5;i++){down.push(t(w/2**i,h/2**i));up.push(t(w/2**i,h/2**i))}return{w,h,raw,down,up,drop(){for(const x of[raw,...down,...up])x.dispose()}}};
const film=(F,list,o,to)=>{R.setRenderTarget(F.raw);R.clear();list.forEach(([s,c],i)=>{if(i)R.clearDepth();R.render(s,c)});
BRIGHT.uniforms.a.value=F.raw.texture;put(BRIGHT,F.down[0]);for(let i=1;i<F.down.length;i++){DOWN.uniforms.a.value=F.down[i-1].texture;put(DOWN,F.down[i])}let low=F.down.at(-1).texture;for(let i=F.down.length-2;i>=0;i--){UP.uniforms.a.value=low;UP.uniforms.b.value=F.down[i].texture;UP.uniforms.w.value=.92;put(UP,F.up[i]);low=F.up[i].texture}
const u=SHOW_.uniforms;u.a.value=F.raw.texture;u.b.value=low;u.light.value=o.light??1;u.glow.value=(o.glow??1)*.17;u.split.value=o.split||0;u.edge.value=o.edge||0;u.time.value=o.time||0;u.veil.value.set(...(o.veil||[0,0,0,0]));put(SHOW_,to)};
let F=null,W=1,H=1,many=MSAA;const tone_={value:new S.Vector3(...tone)};
// The room is looked at once, and then everything shiny knows what it reflects.
const room=new S.Scene,ball=new S.Mesh(new S.PlaneGeometry(2,2,1,1),null);let env=null;{const g=new S.BufferGeometry,p=[],idx=[],n=48,m=24;for(let y=0;y<=m;y++)for(let x=0;x<=n;x++){const a=x/n*Math.PI*2,b=y/m*Math.PI;p.push(Math.sin(b)*Math.cos(a)*5,Math.cos(b)*5,Math.sin(b)*Math.sin(a)*5);if(y<m&&x<n){const i=y*(n+1)+x;idx.push(i,i+1,i+n+1,i+1,i+n+2,i+n+1)}}g.setAttribute('position',new S.Float32BufferAttribute(p,3));g.setIndex(idx);ball.geometry=g;ball.frustumCulled=false;
ball.material=new S.ShaderMaterial({side:S.DoubleSide,depthWrite:false,uniforms:{tone:tone_},vertexShader:'varying vec3 d;void main(){d=position;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}',fragmentShader:'varying vec3 d;'+LIGHT+'void main(){gl_FragColor=vec4(studio(normalize(d)),1.);}'});room.add(ball);const P=new S.PMREMGenerator(R);env=P.fromScene(room,.008,.1,20).texture;P.dispose();g.dispose();ball.material.dispose()}
let raf=0;return{R,env,tone:tone_,get up(){return !R.getContext().isContextLost()},get w(){return W},get h(){return H},
size(w,h,k){W=w;H=h;const a=Math.max(1,Math.round(w*k)),b=Math.max(1,Math.round(h*k));if(F&&F.w===a&&F.h===b)return;R.setSize(a,b,false);F?.drop();F=reel_(a,b,many)},
/// A slower computer gets softer edges.
plain(){if(!many)return false;many=0;if(F){const{w,h}=F;F.drop();F=reel_(w,h,0)}return true},
shoot(list,o={}){if(F&&this.up)film(F,list,o,null)},
photo(w,h,list,o={}){const G=reel_(w,h,MSAA),to=new S.WebGLRenderTarget(w,h,{depthBuffer:false});film(G,list,o,to);const px=new Uint8Array(w*h*4);R.readRenderTargetPixels(to,0,0,w,h,px);G.drop();to.dispose();R.setRenderTarget(null);const c=document.createElement('canvas');c.width=w;c.height=h;const x=c.getContext('2d'),d=x.createImageData(w,h);
for(let y=0;y<h;y++)for(let i=0,a=(h-1-y)*w*4,b=y*w*4;i<w*4;i+=4){const k=px[a+i+3]/255||1;d.data[b+i]=px[a+i]/k;d.data[b+i+1]=px[a+i+1]/k;d.data[b+i+2]=px[a+i+2]/k;d.data[b+i+3]=px[a+i+3]}x.putImageData(d,0,0);return c},
warm(s,c){return R.compileAsync?R.compileAsync(s,c).catch(()=>{}):Promise.resolve()},
/// A picture painted by the graphics chip once, that others then look at.
paint(w,h,f,u={},o={}){const t=new S.WebGLRenderTarget(w,h,{depthBuffer:false,generateMipmaps:true,minFilter:S.LinearMipmapLinearFilter,magFilter:S.LinearFilter,wrapS:S.RepeatWrapping,wrapT:S.RepeatWrapping,anisotropy:4,...o}),m=pass(f,u);put(m,t);m.dispose();R.setRenderTarget(null);return t.texture}}}
/// A canvas as something the graphics chip can look at. Text on it stays sharp at an angle.
const cloth=(c,color=true)=>{const t=new S.CanvasTexture(c);t.colorSpace=color?S.SRGBColorSpace:S.NoColorSpace;t.anisotropy=8;t.generateMipmaps=true;t.minFilter=S.LinearMipmapLinearFilter;return t};
/// Dust in front of the camera. Slowly it is specks, and the faster you fall the longer it gets, until it is only lines of light.
function dust(tone,n=1100){const r=luck(11),q=new S.PlaneGeometry(1,1),g=crowd(q,n,{seed:[4,()=>[r(),r(),r(),r()]]}),u={travel:{value:0},fast:{value:0},light:{value:1},wide:{value:1.6},px:{value:new S.Vector2(1,1)},tone};
const m=new S.Mesh(g,ink({...GLOW,uniforms:u,vertexShader:`in vec3 position;in vec4 seed;uniform float travel,fast,wide;uniform vec2 px;out vec3 v;out float s;
void main(){float D=70.,a=seed.x*6.2831853,r=1.5+pow(seed.y,.55)*17.,z=-mod(seed.z*D-travel*(.7+.6*seed.w),D),len=.02+fast*(1.6+4.*seed.w);vec4 A=projectionMatrix*vec4(cos(a)*r,sin(a)*r,min(z,-.25),1),B=projectionMatrix*vec4(cos(a)*r,sin(a)*r,min(z-len,-.26),1);
vec2 p=A.xy/A.w*px,q=B.xy/B.w*px,d=p-q;float l=length(d);d=l>.001?d/l:vec2(1,0);float w=wide*(.6+1.1*seed.w)*(1.+3.5/(1.-z*.22));vec2 at=mix(q,p,position.y+.5)+d*(position.y)*w+vec2(-d.y,d.x)*position.x*w;gl_Position=vec4(at/px,0,1);
s=smoothstep(D,D*.55,-z)*smoothstep(.3,3.,-z)*(.25+.75*seed.w*seed.w)*(1./(1.+l*.012));v=vec3(position.xy*2.,seed.w);}`,
fragmentShader:`in vec3 v;in float s;uniform float light,fast;uniform vec3 tone;void main(){float a=1.-smoothstep(.0,1.,abs(v.x));float e=1.-smoothstep(.75,1.,abs(v.y));o=vec4(mix(vec3(.75,.85,1.),mix(tone,vec3(1),.25),step(.62,v.z))*a*e*s*light*(.8+3.4*fast),0.);}`}));m.frustumCulled=false;
const scene=new S.Scene;scene.add(m);const camera=new S.PerspectiveCamera(62,1,.1,100);return{scene,camera,u,size(w,h,k){camera.aspect=w/h;camera.updateProjectionMatrix();u.px.value.set(w*k/2,h*k/2);u.wide.value=1.5*k}}}
return{stage,dust,cloth,ink,pass,crowd,luck,GLOW,NOISE,LIGHT}})();
