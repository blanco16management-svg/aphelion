// The questions of the offline game, and what counts as an answer. No page and no pictures in here, so test/trivia.mjs can try all of it.
// How a question is written:   number kind|question|something true about it|people, or ~words that may be left out
//                              answers everybody gives / … / … / … / answers hardly anybody gives / * the one in a Voidillion      Name=Another way to say it      ~Name counts, but the game never shows it as one you could have said
//                              !Wrong=Also wrong|what is said about it      +Right|what is said about it instead of the true thing|and what happens
// What can happen: stamp WORDS, rain THING (one of RAIN), shake, flip, spin.
// The number is what Aphelion remembers, so that you never see a question twice. It is never changed and never used again. New ones go on from the highest.
/// From what everybody says to what nobody says: what it is called, how far you fall, and what there is to say about it.
const TIERS=[['Space Junk',10,'Everyone leaves one of these.'],['Satellite',20,'Useful, but there are a lot of them.'],['Moonwalker',40,'Not many get here.'],['Comet',60,'You don’t see one every year.'],['Alien',85,'Are you from around here?'],['1 in a Voidillion',100,'Nobody says this. You did.']],TOP=5;
const plain=s=>s.toLowerCase().replace(/ø/g,'o').replace(/ł/g,'l').replace(/đ|ð/g,'d').replace(/ı/g,'i').replace(/æ/g,'ae').replace(/œ/g,'oe').replace(/ß/g,'ss').replace(/þ/g,'th').normalize('NFD').replace(/[\u0300-\u036f]/g,'').replace(/&/g,' and ').replace(/\+/g,' plus ').replace(/#/g,' sharp ').replace(/['’ʻ.!?":()“”,;⌘]/g,'').replace(/[^\p{L}\p{N}]+/gu,' ').trim();
/// The same answer in another hand: no capitals, accents, spaces or "the".
const key=s=>{const p=plain(s);return(p.replace(/^(the|a|an) (?=.)/,'')||p).replace(/ /g,'')};
function ask(id,kind,q,fact,opts=''){const free=[...opts.matchAll(/~(\w+)/g)].map(m=>m[1]);return{id,kind,q,fact,people:/people/.test(opts),free,of:[],words:[],by:new Map,no:new Map,say:new Map,act:new Map}}
const RAIN=['duck','sock','toast','note','ufo','whale','car','teapot','junk','alien','comet','plant'];
const less=(a,s)=>key(plain(s).split(' ').filter(w=>!a.free.includes(w)).join(' '));
/// Every right answer to any question. Such a word is one of its own, and never a slip of the finger.
const KNOWN=new Set;
function put(a,names,tier){const quiet=names[0][0]==='~';if(quiet)names[0]=names[0].slice(1);const o={name:names[0],tier,quiet};a.of.push(o);for(const n of names){a.words.push([plain(n),o]);for(const k of[key(n),less(a,n),n.includes('&')?key(n.replace(/&/g,'')):''])if(k&&!a.by.has(k)){a.by.set(k,o);KNOWN.add(k)}}return o}
/// Someone's last name is enough. Where two share it, the one more people know has it.
function lastNames(a){if(a.people)for(const o of[...a.of].sort((x,y)=>x.tier-y.tier)){const w=plain(o.name).split(' ');if(w.length>1&&w.at(-1).length>2&&!a.by.has(w.at(-1)))a.by.set(w.at(-1),o)}}
function read(text){const all=[];let a=null;for(const l of text.split('\n')){if(!l)continue;
const h=/^(\d+) ([^|]+)\|([^|]+)\|([^|]+)(?:\|(.*))?$/.exec(l);if(h){a=ask(+h[1],h[2],h[3],h[4],h[5]);all.push(a);continue}
if(l[0]==='!'){const[w,s]=l.slice(1).split('|');for(const n of w.split('='))a.no.set(key(n),s);continue}
if(l[0]==='+'){const[w,s,act]=l.slice(1).split('|');a.say.set(key(w),s);if(act)a.act.set(key(w),act);continue}
const t=l.split(' / ');t.forEach((t,i)=>{const top=t.startsWith('* ');for(const n of(top?t.slice(2):t).split(', '))put(a,n.split('='),top?TOP:i)});if(t.length<6)level(a);lastNames(a)}return all}
// ── made from the tables ──
/// The one in a Voidillion of each of them.
const FAR={300:'São Tomé and Príncipe',301:'Timor-Leste',302:'San Marino',303:'Suriname',304:'Saint Kitts and Nevis',305:'Tuvalu',307:'Sri Jayawardenepura Kotte',308:'Vaduz',311:'Comoros',312:'Tuvalu',313:'San Marino',315:'Equatorial Guinea',318:'Antigua and Barbuda',319:'Brunei',320:'Comoros',322:'Ivory Coast',325:'Nauru',327:'Saint Vincent and the Grenadines',331:'Bandar Seri Begawan',337:'Palikir',339:'Sri Jayawardenepura Kotte',342:'Turkmenistan',343:'Lesotho',345:'São Tomé and Príncipe',346:'Nauru',350:'Delaware',360:'Praseodymium,Oganesson',364:'Radon'};
function tables(text){const parts=text.split(/^#.*\n/m).slice(1).map(p=>p.trim().split('\n').map(l=>l.split(';')));
return{lands:parts[0].map(([n,c,t,u,f])=>({n:n.split('='),c:c.split('='),t:t-1,u:u-1,f,at:[...f.matchAll(/[A-Z]{2}/g)].map(m=>m[0]),is:f.split('.')[0]})),states:parts[1].map(([n,c,t,u])=>({n:[n],c:c.split('='),t:t-1,u:u-1})),elements:parts[2].map(([n,s,t],i)=>({n:n.split('='),s,t:t-1,no:i+1}))}}
/// In a short list the best known one is worth the least and the least known one the most, however well known they are in the whole world.
function level(a){const l=a.of.filter(o=>o.tier<TOP).map(o=>o.tier),lo=Math.min(...l),hi=Math.max(...l);if(a.of.length>5&&hi>lo)for(const o of a.of)if(o.tier<TOP)o.tier=Math.round((o.tier-lo)*Math.min(2,4/(hi-lo)));return a}
function made(text){const{lands,states,elements}=tables(text),all=[],add=(id,kind,q,fact,rows,names='n',tier='t')=>{const a=ask(id,kind,q,fact);for(const r of rows){const n=typeof names==='function'?names(r):r[names];if(n.length)put(a,n,r[tier])}for(const n of FAR[id].split(','))a.by.get(key(n)).tier=TOP;all.push(level(a));return a};
const at=(...c)=>lands.filter(l=>l.at.some(x=>c.includes(x))),is=f=>lands.filter(l=>l.is.includes(f)),from=(c,w)=>r=>r[w].filter(n=>plain(n).replace(/^the /,'')[0]===c),of=(...s)=>elements.filter(e=>s.includes(e.s));
add(300,'Countries','Name a country in Africa','Africa has 54 countries, more than any other continent.',at('AF')).no.set('africa','That is all of it. One country, please.');
add(301,'Countries','Name a country in Asia','More people live in Asia than everywhere else put together.',at('AS'));
add(302,'Countries','Name a country in Europe','The Vatican is so small that you could walk around it in an hour.',at('EU'));
add(303,'Countries','Name a country in South America','Suriname is the smallest one, and people there speak Dutch.',at('SA')).no.set('frenchguiana','It is a part of France, all the way over there.');
add(304,'Countries','Name a country in North or Central America or the Caribbean','Greenland is on the North American plate, but belongs to Denmark.',at('NA')).no.set('puertorico','It belongs to the United States.').set('greenland','It belongs to the Kingdom of Denmark.');
add(305,'Countries','Name a country in Oceania','Kiribati is in all four hemispheres at once.',at('OC')).no.set('hawaii','That is a state of the USA.');
add(307,'Capitals','Name a capital city in Asia','Bangkok’s full name has 168 letters.',at('AS'),'c','u').no.set('istanbul','Not since 1923. It is Ankara.').set('mumbai','The largest city. The capital is New Delhi.').set('shanghai','Bigger, but the capital is Beijing.').set('dubai','The capital is Abu Dhabi.').set('karachi','Not since 1959. It is Islamabad.').set('hochiminhcity','It is Hanoi.').set('telaviv','It is Jerusalem, says Israel. Most countries keep their embassy in Tel Aviv.');
add(308,'Capitals','Name a capital city in Europe','Vienna and Bratislava are only about 55 kilometres apart.',at('EU'),'c','u').no.set('barcelona','Do not say that in Madrid.').set('milan','It is Rome.').set('zurich','It is Bern. Switzerland calls it the federal city.').set('geneva','It is Bern. Switzerland calls it the federal city.').set('saintpetersburg','Until 1918. It is Moscow.').set('edinburgh','Of Scotland, true. Try the capital of a country in the UN.').set('cardiff','Of Wales, true. Try the capital of a country in the UN.').set('munich','They think so there. It is Berlin.');
add(311,'Countries','Name a country that lies on islands','Indonesia has more than 17,000 of them.',is('I'));
add(312,'Countries','Name a country with a king, queen, emperor or other monarch','Japan has the only emperor left.',is('K'));
add(313,'Countries','Name a country where you pay with euros','On the euro notes there are bridges that did not exist. A Dutch town then built all seven.',is('E')).no.set('sweden','Voted no in 2003.').set('denmark','Voted no in 2000.');
add(315,'Countries','Name a country where Spanish is an official language','One of them is in Africa.',is('s')).no.set('brazil','Portuguese.').set('portugal','Portuguese. The clue is in the name.');
[[318,'a','Andorra has two heads of state: a bishop in Spain and the president of France.'],[319,'b','There are no traffic lights in the capital of Bhutan.'],[320,'c','Canada has the longest coast in the world.'],[322,'i','Iceland has a phone book that is sorted by first name.'],[325,'n','Nepal has the only national flag that doesn’t have four sides.'],[327,'s','San Marino gets two new heads of state every six months.']].forEach(([id,c,f])=>add(id,'Countries',`Name a country that starts with ${c.toUpperCase()}`,f,lands,from(c,'n')));
[[331,'b','Budapest was two cities, Buda and Pest, until 1873.'],[337,'p','South Africa could not agree on one capital, so Pretoria shares the job with two others.'],[339,'s','Stockholm lies on 14 islands.']].forEach(([id,c,f])=>add(id,'Capitals',`Name a capital city that starts with ${c.toUpperCase()}`,f,lands,from(c,'c'),'u'));
add(342,'Countries','Name a country that ends in “stan”','It is Persian for “place of”.',lands.filter(l=>/stan$/i.test(l.n[0])));
add(343,'Countries','Name a country without the letter A in its name','Your head has just gone through Canada, Japan and Spain.',lands,r=>r.n.filter(n=>!plain(n).includes('a')&&n.length>3));
add(345,'Countries','Name a country whose name is more than one word','The longest official name belongs to the United Kingdom of Great Britain and Northern Ireland.',lands,r=>/ /.test(r.n[0])?r.n:[]);
add(346,'Countries','Name a country with exactly five letters in English','Qatar has a Q without a U. So does Iraq, which is one letter short.',lands,r=>r.n.filter(n=>plain(n).length===5));
add(350,'USA','Name a state of the USA','Alaska is the most northern, the most western and, across the date line, the most eastern.',states).no.set('puertorico','A territory. Three million people without a vote for president.').set('washingtondc','A district. Its number plates complain about it.');
add(360,'Elements','Name a chemical element','The letter J is not in the periodic table.',elements);
add(364,'Elements','Name an element that is a gas at room temperature','Helium was found on the Sun before anyone found it on Earth.',of('H','He','N','O','F','Ne','Cl','Ar','Kr','Xe','Rn'));
return all}
/// Every question there is.
const bank=({asks,rows})=>[...read(asks),...made(rows)];
// ── the answer ──
/// How many slips of the finger lie between two words, up to `most`.
function slips(a,b,most){if(Math.abs(a.length-b.length)>most)return 99;let p=[],q=[...Array(b.length+1).keys()];for(let i=1;i<=a.length;i++){const r=[i];let low=i;for(let j=1;j<=b.length;j++){const c=a[i-1]===b[j-1]?0:1;r[j]=Math.min(q[j]+1,r[j-1]+1,q[j-1]+c);if(i>1&&j>1&&a[i-1]===b[j-2]&&a[i-2]===b[j-1])r[j]=Math.min(r[j],p[j-2]+1);low=Math.min(low,r[j])}if(low>most)return 99;p=q;q=r}return q[b.length]}
/// A word the way it sounds: "Filadelfia" and "Philadelphia" are the same.
const sound=k=>k.replace(/ph/g,'f').replace(/sch|tch|sh|ch|cz/g,'6').replace(/c(?=[eiy])/g,'s').replace(/ck|c|q/g,'k').replace(/x/g,'ks').replace(/z/g,'s').replace(/w/g,'v').replace(/(?<=[^aeiouy])h/g,'').replace(/ee|ea|ie|ei|y|j/g,'i').replace(/oo|ou/g,'u').replace(/(.)\1+/g,'$1').replace(/(?<=..)e$/,'');
/// {hit} it counts, `fixed` when it was put right first; {no} a wrong one with something to say about it; {maybe} did you mean this one; or nothing at all.
function judge(a,typed){const k=key(typed),f=less(a,typed),p=plain(typed);if(!k)return{};const hit=a.by.get(k)||(f&&a.by.get(f));if(hit)return{hit};const no=a.no.get(k);if(no)return{no};
const one=s=>s.replace(/s$/,'');if(k.length>2)for(const[n,o]of a.by)if(n.length>2&&one(n)===one(k))return{hit:o};
if(k.length<3||/^\d+$/.test(k))return{};
// A right answer to something else isn't a slip, so it only counts here when you say so.
const sure=o=>KNOWN.has(k)?{maybe:o}:{hit:o},best=l=>l.reduce((x,o)=>!x||o.tier<x.tier?o:x,null);
// A part of a name, when only one has it.
const part=k.length>3?[...new Set(a.words.filter(([w])=>` ${w} `.includes(` ${p} `)).map(w=>w[1]))]:[];if(part.length===1)return sure(part[0]);
// Some letters are wrong: the more there are, the more may be. In a short word, or with more than one slip, it has to begin the same.
const most=k.length<4?0:k.length<6?1:k.length<9?2:k.length<14?3:4,mine=sound(k);a.heard||=[...a.by].map(([n,o])=>[n,o,sound(n)]);let near=null,at=99;
if(most)for(const[n,o,h]of a.heard){if(n.length<4)continue;const d=Math.min(slips(k,n,most),h===mine&&h.length>2?.5:k.length>5?slips(mine,h,most-1)+.5:99);if(d<at||d===at&&near&&o.tier<near.o.tier){at=d;near={o,same:h[0]===mine[0]||n[0]===k[0]}}}
if(near&&at<=most&&(near.same||at<=1&&k.length>5))return{...sure(near.o),fixed:true};
// More words around it: "the bus was late".
if(!KNOWN.has(k)){const l=a.words.filter(([w])=>w.length>2&&!/^\d+$/.test(w)&&` ${p} `.includes(` ${w} `)),n=Math.max(...l.map(w=>w[0].length));if(l.length&&p.split(' ').length<9)return{hit:best(l.filter(w=>w[0].length===n).map(w=>w[1]))}}
return part.length?{maybe:best(part)}:near&&at<=most?{maybe:near.o,fixed:true}:{}}
const saying=(a,o)=>a.say.get(key(o.name))||a.fact,twist=(a,o)=>(a.act.get(key(o.name))||'').split(/ (.*)/).slice(0,2);
// ── what you have had, and how good you are ──
/// One letter for each question, at the place of its number: `.` never had, `x` it came and you had no answer, 0 to 5 how rare yours was. src/fall.rs puts them together in the same way.
const mark=(log,id,c)=>log.padEnd(id+1,'.').slice(0,id)+c+log.padEnd(id+1,'.').slice(id+1),mix=(a,b)=>/^[.x0-5]*$/.test(b)?Array.from({length:Math.max(a.length,b.length)},(_,i)=>{const x=a[i]||'.',y=b[i]||'.';return x==='.'||x==='x'&&y!=='.'?y:x}).join(''):a;
/// What all of it says: how many came, how many points, how many of each tier (and without an answer), and the points for each kind of question, the best first.
function stats(all,log){const r={n:0,points:0,none:0,tiers:TIERS.map(()=>0),kinds:[]},k=new Map;for(const a of all){const c=log[a.id]||'.';if(c==='.')continue;const p=c==='x'?0:TIERS[c][1];r.n++;r.points+=p;if(c==='x')r.none++;else r.tiers[c]++;const of=k.get(a.kind)||[0,0];k.set(a.kind,[of[0]+1,of[1]+p])}
r.kinds=[...k].map(([kind,[n,p]])=>({kind,n,each:Math.round(p/n)})).sort((a,b)=>b.each-a.each||b.n-a.n);r.each=r.n?Math.round(r.points/r.n):0;return r}
/// The next one: never one you have had. `round`: the ones of this round, so it is about something else, and every kind lasts as long as the others.
/// The second and the fifth of a round are about what everybody talks about right now (trendy.txt), and the first, the fourth and the last about what everybody has at home (everyday.txt), for as long as there are any.
const sort=a=>a.id>600?0:a.id>400?1:2,SORTS=[0,1,2,0,1,2,0];
function draw(all,had,round,rnd=Math.random){let left=all.filter(a=>!had.has(a.id));if(!left.length)return null;const now=left.filter(a=>sort(a)===SORTS[round.length%7]);if(now.length)left=now;const n=new Map;for(const a of left)n.set(a.kind,(n.get(a.kind)||0)+1);for(const a of round)if(!n.has(a.kind))n.set(a.kind,0);
const used=k=>round.filter(a=>a.kind===k).length,room=left.filter(a=>used(a.kind)<Math.ceil(7*n.get(a.kind)/left.length)),fresh=room.filter(a=>round.at(-1)?.kind!==a.kind),l=fresh.length?fresh:room.length?room:left;return l[Math.floor(rnd()*l.length)]}
