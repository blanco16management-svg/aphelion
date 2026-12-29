// Makes everything the Store shows. Needs a browser from the Chromium family: set CHROMIUM to its program, or have Brave, Chrome or Edge.
//   node make.mjs page          page.html again, after a change in texts.md
//   node make.mjs github FOLDER the pictures on GitHub, from the photographs of the Mac app in FOLDER (home.png and so on, same size)
//   node make.mjs still         the two still pictures inside the app and the one of the Mac widgets, after a change in galaxy.js
//   node make.mjs art FOLDER    the pictures, from the photographs in FOLDER (1-home.png and so on, 2880 x 1620)
// The photographs come from a test build that runs the files in scenes/: ./build.sh test, then for each of them
//   APHELION_FRAME=windows APHELION_DATA=$(mktemp -d) APHELION_DRIVE=.../scenes/1-home.txt build/AphelionTest.app/Contents/MacOS/aphelion
import {spawn} from 'node:child_process';import {existsSync,mkdtempSync,readFileSync,rmSync,writeFileSync} from 'node:fs';
import {tmpdir} from 'node:os';import {dirname,join,resolve} from 'node:path';import {fileURLToPath,pathToFileURL} from 'node:url';
const here=dirname(fileURLToPath(import.meta.url)),SHOTS=['1-home','2-page','3-report','4-profiles','5-private','6-favorites'],[,,what,folder]=process.argv;

