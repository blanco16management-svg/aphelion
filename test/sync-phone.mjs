// A phone for tests of sync: reads the code the test build prints, connects, and then changes things as a phone would.
//   node test/sync-phone.mjs <server> <lock.mjs> <file with what Aphelion printed> <file to write to>
import { readFileSync, writeFileSync, existsSync } from 'node:fs'; import { pathToFileURL } from 'node:url';
const [, , host, lockAt, log, out] = process.argv, L = await import(pathToFileURL(lockAt).href), wait = ms => new Promise(f => setTimeout(f, ms)), said = [], say = (...a) => { said.push(a.join(' ')); writeFileSync(out, said.join('\n') + '\n') };
const until = async (f, s = 25) => { for (let i = 0; i < s * 10; i++) { const r = await f(); if (r) return r; await wait(100) } throw new Error('nothing came') };
const code = L.unqr(await until(() => existsSync(log) && readFileSync(log, 'utf8').match(/code (https:\S+)/)?.[1], 90)), mine = L.some(32), P = await L.pubOf(mine), k = await L.pairKey(mine, code.C, code.secret, code.pair, code.C, P);
const me = { device: L.hex(L.some(8)), token: L.hex(L.some(32)), key: L.some(32) }, card = { id: me.device, token: await L.tokenHash(me.token), pub: L.b64(await L.pubOf(me.key)), name: 'Test iPhone', kind: 'phone' };
const ws = new WebSocket(`${host.replace('http', 'ws')}/1/pair/${L.hex(code.pair)}?side=phone`), got = []; ws.onmessage = e => got.push(JSON.parse(e.data)); ws.onclose = e => say('pair closed', e.code); await new Promise((y, n) => { ws.onopen = y; ws.onerror = n });
let sent = 0, read = 0; const tell = async o => L.b64(await L.pairBox(k, 'phone', sent++, o)), next = async () => { const m = await until(() => got.shift()); return L.pairOpen(k, 'computer', read++, L.un64(m.box)) };
ws.send(JSON.stringify({ p: L.b64(P), box: await tell({ do: 'hello', n: 0, device: card }) })); const who = await next(), n = await L.number(k); say('who', who.device.name, who.device.kind, 'number', n.slice(0, 3) + ' ' + n.slice(3));
const join = await next(); say('answer', join.do); ws.send(JSON.stringify({ box: await tell({ do: 'done' }) }));
const ring = join.ring, idKey = L.un64(ring.idKey), keys = Object.fromEntries(Object.entries(ring.keys).map(([e, v]) => [e, L.un64(v)])), epoch = join.epoch, H = { Authorization: 'Bearer ' + me.token, 'content-type': 'application/json' }, at = `${host}/1/space/${ring.space}`;
const have = {}; let rev = 0; const pull = async () => { const r = await (await fetch(`${at}/items?after=${rev}`, { headers: H })).json(); if (r.error) { if (said.at(-1) !== 'pull ' + r.error) say('pull', r.error); return } for (const i of r.items) { have[i.id] = { ...(await L.unbox(keys, ring.space, i.id, L.un64(i.box))), rev: i.rev } } rev = r.rev };
const put = async (kind, name, v, gone) => { const id = await L.itemId(idKey, kind, name), w = { k: kind, t: Date.now(), d: me.device, ...(gone ? { gone: true } : { v }) }; const r = await (await fetch(at + '/items', { method: 'POST', headers: H, body: JSON.stringify({ epoch, items: [{ id, base: have[id]?.rev || 0, box: L.b64(await L.box(keys[epoch], ring.space, id, epoch, w)), ...(gone ? { gone: true } : {}) }] }) })).json(); have[id] = { ...w, rev: r.saved?.[id] }; say('put', kind, name, r.saved?.[id] ? 'saved' : JSON.stringify(r)) };
const list = k => Object.values(have).filter(i => i.k === k && !i.gone).map(i => i.v);
await until(async () => { await pull(); return list('bookmark').length && list('tabs').length });
say('bookmarks', list('bookmark').map(b => b.title).sort().join('|')); say('settings', list('setting').map(s => s.key + '=' + s.value).sort().join('|')); say('tabs', list('tabs').map(t => t.name + ':' + t.tabs.map(x => x.url)).join('|')); say('cards', list('card').length);
await put('bookmark', 'https://from.phone/', { url: 'https://from.phone/', title: 'From the phone', added: 1700000000 });
await put('favorite', 'https://fav.phone/', { url: 'https://fav.phone/', title: 'Phone favorite', order: 'm' });
await put('setting', 'accent', { key: 'accent', value: 'Pink' }); await put('setting', 'shield', { key: 'shield', value: '0' });
await put('tabs', me.device, { name: 'Test iPhone', kind: 'phone', at: Math.floor(Date.now() / 1000), tabs: [{ url: 'https://open.phone/', title: 'Open on the phone', pinned: false, last: Math.floor(Date.now() / 1000) }] });
const first = list('bookmark').find(b => b.title === 'One'); if (first) await put('bookmark', first.url, null, true);
await put('page', L.hex(L.some(16)), { url: 'https://sent.phone/', title: 'Sent from the phone', from: 'Test iPhone', to: '*', at: Math.floor(Date.now() / 1000) }); say('ready');
await until(async () => { await pull(); return list('setting').some(s => s.key === 'clock' && s.value === '12') }, 20).then(() => say('the clock came')).catch(() => say('no clock'));
const r = await until(async () => { const r = await fetch(`${at}/items?after=0`, { headers: H }); return r.status === 401 && r }, 20).catch(() => null); say(r ? 'removed ' + (await r.json()).error : 'still in'); process.exit(0);
