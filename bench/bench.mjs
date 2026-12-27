// node bench/bench.mjs path/to/Aphelion.app test…   Aphelion against Brave on this Mac. Tests: start home memory rest battery pages speedometer jetstream motion
// Aphelion has to be a build with the test driver (cargo build --release --features drive), in an app with a bundle id of its own.
// Both start with empty data of their own, on their usual settings, one at a time and taking turns, so the computer treats them alike.
// Results: bench/results/<time>.json, every single number, also the ones Aphelion loses.
import { spawnSync } from 'node:child_process';
import { cpSync, rmSync, mkdirSync, writeFileSync, readFileSync, appendFileSync, existsSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir, homedir } from 'node:os';
import { join, dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url)), [app, ...tests] = process.argv.slice(2);
const APHELION = resolve(app), BRAVE = '/Applications/Brave Browser.app';
const work = process.env.BENCH_WORK || join(tmpdir(), 'aphelion-bench'); mkdirSync(work, { recursive: true });
const run = (c, a) => { const r = spawnSync(c, a, { encoding: 'utf8', maxBuffer: 1 << 28 }); if (r.error) throw r.error; return r.stdout.trim() };
const wait = s => new Promise(r => setTimeout(r, s * 1000));
const until = async (what, secs, f) => { for (const end = Date.now() + secs * 1000; Date.now() < end; await wait(.1)) { const v = await f(); if (v) return v } throw new Error(`waited ${secs} s for ${what}`) };
const middle = l => { const s = [...l].sort((a, b) => a - b), m = s.length >> 1; return s.length ? s.length % 2 ? s[m] : (s[m - 1] + s[m]) / 2 : null };
const usage = join(work, 'usage'); run('clang', ['-O2', '-o', usage, join(here, 'usage.c')]);
const id = p => run('plutil', ['-extract', 'CFBundleIdentifier', 'raw', join(p, 'Contents/Info.plist')]);
const ID = id(APHELION); if (ID === 'se.hush.browser') throw new Error('That is the real Aphelion. Use a copy with a bundle id of its own.');

// The pages for "start", and where they say that they are on screen.
const marks = new Map();
const server = createServer((q, a) => {
  const [, what, n] = q.url.split('/');
  if (what === 'seen') { marks.set(n, performance.now()); a.end(); return }
  a.setHeader('content-type', 'text/html'); a.setHeader('cache-control', 'no-store');
  a.end(`<!doctype html><title>start</title><h1>Hello</h1><script>requestAnimationFrame(()=>requestAnimationFrame(()=>fetch('/seen/${n}')))</script>`);
});
await new Promise(r => server.listen(0, '127.0.0.1', r)); const PORT = server.address().port;

