// Your picture: showing it, and choosing one. The profile has it, and so have the setup and the page after a big update.
//   chooser(m,{changed,done,label})   the pictures. m.face is the one you have   worn(box,m,fresh)   puts it into its round place
//   dressing(box,{G,wear,over})   the whole screen for it
const cut_=h=>{const t=document.createElement('template');t.innerHTML=h;return t.content.firstChild},bit=(t,c,x)=>{const e=document.createElement(t);if(c)e.className=c;if(x!=null)e.textContent=x;return e};
function worn(pic,m,fresh){const was=pic.querySelector('.face:not(.old)'),h=pictureOf(m);for(const x of pic.querySelectorAll('.old,.add'))x.remove();if(was){was.classList.add('old');was.onanimationend=()=>was.remove();if(!fresh||SERENE)was.remove()}
if(h){const s=cut_(h);if(fresh){s.classList.add('new');pic.classList.remove('hey');void pic.offsetWidth;pic.classList.add('hey')}pic.append(s)}else pic.append(bit('span','add','Choose a picture'))}
function chooser(m,{changed,done,label='Done'}){const box=bit('div'),orbit=bit('div','grid pics'),legends=bit('div','grid pics'),personal=bit('div','personal pics'),won=bit('div','won pics'),named=bit('p'),all=[];box.id='pick';named.id='named';named.setAttribute('aria-live','polite');
const tell=(k,no)=>{const t=k===''?['No picture','']:k==='stars'?['Made from your name','']:[FACES[k]?.[0]||'Choose a picture',FACES[k]?.[4]||''];named.replaceChildren(bit('b','',t[0]));if(no)named.append('. '+t[1]+' to get it.')};
const make=(k,into)=>{const b=bit('button',k===''?'none':''),may=mayWear(m,k);b.type='button';b.setAttribute('aria-label',k===''?'No picture':k==='stars'?'Made from your name':FACES[k][0]);b.disabled=!may;if(k==='')b.textContent='None';else b.append(cut_(k==='stars'?starsOf(m.name):face(k)));b.setAttribute('aria-pressed',(m.face||'')===k);b.onpointerenter=()=>tell(k);b.onfocus=()=>tell(k);b.onclick=()=>{if((m.face||'')===k)return;m.face=k;for(const o of all)o.setAttribute('aria-pressed',o===b);tell(k);changed();if(typeof chose==='function')chose(b)};all.push(b);
if(into===won){const c=bit('div');c.append(b,bit('b','',FACES[k][0]),bit('span','',may?'Yours':FACES[k][4]));won.append(c)}else into.append(b)};
Object.keys(ART).forEach((k,i)=>make(k,i<15?orbit:legends));
make('stars',personal);
if(Object.hasOwn(FIRST,m.face))make(m.face,personal);
make('',personal);
for(const k in EARNED)make(k,won);
const books=bit('div','albums'),pages=[orbit,legends,won],shelf=bit('div','shelf');
books.setAttribute('role','group');books.setAttribute('aria-label','Picture collections');
function openBook(page){
  pages.forEach((g,i)=>{g.hidden=g!==page;books.children[i].setAttribute('aria-pressed',g===page)});
  tell(m.face||'');
}
for(const [i,title] of ['Orbit','Legends','Earned'].entries()){
  const b=bit('button','',title);
  b.type='button';b.onclick=()=>{if(!pages[i].hidden)return;openBook(pages[i]);if(typeof chose==='function')chose(b)};
  books.append(b);
}
openBook(pages.find(g=>g.querySelector('[aria-pressed=true]'))||orbit);
const end=bit('div','end'),ok=bit('button','primary lg',label);
ok.type='button';ok.onclick=done;end.append(ok);
for(const g of [...pages,personal])g.onpointerleave=()=>tell(m.face||'');
shelf.append(...pages);box.append(books,shelf,personal,named,end);return box}
/// Over the whole screen, the first time. `send`s nothing itself: wear() does, after every choice.
function dressing(box,{G,wear,over}){const m=D.you.me,pic=bit('div','pic'),name=bit('p','as'+(m.rare?' rare':''),'@'+m.name);let gone=false;pic.id='pic';
const end=()=>{if(gone)return;gone=true;removeEventListener('keydown',key,true);removeEventListener('resize',seat);box.classList.remove('on');over()},key=e=>{if(e.key==='Escape'){e.preventDefault();e.stopPropagation();end()}},seat=()=>{if(!G)return;const s=seats(innerWidth,innerHeight).hello,to={...s,sy:innerHeight*.24,wy:innerHeight*.6,wh:innerHeight,ww:innerWidth*.8,calm:.9};G.go(to,1.6)};
box.replaceChildren(bit('h2','','Choose your picture'),bit('p','why','It is on your page, next to your @handle. You can change it whenever you like.'),pic,name,chooser(m,{changed(){worn(pic,m,true);wear(m)},done:end,label:'Done'}));pic.append(bit('span','add','Choose one'));if(m.face)worn(pic,m);seat();addEventListener('resize',seat);addEventListener('keydown',key,true);box.classList.add('on');box.scrollTop=0}