function page(){
const t={},esc=s=>s.replace(/&/g,'&amp;').replace(/</g,'&lt;').replace(/"/g,'&quot;');
for(const p of readFileSync(join(here,'../texts.md'),'utf8').split(/^## /m).slice(1)){const [head,...rest]=p.split('\n'),m=head.match(/^(.*?)(?: \((\d+)( each)?\))?$/);t[m[1]]={text:rest.join('\n').trim(),max:+m[2]||0,each:!!m[3]}}
for(const [k,v] of Object.entries(t)){const lines=v.each?v.text.split('\n'):k==='Search terms'?[]:[v.text];for(const l of lines)if(v.max&&l.length>v.max)throw Error(`${k} is too long: ${l.length} of ${v.max}`)}
if(t['Search terms'].text.split('\n').length>7||t['Product features'].text.split('\n').length>20)throw Error('too many lines');
const lines=k=>t[k].text.split('\n'),caps=lines('Captions');
const about=t.Description.text.split('\n\n').map(p=>{const [a,...b]=p.split('\n');return b.length?`<h3>${esc(a[0]+a.slice(1).toLowerCase()).replace(/\btor\b/g,'Tor')}</h3><p>${esc(b.join(' '))}</p>`:`<p class=lead>${esc(a)}</p>`}).join('');
const one=(k,name=k,text=t[k].text,note='')=>`<div class=row><div><b>${esc(name)}</b>${note?`<small>${note}</small>`:''}<pre>${esc(text)}</pre></div><button data-t="${esc(text)}">Copy</button></div>`;
const many=(k,note)=>`<div class=row><div><b>${k}</b><small>${note}</small></div></div>${lines(k).map(l=>`<div class="row line"><div>${esc(l)}</div><button data-t="${esc(l)}">Copy</button></div>`).join('')}`;
const file=(f,where)=>`<div class="row line"><a href="pictures/${f}">${f}</a><span>${where}</span></div>`;
const html=readFileSync(join(here,'page.template.html'),'utf8').replace(/\{\{(\w+)\}\}/g,(_,k)=>({
short:esc(t['Short description'].text),about,features:lines('Product features').map(f=>`<li>${esc(f)}`).join(''),
shots:SHOTS.map((s,i)=>`<figure><img src="pictures/${s}.png" alt="${esc(caps[i])}" loading=lazy></figure>`).join(''),captions:JSON.stringify(caps),
properties:one('Privacy policy')+one('Website')+one('Support contact info'),
listing:one('Product name')+one('Description')+many('Product features','One line in each field. "Add more" gives you the next one.')+one('Short description')+many('Search terms','One in each field.')+one('Copyright and trademark info'),
files:SHOTS.map((s,i)=>`<div class="row line"><div><a href="pictures/${s}.png">${s}.png</a><small>${esc(caps[i])}</small></div><button data-t="${esc(caps[i])}">Copy caption</button></div>`).join(''),
logos:file('poster.png','2:3 poster art')+file('box.png','1:1 box art')+file('icon.png','1:1 app tile icon, 300 x 300')+file('hero.png','16:9 super hero art'),
last:one('Why it needs runFullTrust')+one('Notes for certification')})[k]);
writeFileSync(join(here,'../page.html'),html);console.log('page.html')}

async function art(git,app_){
const from=resolve(folder||'.'),app=[process.env.CHROMIUM,'/Applications/Brave Browser.app/Contents/MacOS/Brave Browser','/Applications/Google Chrome.app/Contents/MacOS/Google Chrome','C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe'].find(p=>p&&existsSync(p));
if(!app)throw Error('no browser found: set CHROMIUM');
const mine=mkdtempSync(join(tmpdir(),'aphelion-art-')),b=spawn(app,['--headless=new','--remote-debugging-port=0','--user-data-dir='+mine,'--no-first-run','--enable-gpu','--hide-scrollbars','--allow-file-access-from-files','--force-color-profile=srgb','--disable-background-networking','about:blank'],{stdio:['ignore','ignore','pipe']});
const at=await new Promise(r=>{let s='';b.stderr.on('data',d=>{s+=d;const m=s.match(/ws:\/\/\S+/);if(m)r(m[0])})}),ws=new WebSocket(at);await new Promise(r=>ws.onopen=r);
let id=0;const wait={};ws.onmessage=e=>{const m=JSON.parse(e.data);wait[m.id]?.(m.result)};const send=(method,params={},sessionId)=>new Promise(r=>{wait[++id]=r;ws.send(JSON.stringify({id,method,params,sessionId}))});
const base=pathToFileURL(join(here,'art.html')).href,jobs=[...SHOTS.map((s,i)=>[s,1920,1080,2,`kind=shot&i=${i}&n=${SHOTS.length}&src=${encodeURIComponent(pathToFileURL(join(from,s+'.png')).href)}`]),['hero',1920,1080,2,'kind=hero'],['poster',720,1080,2,'kind=poster'],['box',1080,1080,2,'kind=box'],['icon',300,300,1,'kind=icon']];
const PAGE=['shield','home','profiles','private','reader','music','developer'],web=[['banner',1640,720,1.25,'kind=banner'],...PAGE.map((s,i)=>[s,1600,930,1.25,`kind=page&i=${i}&n=${PAGE.length}&src=${encodeURIComponent(pathToFileURL(join(from,s+'.png')).href)}`]),...['Mac','Windows'].flatMap(s=>['','light'].map(l=>[`get-${s.toLowerCase()}${l?'-light':''}`,s==='Mac'?216:252,54,3,`kind=button&light=${l}&text=${encodeURIComponent('Download for '+s)}`]))];
for(const [name,width,height,deviceScaleFactor,q] of app_?[['galaxy',1200,720,1,'kind=still'],['quiet',1200,300,1,'kind=quiet'],['widget',1200,720,1,'kind=still&page=1']]:git?web:jobs){const {targetId}=await send('Target.createTarget',{url:'about:blank'}),{sessionId:s}=await send('Target.attachToTarget',{targetId,flatten:true});
await send('Emulation.setDeviceMetricsOverride',{width,height,deviceScaleFactor,mobile:false},s);await send('Page.navigate',{url:base+'?'+q},s);await new Promise(r=>setTimeout(r,/icon|get-/.test(name)?500:3500));
if(git&&!app_)await send('Emulation.setDefaultBackgroundColorOverride',{color:{r:0,g:0,b:0,a:0}},s);
writeFileSync(git?join(here,!app_?'../../.github/media':name==='widget'?'../../app/widgets':'../../src/pages',(name==='widget'?'galaxy':name)+'.webp'):join(here,name+'.png'),Buffer.from((await send('Page.captureScreenshot',git?{format:'webp',quality:app_?70:92}:{format:'png'},s)).data,'base64'));console.log(name);await send('Target.closeTarget',{targetId})}
b.kill();await new Promise(r=>b.on('exit',r));rmSync(mine,{recursive:true,force:true})}

if(what==='page')page();else if((what==='art'||what==='github')&&folder){await art(what==='github');process.exit(0)}else if(what==='still'){await art(true,true);process.exit(0)}else console.log('node make.mjs page | still | art FOLDER | github FOLDER');