class Browser {
  copy(a, b) { rmSync(b, { recursive: true, force: true }); if (existsSync(a)) cpSync(a, b, { recursive: true }) }
  empty() { for (const [live, clean] of this.pairs()) this.copy(clean, live) }
  keep() { for (const [live, clean] of this.pairs()) this.copy(live, clean) }
  use(list) { if (list && process.env.LIST) console.log(this.name + '\n' + spawnSync(usage, [String(this.pid), 'list'], { encoding: 'utf8' }).stderr); return JSON.parse(run(usage, [String(this.pid)])) }
  async quit() {
    if (!this.pid) return;
    try { process.kill(this.pid, 'SIGTERM') } catch {}
    await until(`${this.name} to quit`, 15, () => { try { process.kill(this.pid, 0); return false } catch { return true } }).catch(() => { try { process.kill(this.pid, 'SIGKILL') } catch {} });
    this.pid = 0; this.closed?.(); await wait(1);
  }
  /// The one that wasn't there before, by its own data folder.
  async found(before, pattern) { this.pid = await until(`${this.name} to start`, 20, () => { const now = run('pgrep', ['-f', pattern]).split('\n').filter(p => p && !before.has(p)); return now.length ? Math.min(...now.map(Number)) : 0 }) }
}
class Aphelion extends Browser {
  name = 'Aphelion'; data = join(work, 'aphelion-data'); clean = join(work, 'aphelion-clean'); n = 0;
  site = ['Library/WebKit', 'Library/Caches', 'Library/HTTPStorages'].map(d => join(homedir(), d, ID));
  version = run('plutil', ['-extract', 'CFBundleShortVersionString', 'raw', join(APHELION, 'Contents/Info.plist')]); path = APHELION;
  /// WebKit keeps the prepared block lists with the website data, so both are put back as they were after the first start.
  pairs() { return [[this.data, this.clean], ...this.site.map((d, i) => [d, `${this.clean}-${i}`])] }
  async open(url) {
    this.live = join(work, 'live.txt'); this.log = join(work, 'aphelion.log'); writeFileSync(this.live, ''); writeFileSync(this.log, '');
    const exe = join(APHELION, 'Contents/MacOS/aphelion'), before = new Set(run('pgrep', ['-f', exe]).split('\n'));
    const t = performance.now();
    run('open', ['-n', '-a', APHELION, '--env', `APHELION_DATA=${this.data}`, '--env', `APHELION_LIVE=${this.live}`, '--env', `APHELION_WITHOUT=${process.env.WITHOUT || ''}`, '--stdout', this.log, ...(url ? [url] : [])]);
    await this.found(before, exe); return t;
  }
  say(l) { appendFileSync(this.live, l + '\n') }
  tab(url) { this.say(`new ${url}`) }
  async go(url) { this.say(`go ${url}`) }
  /// One line of script. The answer comes back in the log, after a number of its own.
  async js(code) {
    const k = `k${++this.n}`; this.say(`js JSON.stringify(['${k}',(()=>{try{return ${code}}catch(e){return null}})()])`);
    const line = await until('an answer', 20, () => readFileSync(this.log, 'utf8').split('\n').find(l => l.startsWith('js ') && l.includes(k)));
    return JSON.parse(JSON.parse(line.slice(3)))[1];
  }
}
class Brave extends Browser {
  name = 'Brave'; data = join(work, 'brave-data'); clean = join(work, 'brave-clean'); path = BRAVE;
  version = run('plutil', ['-extract', 'CFBundleShortVersionString', 'raw', join(BRAVE, 'Contents/Info.plist')]);
  pairs() { return [[this.data, this.clean]] }
  async open(url) {
    const pattern = `Brave Browser --user-data-dir=${this.data}`, before = new Set(run('pgrep', ['-f', pattern]).split('\n'));
    const t = performance.now();
    run('open', ['-n', '-a', BRAVE, '--args', `--user-data-dir=${this.data}`, '--remote-debugging-port=9377', '--no-first-run', '--no-default-browser-check', '--use-mock-keychain', '--mute-audio', ...(url ? [url] : [])]);
    await this.found(before, pattern); return t;
  }
  async list() { return (await (await fetch('http://127.0.0.1:9377/json')).json()).filter(t => t.type === 'page') }
  async tab(url) { this.at = (await (await fetch(`http://127.0.0.1:9377/json/new?${encodeURIComponent(url)}`, { method: 'PUT' })).json()).id; this.closed?.() }
  async ask(method, params = {}) {
    if (!this.ws) {
      const l = await until('Brave to answer', 15, async () => { try { return await this.list() } catch { return null } }), t = l.find(t => t.id === this.at) || l[0];
      this.at = t.id; this.ws = new WebSocket(t.webSocketDebuggerUrl); this.waits = new Map(); this.k = 0;
      this.ws.onmessage = m => { const d = JSON.parse(m.data); this.waits.get(d.id)?.(d); this.waits.delete(d.id) };
      await new Promise((r, no) => { this.ws.onopen = r; this.ws.onerror = no });
    }
    return new Promise((r, no) => { const id = ++this.k; this.waits.set(id, r); setTimeout(() => no(new Error('no answer from Brave')), 20000).unref(); this.ws.send(JSON.stringify({ id, method, params })) });
  }
  closed() { this.ws?.close(); this.ws = null }
  async go(url) { await this.ask('Page.navigate', { url }) }
  async js(code) { return JSON.parse((await this.ask('Runtime.evaluate', { expression: `JSON.stringify((()=>{try{return ${code}}catch(e){return null}})()??null)` })).result.result.value) }
}
const both = [new Aphelion, new Brave].filter(b => !process.env.ONLY || b.name === process.env.ONLY);

