// node test/dark.mjs   When "Dark on all sites" turns a page around, and when it leaves it alone. With the judge from src/pages/kit.js and a page that is only pretended.
import {readFileSync} from 'node:fs';import vm from 'node:vm';import assert from 'node:assert/strict';
const all=readFileSync(new URL('../src/pages/kit.js',import.meta.url),'utf8'),from=all.indexOf('const number=c=>'),to=all.indexOf('let owns,turned');assert(from>0&&to>from);
// `places`: what lies at the nine places, each a list from the top down. A color, or "picture".
const judge=({scheme='normal',meta,html='rgba(0, 0, 0, 0)',body='rgba(0, 0, 0, 0)',text='rgb(0, 0, 0)',places,bare=false})=>{const el=(tagName,backgroundColor,more={})=>({tagName,style:{backgroundColor,backgroundImage:'none',colorScheme:scheme,color:text,...more}}),
root=el('HTML',bare?'rgb(255, 255, 255)':html),b=el('BODY',body);let i=0;
const w={document:{documentElement:root,body:b,elementsFromPoint:()=>[...[places[i++%places.length]].flat().filter(Boolean).map(p=>p==='picture'?el('CANVAS','rgba(0, 0, 0, 0)'):el('DIV',p)),b,root],querySelector:()=>meta?{content:meta}:null},innerWidth:1000,innerHeight:800,getComputedStyle:e=>e.style,matchMedia:()=>({matches:true}),worn:n=>n==='bare'&&bare};
w.D=w.document;return vm.runInNewContext(all.slice(from,to)+';light()',w)};
let n=0;const t=(name,is,page)=>{assert.equal(judge(page),is,name);n++;console.log('ok',name)},P='picture',WHITE='rgb(255, 255, 255)',BLACK='rgb(8, 9, 10)',none=null;
t('a white page is turned',true,{body:WHITE,places:[none]});
t('a page without any color is white',true,{places:[none]});
t('a dark page stays',false,{body:BLACK,text:WHITE,places:[none]});
t('a dark page with white text boxes at some places stays',false,{body:BLACK,places:[WHITE,none,none]});
// aphelionbrowser.com on 31 December 2026: a galaxy everywhere, and one white button that scrolled through the middle.
t('pictures everywhere and one white button: still dark',false,{html:BLACK,text:WHITE,places:[P,P,P,P,WHITE,P,P,P,P]});
t('and with three',false,{html:BLACK,text:WHITE,places:[P,P,P,WHITE,WHITE,WHITE,P,P,P]});
t('pictures everywhere on a white page: still white',true,{body:WHITE,places:[P,P,P,P,BLACK,P,P,P,P]});
t('it says it is dark',false,{scheme:'dark',places:[WHITE]});
t('it says so at the top of the page',false,{meta:'dark',places:[WHITE]});
t('it says it can be both, and is white',true,{scheme:'light dark',places:[WHITE]});
t('white on a black ground, as many sites are built',true,{body:BLACK,places:[WHITE]});
t('turned, with Aphelion’s own white below it: it stays turned',true,{bare:true,places:[P,P,P,P,WHITE,P,P,P,P]});
console.log(n+' passed');
