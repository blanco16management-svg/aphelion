// The other side of the chat, for tests: a small server that keeps nothing, and an owner who answers. It opens what Aphelion sends with
// the real lock, and says WRONG when something is not as it should be. node test/chat.mjs [port]
import http from 'node:http'; import fs from 'node:fs'; import * as L from './chat-lock.mjs';
const me = L.pair(L.unhex(JSON.parse(fs.readFileSync(new URL('./chat-vectors.json', import.meta.url))).seed)), named = await L.name(me.open), port = +process.argv[2] || 8936;
const chats = new Map(), issues = [{ id: 7, title: 'Videos stop after ten seconds' }], wait = ms => new Promise(ok => setTimeout(ok, ms)); let pictures = 0;
const answer = async (c, o) => { const mid = L.hex(L.random(8)); c.list.push({ n: ++c.n, mid, mine: 1, body: await L.write(c.key, mid, true, o), at: Date.now() / 1000 | 0, pic: 0 }); c.typing = false; c.rev++ };
// When a message came and when Aphelion asked, in seconds: whether an answer is late here or there.
const note = (...w) => console.log((Date.now() / 1000 % 1000).toFixed(1), ...w);
const heard = async (c, v) => {
  note('heard');
  c.list.push({ n: ++c.n, mid: v.mid, mine: 0, body: v.body, at: Date.now() / 1000 | 0, pic: v.pic ? -1 : 0 }); c.rev++; const w = await L.read(c.key, v.mid, false, v.body);
  if (w.k !== 'text') return; await wait(500); c.seen = c.n; c.typing = true; c.rev++; await wait(1200);
  // "card beta" gets that card, the way the owner's page sends it.
  if (/^card [a-z]+$/.test(w.text)) return answer(c, { k: 'text', deck: w.text.slice(5), text: 'The words for an older Aphelion.' });
  await answer(c, w.pic ? { k: 'card', card: 'thanks', name: 'Ada' } : { k: 'text', text: `You wrote: ${w.text}${w.info ? ` (${w.info.system}, ${w.info.version})` : ''}${w.site ? ` on ${w.site}` : ''}` });
};
const DO = {
  hello: v => ({ is: 'ok', status: 'on', issues, fits: v.name === named }),
  async start(v) { const key = await L.unlock(v.id, v.lock, me); if (key.id !== v.id || key.token !== v.token || v.name !== named) return { is: 'no' }; const c = { key, list: [], n: 0, rev: 1, seen: 0, typing: false, pics: 0 }; chats.set(v.id, c); heard(c, v); return { is: 'ok' } },
  send(v, c) { if (!c.list.some(m => m.mid === v.mid)) heard(c, v); return { is: 'ok' } },
  read: (v, c) => (note('asked', v.rev, c.rev, c.typing ? 'writing' : ''), { is: v.rev === c.rev ? 'same' : 'ok', rev: c.rev, typing: c.typing, status: 'on', seen: c.seen, room: 2 - c.pics, ...v.rev === c.rev ? {} : { list: c.list.filter(m => m.n > v.after), ids: c.list.map(m => [m.mid, m.pic]) } }),
  unsay(v, c) { c.list = c.list.filter(m => m.mid !== v.mid); c.rev++; return { is: 'ok' } },
  close(v) { chats.delete(v.id); return { is: 'closed' } }, too: () => ({ is: 'ok' }), fixed: () => ({ is: 'ok', fixed: [], open: [7] }), thank: () => ({ is: 'ok' }), thanked: () => ({ is: 'waiting', nick: 'Ada', version: '9' }), unthank: () => ({ is: 'gone' }),
};
http.createServer(async (q, r) => {
  const parts = []; for await (const p of q) parts.push(p); const b = Buffer.concat(parts), u = new URL(q.url, 'http://x'), what = u.pathname.split('/').pop(), out = o => { r.writeHead(200, { 'content-type': 'application/json' }); r.end(JSON.stringify(o)) };
  try {
    if (what === 'said') return out({ chats: chats.size, pictures });
    if (what === 'picture') {
      const [id, token, mid] = [b.subarray(0, 32), b.subarray(32, 96), b.subarray(96, 112)].map(String), c = chats.get(id), m = c?.list.find(m => m.mid === mid); if (!m || c.key.token !== token) return out({ is: 'closed' });
      const p = await L.open(c.key, mid, false, new Uint8Array(b.subarray(112)), true); if (p[0] !== 0xff && p[0] !== 0x89 && p[0] !== 0x52) throw Error('not a picture'); m.pic = b.length; c.pics++; c.rev++; pictures++; return out({ is: 'ok' });
    }
    const v = JSON.parse(b), c = chats.get(v.id); if (!DO[what] || ['read', 'send', 'unsay'].includes(what) && c?.key.token !== v.token) return out({ is: 'closed' });
    out(await DO[what](v, c));
  } catch (e) { console.log('WRONG', what, e); out({ is: 'no' }) }
}).listen(port, '127.0.0.1', () => console.log(L.b64(me.open)));