const SITES = ['https://www.theverge.com/', 'https://www.bbc.com/news', 'https://www.cnn.com/', 'https://www.theguardian.com/international', 'https://en.wikipedia.org/wiki/Aphelion', 'https://www.reddit.com/r/space/', 'https://github.com/WebKit/WebKit', 'https://www.nytimes.com/', 'https://www.imdb.com/', 'https://weather.com/'];
const MORE = ['https://www.theverge.com/tech', 'https://www.bbc.com/sport', 'https://edition.cnn.com/world', 'https://www.theguardian.com/science', 'https://en.wikipedia.org/wiki/Galaxy', 'https://arstechnica.com/', 'https://github.com/chromium/chromium', 'https://www.wired.com/', 'https://www.rottentomatoes.com/', 'https://www.independent.co.uk/', 'https://www.forbes.com/', 'https://techcrunch.com/', 'https://www.ikea.com/', 'https://www.ebay.com/', 'https://stackoverflow.com/questions', 'https://www.cnet.com/', 'https://www.espn.com/', 'https://www.nationalgeographic.com/', 'https://developer.mozilla.org/en-US/', 'https://www.apple.com/'];
const out = { when: new Date().toISOString(), computer: `${run('sysctl', ['-n', 'machdep.cpu.brand_string'])}, ${run('sysctl', ['-n', 'hw.memsize']) / 2 ** 30} GB`, system: run('sw_vers', ['-productVersion']), power: run('pmset', ['-g', 'batt']).split('\n')[0], versions: Object.fromEntries(both.map(b => [b.name, b.version])), // The apps as people install them, not the test build.
  size: Object.fromEntries(['/Applications/Aphelion.app', BRAVE].map(p => [p, Math.round(run('du', ['-sk', p]).split('\t')[0] / 1024)])) };
mkdirSync(join(here, 'results'), { recursive: true }); const file = join(here, 'results', out.when.replace(/[:.]/g, '-') + '.json');
const note = (test, b, v) => { ((out[test] ??= {})[b.name] ??= []).push(v); writeFileSync(file, JSON.stringify(out, null, 1)); console.log(test, b.name, JSON.stringify(v)) };
/// Every round the other one goes first.
const rounds = async (n, f) => { for (let i = 0; i < n; i++) for (const b of i % 2 ? [...both].reverse() : both) { try { await f(b, i) } catch (e) { note('failed', b, String(e)) } finally { await b.quit() } } };

// Once open and closed again: the block lists are ready, and nobody is measured on the very first start. FRESH=1 does that again.
await Promise.all(both.filter(b => process.env.FRESH || !existsSync(b.clean)).map(async b => { for (const p of b.pairs()) for (const d of p) rmSync(d, { recursive: true, force: true }); await b.open(); await wait(25); await b.quit(); b.keep() }));

