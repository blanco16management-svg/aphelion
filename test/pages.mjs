// How long websites take to load, measured from outside in the same way for every browser that speaks Chromium's protocol: Brave, and
// Aphelion's finished build on Windows. Nothing in the browser itself is changed for it.
// node test/pages.mjs out.json name=port [name=port…]     TIMES=5 SITES="simple https://a.se,ads https://b.se"
//   Brave:     brave --headless=new --remote-debugging-port=9601 --user-data-dir=<an empty folder>
//   Aphelion:  set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9602 before it starts. Only ever for a measurement.
// Cold: the cache is emptied before every load. Warm: right after a load of the same page. The browsers take turns, so a slow minute of
// the network hits all of them.
import { writeFileSync } from 'node:fs';
const [out, ...who] = process.argv.slice(2), TIMES = +(process.env.TIMES || 5), MOST = +(process.env.MOST || 20000), wait = ms => new Promise(r => setTimeout(r, ms));
const SITES = (process.env.SITES || 'simple https://en.wikipedia.org/wiki/Stockholm,simple https://news.ycombinator.com/,ads https://www.theguardian.com/international,ads https://www.dailymail.co.uk/home/index.html,app https://vscode.dev/').split(',').map(s => s.trim().split(' '));
async function connect(url) {
  const ws = new WebSocket(url), asked = new Map, ears = new Set; let n = 0; await new Promise((ok, no) => { ws.onopen = ok; ws.onerror = () => no(Error('no connection to ' + url)) });
  ws.onmessage = e => { const m = JSON.parse(e.data); if (m.id) { const a = asked.get(m.id); asked.delete(m.id); m.error ? a?.no(Error(m.error.message)) : a?.ok(m.result) } else for (const f of ears) f(m) };
  return { ask: (method, params = {}, sessionId) => new Promise((ok, no) => { const id = ++n; asked.set(id, { ok, no }); ws.send(JSON.stringify({ id, method, params, sessionId })); setTimeout(() => asked.delete(id) && no(Error(method + ' never answered')), 30000).unref() }), hear: f => { ears.add(f); return () => ears.delete(f) }, end: () => ws.close() };
}
const PAINT = `new Promise(ok=>{let l=null;try{new PerformanceObserver(e=>{for(const x of e.getEntries())l=x.startTime}).observe({type:'largest-contentful-paint',buffered:true})}catch{}setTimeout(()=>{const n=performance.getEntriesByType('navigation')[0]||{},f=performance.getEntriesByName('first-contentful-paint')[0];ok({ttfb:n.responseStart,fcp:f?f.startTime:null,lcp:l,load:n.loadEventEnd||null,http:n.nextHopProtocol,title:document.title})},300)})`;
async function browser(name, port) {
  const v = await (await fetch(`http://127.0.0.1:${port}/json/version`)).json(), b = await connect(v.webSocketDebuggerUrl);
  // Aphelion opens its own page by itself; any other browser gets a new one.
  // It also keeps an empty one ready that nobody sees, and a page nobody sees is never drawn.
  let page = null; for (const t of (await b.ask('Target.getTargets')).targetInfos.filter(t => t.type === 'page' && !/^devtools:/.test(t.url))) { const { sessionId } = await b.ask('Target.attachToTarget', { targetId: t.targetId, flatten: true }), on = await b.ask('Runtime.evaluate', { expression: 'document.visibilityState' }, sessionId).catch(() => null); await b.ask('Target.detachFromTarget', { sessionId }); if (on?.result.value === 'visible') { page = t.targetId; break } }
  page ||= (await b.ask('Target.createTarget', { url: 'about:blank' })).targetId;
  const { sessionId } = await b.ask('Target.attachToTarget', { targetId: page, flatten: true }); let now = null;
  b.hear(m => {
    if (m.method === 'Target.attachedToTarget') { const s = m.params.sessionId; for (const [w, p] of [['Network.enable', {}], ['Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: false, flatten: true }]]) b.ask(w, p, s).catch(() => {}); return }
    if (!now) return; if (m.method === 'Network.requestWillBeSent' && /^(https?|wss?):/.test(m.params.request.url)) now.asked++;
    if (m.method === 'Network.loadingFinished') now.bytes += Math.max(0, m.params.encodedDataLength); if (m.method === 'Network.loadingFailed' && m.params.blockedReason) now.stopped++;
    if (m.method === 'Page.loadEventFired' && m.sessionId === sessionId) now.done?.();
  });
  for (const [w, p] of [['Page.enable', {}], ['Network.enable', {}], ['Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: false, flatten: true }]]) await b.ask(w, p, sessionId);
  const load = async (url, cold) => {
    now = null; await b.ask('Page.navigate', { url: 'about:blank' }, sessionId); await wait(250); if (cold) await b.ask('Network.clearBrowserCache', {}, sessionId);
    const it = now = { asked: 0, bytes: 0, stopped: 0 }, loaded = new Promise(ok => { it.done = ok; setTimeout(ok, MOST) }); const g = await b.ask('Page.navigate', { url }, sessionId); if (g.errorText) return { error: g.errorText };
    // What comes in the second and a half after "loaded" still belongs to the page, for the count.
    await loaded; await wait(1500); const r = await b.ask('Runtime.evaluate', { expression: PAINT, awaitPromise: true, returnByValue: true }, sessionId).then(r => r.result.value, e => ({ error: e.message })); return { ...r, requests: it.asked, stopped: it.stopped, mb: it.bytes / 1e6 };
  };
  return { name, version: v.Browser, load, end: b.end };
}
export const middle = l => { const s = l.filter(Number.isFinite).sort((a, b) => a - b), m = s.length >> 1; return s.length ? s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2 : null };
if (out) {
  const all = await Promise.all(who.map(w => w.split('=')).map(([n, p]) => browser(n, p))), runs = [];
  for (const [kind, url] of SITES) for (let i = 0; i < TIMES; i++) for (const b of i % 2 ? [...all].reverse() : all) for (const cold of [true, false]) { const r = await b.load(url, cold).catch(e => ({ error: e.message })); runs.push({ browser: b.name, kind, url, cache: cold ? 'cold' : 'warm', ...r }); writeFileSync(out, JSON.stringify({ versions: all.map(b => [b.name, b.version]), runs })) }
  const COLS = ['ttfb', 'fcp', 'lcp', 'load', 'requests', 'mb']; console.log(all.map(b => `${b.name}: ${b.version}`).join('\n')); console.log(['site', 'cache', 'browser', ...COLS, 'good loads'].join(' | '));
  for (const [, url] of SITES) for (const cache of ['cold', 'warm']) for (const b of all) { const l = runs.filter(r => r.url === url && r.cache === cache && r.browser === b.name), ok = l.filter(r => !r.error && r.load); console.log([new URL(url).host, cache, b.name, ...COLS.map(c => { const m = middle(ok.map(r => r[c])); return m === null ? '-' : c === 'mb' ? m.toFixed(2) : Math.round(m) }), `${ok.length}/${l.length}`].join(' | ')) }
  for (const r of runs.filter(r => r.error)) console.log('error', r.browser, r.url, r.cache, r.error); for (const b of all) b.end();
}
