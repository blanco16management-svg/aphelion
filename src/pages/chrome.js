// Extensions are made for Chrome, and WebKit doesn't have everything Chrome has. One missing word is enough to stop one before
// it begins, and then its window stays empty. This runs before anything of the extension's own and fills the gaps: what can be
// done is done, by Aphelion where it needs to be, and what can't answers the way Chrome does when there is nothing to say.
(()=>{
const C=globalThis.chrome??globalThis.browser;
if(!C?.runtime?.id||!C.runtime.getManifest||globalThis.__aphelionfit)return;
Object.defineProperty(globalThis,'__aphelionfit',{value:1});
const M=C.runtime.getManifest(),ID=C.runtime.id,ASKED=new Set((M.permissions??[]).filter(p=>typeof p==='string')),WORKER=typeof document==='undefined';
const quiet=f=>{try{return f()}catch{}};
/// WebKit makes these objects anew when nobody holds them, without what was put in them. So they are held for as long as this runs.
const HELD=globalThis.__aphelionheld=[C];for(const k of Object.keys(Object.getOwnPropertyDescriptors(C)).concat('runtime action alarms browserAction bookmarks commands contextMenus menus cookies declarativeNetRequest devtools extension i18n notifications pageAction permissions scripting sidePanel storage tabs test webNavigation webRequest windows'.split(' ')))try{const o=C[k];if(o&&typeof o==='object'){HELD.push(o);for(const e of ['local','sync','session'])if(k==='storage'&&o[e])HELD.push(o[e])}}catch{}
/// Puts something there only when it isn't.
const fill=(o,all)=>{if(o)for(const k in all)if(quiet(()=>o[k])===undefined)quiet(()=>Object.defineProperty(o,k,{value:all[k],configurable:true,enumerable:true,writable:true}))};
/// A part that works in the background may run in a page nobody sees instead of a worker. Then it gets what a worker has.
const BACK=!WORKER&&/^\/_generated_background_page/.test(location.pathname);
if(BACK){const add=globalThis.addEventListener.bind(globalThis);fill(globalThis,{skipWaiting:async()=>{},clients:{claim:async()=>{},matchAll:async()=>[],get:async()=>undefined,openWindow:async u=>{await C.tabs.create({url:u});return null}},registration:{active:{state:'activated'},scope:C.runtime.getURL(''),update:async()=>{},unregister:async()=>true,showNotification:async()=>{},addEventListener(){},removeEventListener(){}}});
add('load',()=>{for(const k of['install','activate']){const e=new Event(k);e.waitUntil=()=>{};quiet(()=>globalThis['on'+k]?.(e));dispatchEvent(e)}},{once:true})}
/// WebKit finds its way to the listeners through this very name. Some put something empty in its place once they have started, so
/// that nothing else can use it, and hear nothing from then on. `chrome` can still be replaced, and that is the one they use.
quiet(()=>Object.defineProperty(globalThis,'browser',{get:()=>C,set(){},configurable:false,enumerable:true}));
// An older WebKit stops at "\-" inside [ ] in a pattern that is written the newest way (v), and NordPass stopped with it. There it is read again
// with the same sign by its number. Where even that isn't understood, it is read the way before (u).
if(quiet(()=>RegExp('a','v'))&&!quiet(()=>RegExp('[\\w\\-\\/]','v'))){const sign=['\\x2d','\\u002d','\\u{2d}'].find(s=>quiet(()=>RegExp('[\\w'+s+'\\/]','v').test('-'))),other=([p,f])=>{p=String(p?.source??p);return sign?[p.replace(/\\([^])/g,(m,c)=>c==='-'?sign:m),f]:[p,f.replace('v','u')]};
const again=(a,f)=>{try{return f(a)}catch(e){if(!String(a[1]).includes('v'))throw e;return f(other(a))}};globalThis.RegExp=new Proxy(RegExp,{apply:(t,me,a)=>again(a,a=>Reflect.apply(t,me,a)),construct:(t,a,n)=>again(a,a=>Reflect.construct(t,a,n===undefined?t:n))})}
// ── small parts ──
const over=(o,k,v)=>quiet(()=>Object.defineProperty(o,k,{value:v,configurable:true,enumerable:true,writable:true}));
/// A group of functions, for those who asked for it.
const group=(name,need,all)=>{if(need&&![].concat(need).some(n=>ASKED.has(n)))return;if(!C[name])over(C,name,{});fill(C[name],all)};
/// Answers with a promise, or through the function that was given last.
const does=f=>(...a)=>{const back=typeof a.at(-1)==='function'?a.pop():null,p=(async()=>f(...a))();if(!back)return p;p.then(v=>back(v),()=>back())};
const says=v=>does(()=>typeof v==='object'&&v?structuredClone(v):v);
const event=()=>{const all=new Set;return{addListener:f=>{typeof f==='function'&&all.add(f)},removeListener:f=>{all.delete(f)},hasListener:f=>all.has(f),hasListeners:()=>all.size>0,addRules(){},removeRules(){},getRules(){},_fire:(...a)=>{for(const f of [...all])try{f(...a)}catch(e){console.error(e)}},_all:all}};
const names=l=>Object.fromEntries(l.split(' ').map(n=>[n.toUpperCase().replace(/-/g,'_'),n]));
/// Aphelion itself.
const native=C.runtime.sendNativeMessage?.bind(C.runtime),ask=(what,more)=>native?native('aphelion',{what,...more}).then(r=>{if(r?.wrong)throw new Error(r.wrong);return r?.is}):Promise.reject(new Error('Not available.'));
if(!ASKED.has('nativeMessaging')){over(C.runtime,'sendNativeMessage',undefined);over(C.runtime,'connectNative',undefined)}
// ── who it thinks we are: the Chrome its package was made for ──
const N=globalThis.navigator,V='143',WHO=`Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/${V}.0.0.0 Safari/537.36`;
const brands=[{brand:'Chromium',version:V},{brand:'Google Chrome',version:V},{brand:'Not A(Brand',version:'24'}],data={brands,mobile:false,platform:'macOS'};
for(const[k,v]of Object.entries({userAgent:WHO,appVersion:WHO.slice(8),vendor:'Google Inc.',userAgentData:{...data,toJSON:()=>data,getHighEntropyValues:async()=>({...data,architecture:'arm',bitness:'64',model:'',platformVersion:'15.0.0',uaFullVersion:V+'.0.0.0',fullVersionList:brands})}}))quiet(()=>Object.defineProperty(N,k,{get:()=>v,configurable:true}));
// ── runtime ──
const R=C.runtime;
fill(R,{onUpdateAvailable:event(),onSuspend:event(),onSuspendCanceled:event(),onRestartRequired:event(),onBrowserUpdateAvailable:event(),onUserScriptMessage:event(),onUserScriptConnect:event(),onConnectNative:event(),
requestUpdateCheck:does(()=>({status:'no_update'})),restart(){},restartAfterDelay:does(()=>{}),
OnInstalledReason:names('install update chrome_update shared_module_update'),OnRestartRequiredReason:names('app_update os_update periodic'),PlatformOs:names('mac win android cros linux openbsd'),PlatformArch:names('arm arm64 x86-32 x86-64 mips mips64'),PlatformNaclArch:names('arm x86-32 x86-64 mips mips64'),RequestUpdateCheckStatus:names('throttled no_update update_available'),
ContextType:Object.fromEntries('TAB POPUP BACKGROUND OFFSCREEN_DOCUMENT SIDE_PANEL DEVELOPER_TOOLS'.split(' ').map(n=>[n,n])),
getContexts:does(async(want={})=>{const all=await ask('contexts').catch(()=>[]);if(!want?.contextTypes||want.contextTypes.includes('TAB'))for(const t of await C.tabs?.query?.({}).catch(()=>[])??[])if(t.url?.startsWith(R.getURL('')))all.push({contextType:'TAB',documentUrl:t.url,tabId:t.id,windowId:t.windowId});all.push({contextType:'BACKGROUND',contextId:'background',documentUrl:undefined,tabId:-1,windowId:-1,frameId:-1,incognito:false});
return all.map(c=>({contextId:c.contextType+c.documentUrl,tabId:-1,windowId:-1,frameId:0,incognito:false,documentOrigin:c.documentUrl&&new URL(R.getURL('')).origin,...c})).filter(c=>(!want.contextTypes||want.contextTypes.includes(c.contextType))&&(!want.documentUrls||want.documentUrls.includes(c.documentUrl))&&(!want.tabIds||want.tabIds.includes(c.tabId))&&(!want.windowIds||want.windowIds.includes(c.windowId)))})});
fill(C.extension,{getURL:p=>R.getURL(p),ViewType:names('tab popup')});
fill(C.i18n,{detectLanguage:says({isReliable:false,languages:[]})});
// ── pages it keeps out of sight ──
group('offscreen','offscreen',{createDocument:does(o=>ask('offscreen',{url:R.getURL(String(o?.url??'').replace(R.getURL(''),''))}).then(()=>{})),closeDocument:does(()=>ask('offscreen-close').then(()=>{})),hasDocument:does(()=>ask('contexts').then(l=>l.some(c=>c.contextType==='OFFSCREEN_DOCUMENT'),()=>false)),
Reason:Object.fromEntries('TESTING AUDIO_PLAYBACK IFRAME_SCRIPTING DOM_SCRAPING BLOBS DOM_PARSER USER_MEDIA DISPLAY_MEDIA WEB_RTC CLIPBOARD LOCAL_STORAGE WORKERS BATTERY_STATUS MATCH_MEDIA GEOLOCATION'.split(' ').map(n=>[n,n]))});
// ── signing in ──
group('identity',['identity','identity.email'],{getRedirectURL:(p='')=>`https://${ID}.chromiumapp.org/${String(p).replace(/^\//,'')}`,launchWebAuthFlow:does(o=>o?.interactive===false?Promise.reject(new Error('User interaction required.')):ask('auth',{url:String(o?.url)})),
getAuthToken:does(()=>{throw new Error('OAuth2 not granted or revoked.')}),removeCachedAuthToken:does(()=>{}),clearAllCachedAuthTokens:does(()=>{}),getProfileUserInfo:says({email:'',id:''}),getAccounts:says([]),onSignInChanged:event(),AccountStatus:names('SYNC ANY')});
// ── whether you are there, which is how some of them know when to lock ──
/// Aphelion wakes the ones that asked for this when the Mac gets locked, and remembers that it was, also when it's open again.
{const on=event(),add=on.addListener;let was='active',going=false;
const turn=async()=>{const s=await ask('idle-turn').catch(()=>null);if(!s)return;if(s.locked&&was!=='locked'){was='locked';on._fire('locked')}if(s.now!==was){was=s.now;on._fire(s.now)}};
on.addListener=f=>{add(f);if(!going){going=true;turn();setInterval(turn,15000)}};
group('idle','idle',{queryState:does(s=>ask('idle',{after:s})),setDetectionInterval:s=>{ask('idle-after',{after:s}).catch(()=>{})},getAutoLockDelay:says(0),onStateChanged:on,IdleState:names('active idle locked')})}
// ── the rest of what Chrome has ──
const setting=v=>({get:says({value:v,levelOfControl:'not_controllable'}),set:does(()=>{}),clear:does(()=>{}),onChange:event()}),settings=l=>Object.fromEntries(l.split(' ').map(n=>[n,setting(false)]));
const me=()=>({id:ID,name:M.name,shortName:M.short_name??M.name,description:M.description??'',version:M.version,mayDisable:true,enabled:true,type:'extension',installType:'normal',offlineEnabled:false,optionsUrl:'',permissions:[...ASKED],hostPermissions:M.host_permissions??[],icons:[]});
over(C,'management',C.management??{});fill(C.management,{getSelf:does(me),uninstallSelf:does(()=>{}),...ASKED.has('management')?{getAll:does(()=>[me()]),get:does(i=>{if(i===ID)return me();throw new Error('Failed to find extension with id '+i)}),setEnabled:does(()=>{}),getPermissionWarningsById:says([]),onInstalled:event(),onUninstalled:event(),onEnabled:event(),onDisabled:event()}:{}});
group('privacy','privacy',{services:settings('passwordSavingEnabled autofillEnabled autofillAddressEnabled autofillCreditCardEnabled alternateErrorPagesEnabled safeBrowsingEnabled searchSuggestEnabled spellingServiceEnabled translationServiceEnabled'),network:settings('networkPredictionEnabled webRTCIPHandlingPolicy'),websites:settings('hyperlinkAuditingEnabled referrersEnabled doNotTrackEnabled thirdPartyCookiesAllowed topicsEnabled fledgeEnabled adMeasurementEnabled protectedContentEnabled relatedWebsiteSetsEnabled'),IPHandlingPolicy:names('default')});
group('notifications','notifications',{create:does((i,o)=>{const n=typeof i==='string'&&i?i:crypto.randomUUID(),w=typeof i==='object'?i:o;ask('notify',{title:String(w?.title??''),text:String(w?.message??'')}).catch(()=>{});return n}),update:says(false),clear:says(true),getAll:says({}),getPermissionLevel:says('granted'),onClicked:event(),onClosed:event(),onButtonClicked:event(),onPermissionLevelChanged:event(),onShowSettings:event(),TemplateType:names('basic image list progress'),PermissionLevel:names('granted denied')});
const save=o=>{if(WORKER)throw new Error('Not available.');const a=document.createElement('a');a.href=o.url;a.download=(o.filename??'').split('/').at(-1);a.click();return Date.now()%1e9};
group('downloads','downloads',{download:does(save),search:says([]),pause:does(()=>{}),resume:does(()=>{}),cancel:does(()=>{}),erase:says([]),removeFile:does(()=>{}),open(){},show(){},showDefaultFolder(){},setUiOptions:does(()=>{}),setShelfEnabled(){},getFileIcon:says(''),acceptDanger:does(()=>{}),onCreated:event(),onChanged:event(),onErased:event(),onDeterminingFilename:event()});
group('history','history',{search:says([]),getVisits:says([]),addUrl:does(()=>{}),deleteUrl:does(()=>{}),deleteRange:does(()=>{}),deleteAll:does(()=>{}),onVisited:event(),onVisitRemoved:event()});
group('bookmarks','bookmarks',{get:says([]),getTree:says([{id:'0',title:'',children:[]}]),getChildren:says([]),getRecent:says([]),getSubTree:says([]),search:says([]),...Object.fromEntries('create update move remove removeTree'.split(' ').map(n=>[n,does(()=>{throw new Error('Bookmarks can’t be changed.')})])),...Object.fromEntries('onCreated onRemoved onChanged onMoved onChildrenReordered onImportBegan onImportEnded'.split(' ').map(n=>[n,event()]))});
group('topSites','topSites',{get:says([])});
group('sessions','sessions',{getRecentlyClosed:says([]),getDevices:says([]),restore:does(()=>{throw new Error('Nothing to restore.')}),onChanged:event(),MAX_SESSION_RESULTS:25});
group('browsingData','browsingData',{...Object.fromEntries('remove removeAppcache removeCache removeCacheStorage removeCookies removeDownloads removeFormData removeHistory removeIndexedDB removeLocalStorage removePasswords removeServiceWorkers removeWebSQL'.split(' ').map(n=>[n,does(()=>{})])),settings:says({options:{},dataToRemove:{},dataRemovalPermitted:{}})});
group('contentSettings','contentSettings',settings('automaticDownloads camera cookies fullscreen images javascript location microphone mouselock notifications plugins popups unsandboxedPlugins'));
group('proxy','proxy',{settings:setting({mode:'system'}),onProxyError:event()});
group('power','power',{requestKeepAwake(){},releaseKeepAwake(){},reportActivity:does(()=>{})});
group('search','search',{query:does(o=>C.tabs.create({url:'https://duckduckgo.com/?q='+encodeURIComponent(o?.text??'')}).then(()=>{}))});
group('tts','tts',{speak:does(()=>{}),stop(){},pause(){},resume(){},isSpeaking:says(false),getVoices:says([]),onEvent:event()});
group('fontSettings','fontSettings',{getFontList:says([]),getFont:says({fontId:'',levelOfControl:'not_controllable'})});
group('gcm','gcm',{register:does(()=>{throw new Error('Not available.')}),unregister:does(()=>{}),onMessage:event(),onMessagesDeleted:event(),onSendError:event()});
group('tabGroups','tabGroups',{query:says([]),get:does(()=>{throw new Error('No group with that id.')}),update:does(()=>{}),move:does(()=>{}),onCreated:event(),onMoved:event(),onRemoved:event(),onUpdated:event(),TAB_GROUP_ID_NONE:-1,Color:names('grey blue red yellow green pink purple cyan orange')});
group('debugger','debugger',{attach:does(()=>{throw new Error('Not available.')}),detach:does(()=>{}),sendCommand:does(()=>{throw new Error('Not available.')}),getTargets:says([]),onEvent:event(),onDetach:event()});
group('storage','storage',{managed:{get:says({}),getBytesInUse:says(0),getKeys:says([]),set:does(()=>{throw new Error('This is a read-only store.')}),remove:does(()=>{throw new Error('This is a read-only store.')}),clear:does(()=>{throw new Error('This is a read-only store.')}),setAccessLevel:does(()=>{}),onChanged:event()},AccessLevel:names('TRUSTED_CONTEXTS TRUSTED_AND_UNTRUSTED_CONTEXTS')});
fill(C.action,{setBadgeTextColor:does(()=>{}),getBadgeTextColor:says([255,255,255,255]),getUserSettings:says({isOnToolbar:true}),onUserSettingsChanged:event()});
fill(C.commands,{onCommand:event()});
// Chrome lets an extension look into parts of a page that are closed to everyone else. Aphelion uses it too, to see whether a window is empty.
// WebKit has it as well, but it answers nothing.
if(globalThis.Element){const shut=new WeakMap(),attach=Element.prototype.attachShadow;over(Element.prototype,'attachShadow',function attachShadow(o){const r=attach.call(this,o);shut.set(this,r);return r});
if(!C.dom)over(C,'dom',{});HELD.push(C.dom);over(C.dom,'openOrClosedShadowRoot',e=>e?.shadowRoot??shut.get(e)??null)}
fill(C.contextMenus,{ContextType:names('all page frame selection link editable image video audio launcher browser_action page_action action'),ItemType:names('normal checkbox radio separator')});
fill(C.scripting,{ExecutionWorld:{ISOLATED:'ISOLATED',MAIN:'MAIN'},StyleOrigin:{AUTHOR:'AUTHOR',USER:'USER'}});
/// What it puts into a website later on needs `guest.js` before it, just like what the manifest puts there.
if(C.scripting){const S=C.scripting,G='aphelion-guest.js',[run,put,change,list]=['executeScript','registerContentScripts','updateContentScripts','getRegisteredContentScripts'].map(k=>S[k]?.bind(S)),led=l=>Array.isArray(l)?l.map(s=>s?.js?.length&&s.world!=='MAIN'?{...s,js:[G,...s.js.filter(f=>f!==G)]}:s):l;
if(run)over(S,'executeScript',does(async o=>{if(o?.target&&o.world!=='MAIN')try{await Promise.race([run({target:o.target,files:[G],injectImmediately:true}),new Promise(r=>setTimeout(r,500))])}catch{}return run(o)}));
if(put)over(S,'registerContentScripts',does(l=>put(led(l))));if(change)over(S,'updateContentScripts',does(l=>change(led(l))));
if(list)over(S,'getRegisteredContentScripts',does(async(...a)=>(await list(...a)).map(s=>s.js?{...s,js:s.js.filter(f=>f.replace(/^\//,'')!==G)}:s)))}
fill(C.tabs,{discard:does(()=>{}),group:says(-1),ungroup:does(()=>{}),highlight:does(async o=>{const t=(await C.tabs.query({windowId:o?.windowId??C.windows.WINDOW_ID_CURRENT}))[[].concat(o?.tabs)[0]];if(t)await C.tabs.update(t.id,{active:true});return C.windows.getCurrent()}),getZoomSettings:says({mode:'automatic',scope:'per-origin',defaultZoomFactor:1}),setZoomSettings:does(()=>{}),onZoomChange:event(),onHighlightChanged:event(),TabStatus:names('unloaded loading complete'),MutedInfoReason:names('user capture extension'),WindowType:names('normal popup panel app devtools'),TAB_INDEX_NONE:-1});
fill(C.windows,{onBoundsChanged:event(),WindowType:names('normal popup panel app devtools'),WindowState:names('normal minimized maximized fullscreen locked-fullscreen'),CreateType:names('normal popup panel')});
fill(C.webRequest,{handlerBehaviorChanged:does(()=>{}),MAX_HANDLER_BEHAVIOR_CHANGED_CALLS_PER_10_MINUTES:20,ResourceType:names('main_frame sub_frame stylesheet script image font object xmlhttprequest ping csp_report media websocket webbundle other'),OnBeforeRequestOptions:names('blocking requestBody extraHeaders'),...Object.fromEntries('OnBeforeSendHeadersOptions OnSendHeadersOptions OnHeadersReceivedOptions OnAuthRequiredOptions OnResponseStartedOptions OnBeforeRedirectOptions OnCompletedOptions'.split(' ').map(n=>[n,n.includes('Send')?names('blocking requestHeaders extraHeaders'):{...names('blocking responseHeaders extraHeaders'),ASYNC_BLOCKING:'asyncBlocking'}])),OnErrorOccurredOptions:{EXTRA_HEADERS:'extraHeaders'}});
fill(C.declarativeNetRequest,{updateStaticRules:does(()=>{}),getDisabledRuleIds:says([]),getAvailableStaticRuleCount:says(30000),testMatchOutcome:says({matchedRules:[]}),onRuleMatchedDebug:event(),MAX_NUMBER_OF_DYNAMIC_RULES:30000,MAX_NUMBER_OF_UNSAFE_DYNAMIC_RULES:5000,MAX_NUMBER_OF_SESSION_RULES:5000,MAX_NUMBER_OF_UNSAFE_SESSION_RULES:5000,MAX_NUMBER_OF_REGEX_RULES:1000,MAX_NUMBER_OF_STATIC_RULESETS:100,MAX_NUMBER_OF_ENABLED_STATIC_RULESETS:50,GUARANTEED_MINIMUM_STATIC_RULES:30000,DYNAMIC_RULESET_ID:'_dynamic',SESSION_RULESET_ID:'_session',
RuleActionType:{BLOCK:'block',REDIRECT:'redirect',ALLOW:'allow',UPGRADE_SCHEME:'upgradeScheme',MODIFY_HEADERS:'modifyHeaders',ALLOW_ALL_REQUESTS:'allowAllRequests'},ResourceType:names('main_frame sub_frame stylesheet script image font object xmlhttprequest ping csp_report media websocket webtransport webbundle other'),HeaderOperation:names('append set remove'),RequestMethod:names('connect delete get head options patch post put other'),DomainType:{FIRST_PARTY:'firstParty',THIRD_PARTY:'thirdParty'}});
// Pages that change their address without loading: WebKit only says it about the tab.
if(C.webNavigation){const on=event(),add=on.addListener;let heard=false;on.addListener=f=>{add(f);if(!heard&&C.tabs?.onUpdated){heard=true;quiet(()=>C.tabs.onUpdated.addListener((id,c,t)=>{if(c.url&&t?.status==='complete')on._fire({tabId:id,url:c.url,frameId:0,parentFrameId:-1,processId:-1,documentLifecycle:'active',frameType:'outermost_frame',timeStamp:Date.now(),transitionType:'link',transitionQualifiers:[]})}))}};
fill(C.webNavigation,{onHistoryStateUpdated:on,onReferenceFragmentUpdated:event(),onCreatedNavigationTarget:event(),onTabReplaced:event(),TransitionType:names('link typed auto_bookmark auto_subframe manual_subframe generated start_page form_submit reload keyword keyword_generated')})}
// ── what is there, but stricter than in Chrome ──
/// Rights WebKit has no word for: the ones it asked for are there, the others aren't.
if(C.permissions){const KNOWN=new Set('activeTab alarms clipboardWrite contextMenus cookies declarativeNetRequest declarativeNetRequestFeedback declarativeNetRequestWithHostAccess menus nativeMessaging notifications scripting storage tabs unlimitedStorage webNavigation webRequest'.split(' ')),P=C.permissions,real=Object.fromEntries('contains request remove getAll'.split(' ').map(k=>[k,P[k]?.bind(P)]));
const split=o=>{const odd=(o?.permissions??[]).filter(p=>!KNOWN.has(p));return[odd,{...o,permissions:(o?.permissions??[]).filter(p=>KNOWN.has(p))}]},left=o=>o.permissions.length||o.origins?.length;
for(const k of['contains','request'])if(real[k])over(P,k,does(async o=>{const[odd,rest]=split(o);if(odd.some(p=>!ASKED.has(p)))return false;return left(rest)?real[k](rest):true}));
if(real.remove)over(P,'remove',does(async o=>{const[,rest]=split(o);return left(rest)?real.remove(rest):true}));
if(real.getAll)over(P,'getAll',does(async()=>{const a=await real.getAll();return{...a,permissions:[...new Set([...(a.permissions??[]),...[...ASKED].filter(p=>!KNOWN.has(p)&&!p.includes('://')&&p!=='<all_urls>')])]}}))}
/// It can look at what a page asks for, but not hold it up, and it only hears of what WebKit has a word for.
for(const k of'onBeforeRequest onBeforeSendHeaders onSendHeaders onHeadersReceived onAuthRequired onResponseStarted onBeforeRedirect onCompleted onErrorOccurred'.split(' ')){const E=quiet(()=>C.webRequest?.[k]);if(!E?.addListener)continue;HELD.push(E);const add=E.addListener.bind(E);
over(E,'addListener',(f,w,x)=>{w={...w};if(w.urls){w.urls=w.urls.filter(u=>/^(\*|https?):|^<all_urls>$/.test(u));if(!w.urls.length)return}if(w.types){w.types=w.types.filter(t=>!/^(webbundle|webtransport)$/.test(t));if(!w.types.length)return}
try{Array.isArray(x)?add(f,w,x.filter(o=>/^(request|response)Headers$|^requestBody$/.test(o))):add(f,w)}catch(e){console.warn(String(e))}})}
/// Several parts may listen to one message. WebKit takes the first answer, also an empty one from a part that had nothing to
/// say. In Chrome that part doesn't count, and the one that does answer is waited for.
for(const k of['onMessage','onMessageExternal']){const E=quiet(()=>R[k]);if(!E?.addListener)continue;HELD.push(E);
const add=E.addListener.bind(E),all=new Set;let hub=false;
const once=()=>{if(hub)return;add((m,from,reply)=>{let said=false,open=0,stay=false;
const say=v=>{if(!said){said=true;reply(v)}},done=()=>{if(!--open&&!stay)say(undefined)};
for(const f of[...all]){let r;try{r=f(m,from,say)}catch(e){console.error(e);continue}
if(r===true)stay=true;else if(typeof r?.then==='function'){open++;r.then(v=>{if(v!==undefined)say(v);done()},e=>{console.error(e);done()})}}
return stay||open>0||said});hub=true};
over(E,'addListener',f=>{if(typeof f!=='function')return;all.add(f);quiet(once)});over(E,'removeListener',f=>{all.delete(f)});over(E,'hasListener',f=>all.has(f));over(E,'hasListeners',()=>all.size>0);
}
/// What can't be written down is left out, as in Chrome. WebKit refuses all of it for one such thing.
for(const k of['local','session','sync']){const A=quiet(()=>C.storage?.[k]);if(!A?.set)continue;const set=A.set.bind(A);over(A,'set',does(async o=>{try{return await set(o)}catch(e){let c;try{c=JSON.parse(JSON.stringify(o))}catch{throw e}return set(c)}}))}
/// To itself, by name: that is the same as without the name.
if(R.sendMessage){const send=R.sendMessage.bind(R);over(R,'sendMessage',(...a)=>a.length>1&&a[0]===ID&&typeof a[1]!=='function'?send(...a.slice(1)):send(...a))}
/// Chrome says which tab it was opened from, and hands over a tab every time.
if(C.tabs?.create){const make=C.tabs.create.bind(C.tabs);over(C.tabs,'create',does(async o=>{const w={...o};for(const k of['openerTabId','selected','pinned'])if(w[k]===undefined||k==='openerTabId')delete w[k];return await make(w)??{id:-1,index:0,windowId:-1,url:w.url,active:true}}))}
/// Its small window is not in a tab, and Chrome says so. WebKit names the tab behind it, and then Proton Pass takes itself for a whole
/// page: it gives up the size it wanted, and its second button is out of sight.
if(!WORKER&&!BACK)fill(globalThis,{requestIdleCallback:f=>setTimeout(()=>{const t=performance.now();f({didTimeout:false,timeRemaining:()=>Math.max(0,50-performance.now()+t)})},1),cancelIdleCallback:n=>clearTimeout(n)});
const SMALL=()=>!WORKER&&!BACK&&!!quiet(()=>C.extension.getViews({type:'popup'}).includes(globalThis));
if(!WORKER&&C.tabs?.getCurrent){const own=C.tabs.getCurrent.bind(C.tabs);over(C.tabs,'getCurrent',does(async()=>SMALL()?undefined:await own()))}
/// WebKit before Safari 26 only lets it use WebAssembly when text may be run as code, too. Chrome doesn't allow that, so it is refused here.
/// `fit.rs` says when: then there are rules for script elements, and none for scripts in general.
{const P=String(M.content_security_policy?.extension_pages??'');if(!WORKER&&/(^|;)\s*script-src-elem\s/.test(P)&&!/(^|;)\s*(script|default)-src\s/.test(P)){
const no=()=>{throw new EvalError("Refused to evaluate a string as JavaScript because 'unsafe-eval' is not an allowed source of script.")};
over(globalThis,'eval',no);
// MetaMask goes through these before anything else and stops at one that isn't built like the real one.
let top;for(const F of[Function,(async()=>{}).constructor,(function*(){}).constructor,(async function*(){}).constructor]){const N=function(){no()},own=Object.getOwnPropertyDescriptor(F.prototype,'constructor');Object.defineProperties(N,{name:{value:F.name},length:{value:1},prototype:{value:F.prototype,writable:false}});
if(top)Object.setPrototypeOf(N,top);else{top=N;Object.defineProperty(globalThis,'Function',{...Object.getOwnPropertyDescriptor(globalThis,'Function'),value:N})}Object.defineProperty(F.prototype,'constructor',{...own,value:N})}
for(const k of['setTimeout','setInterval']){const real=globalThis[k].bind(globalThis);over(globalThis,k,(f,...a)=>typeof f==='function'?real(f,...a):no())}}}
// ── the panel beside the page: here it opens where the small window does ──
if(ASKED.has('sidePanel')&&C.action?.setPopup){let path=M.side_panel?.default_path??'',click=false,own=M.action?.default_popup??'';const set=C.action.setPopup.bind(C.action),now=()=>set({popup:click&&!own?path:own});
over(C.action,'setPopup',does(o=>{if(o?.tabId!=null)return set(o);own=String(o?.popup??'');return now()}));
/// A panel fills what it is given and has no size of its own, so in a small window it would be a dot.
if(!WORKER&&!BACK&&path&&location.pathname===new URL(R.getURL(path)).pathname&&quiet(()=>C.extension.getViews({type:'popup'}).includes(globalThis)))for(const[k,v]of[['minWidth','380px'],['minHeight','590px']])document.documentElement.style.setProperty(k.replace(/[A-Z]/,c=>'-'+c.toLowerCase()),v);
group('sidePanel','sidePanel',{setPanelBehavior:does(o=>{click=!!o?.openPanelOnActionClick;if(click)own='';return now()}),getPanelBehavior:does(()=>({openPanelOnActionClick:click})),setOptions:does(o=>{if(o?.path!=null&&o.tabId==null){path=String(o.path);return now()}}),getOptions:does(()=>({enabled:true,path})),getLayout:does(()=>({side:'right'})),
open:does(async()=>{await set({popup:path});try{await C.action.openPopup()}catch{await C.tabs.create({url:R.getURL(path)})}finally{setTimeout(()=>quiet(now),1000)}}),close:does(()=>{}),onOpened:event(),onClosed:event(),Side:names('left right')})}
/// Aphelion hears that its background part began and is still going a moment later. One that isn't gets started another way.
if(WORKER||BACK){ask('began').catch(()=>{});setTimeout(()=>ask('alive').catch(()=>{}),1200)}
})();