const all = {
  async start() { await rounds(+process.env.ROUNDS || 10, async (b, i) => { b.empty(); await wait(2); const n = `${b.name}${i}`, t = await b.open(`http://127.0.0.1:${PORT}/start/${n}`); const seen = await until('the page', 20, () => marks.get(n)); note('start', b, Math.round(seen - t)) }) },
  async memory() {
    await rounds(+process.env.ROUNDS || 3, async b => {
      b.empty(); await b.open(); await wait(6); const r = { empty: b.use() };
      for (const [i, u] of [...SITES, ...MORE].slice(0, +process.env.TABS || 30).entries()) { await b.tab(u); await wait(3); if (process.env.LIST) console.log(b.name, u.slice(8, 40), JSON.stringify(await b.js(`[performance.getEntriesByType('resource').length,Math.round(performance.getEntriesByType('resource').reduce((n,r)=>n+(r.decodedBodySize||0),0)/1024),document.querySelectorAll('iframe').length,document.querySelectorAll('*').length]`))); if (i === 9 || i === 29) { await wait(15); r[i + 1] = b.use() } }
      if (process.env.LIST) console.log(spawnSync(usage, [String(b.pid), 'list'], { encoding: 'utf8' }).stderr); note('memory', b, r);
    });
  },
  /// The home screen, just left open.
  async home() { await rounds(+process.env.ROUNDS || 3, async b => { b.empty(); await b.open(); await wait(10); const from = b.use(true); await wait(20); const to = b.use(true); if (await b.js('document.hidden')) throw 'hidden: unlock the screen and leave the window uncovered'; note('home', b, { secs: 20, mb: to.mb, joule: +(to.joule - from.joule).toFixed(2), cpu: +(to.cpu - from.cpu).toFixed(2), wakes: to.wakes - from.wakes }) }) },
  /// Ten sites open and nobody touches anything: what the tabs still do by themselves.
  async rest() {
    await rounds(+process.env.ROUNDS || 3, async b => {
      b.empty(); await b.open(); await wait(5); for (const u of SITES) { await b.tab(u); await wait(2.5) } await wait(12);
      const from = b.use(true); await wait(20); const to = b.use(true); note('rest', b, { secs: 20, mb: to.mb, joule: +(to.joule - from.joule).toFixed(2), cpu: +(to.cpu - from.cpu).toFixed(2), wakes: to.wakes - from.wakes });
    });
  },
  /// Ten minutes of a normal day would be better, but this is the same for both: read a page, scroll, go to the next one.
  async battery() {
    await rounds(+process.env.ROUNDS || 3, async b => {
      b.empty(); await b.open(); await wait(8); const home = b.use(); await wait(20); const home2 = b.use();
      const from = b.use(), t = performance.now();
      for (const u of SITES) { await b.go(u); await wait(4); for (let i = 0; i < 4; i++) { await b.js(`(scrollBy({top:innerHeight*.8,behavior:'smooth'}),1)`); await wait(1.5) } }
      const to = b.use(); note('battery', b, { home: +(home2.joule - home.joule).toFixed(2), homeSecs: 20, sites: +(to.joule - from.joule).toFixed(2), cpu: +(to.cpu - from.cpu).toFixed(2), secs: Math.round((performance.now() - t) / 1000) });
    });
  },
  async pages() {
    await rounds(+process.env.ROUNDS || 5, async (b, round) => {
      b.empty(); await b.open('http://127.0.0.1:' + PORT + '/start/x'); await wait(6);
      for (const u of SITES) {
        await b.go(u); await wait(1);
        const look = `(()=>{const n=performance.getEntriesByType('navigation')[0],p=performance.getEntriesByName('first-contentful-paint')[0];return{u:location.hostname,title:document.title.slice(0,40),done:n.loadEventEnd,dom:n.domContentLoadedEventEnd,paint:p?p.startTime:null,parts:performance.getEntriesByType('resource').length}})()`;
        let v; try { v = await until(u, 40, async () => { const x = await b.js(look); return x && x.done > 0 && x.u !== '127.0.0.1' && x }) } catch { v = { slow: true } }
        note('pages', b, { round, site: u, ...v }); await wait(1);
      }
    });
  },
  async speedometer() { await rounds(+process.env.ROUNDS || 3, async b => { b.empty(); await b.open('https://browserbench.org/Speedometer3.1/?startAutomatically=true'); const v = await until('Speedometer', 400, async () => { await wait(5); const t = await b.js(`document.querySelector('#result-number')?.textContent`).catch(() => null); return t && parseFloat(t) }); note('speedometer', b, v) }) },
  async jetstream() { await rounds(+process.env.ROUNDS || 2, async b => { b.empty(); await b.open('https://browserbench.org/JetStream2.2/'); await wait(15); await b.js(`(JetStream.start(),1)`); const v = await until('JetStream', 900, async () => { await wait(8); const t = await b.js(`document.querySelector('#result-summary .score')?.textContent`).catch(() => null); return t && parseFloat(t) }); note('jetstream', b, v) }) },
  async motion() { await rounds(+process.env.ROUNDS || 2, async b => { b.empty(); await b.open('https://browserbench.org/MotionMark1.3.1/'); await wait(12); await b.js(`(benchmarkController.startBenchmark(),1)`); const v = await until('MotionMark', 900, async () => { await wait(8); const t = await b.js(`document.querySelector('#results .score')?.textContent`).catch(() => null); return t && parseFloat(t) }); note('motion', b, v) }) },
};
for (const t of tests) { console.log('==', t); await all[t]() }
writeFileSync(file, JSON.stringify(out, null, 1)); console.log(file); server.close(); process.exit(0);
