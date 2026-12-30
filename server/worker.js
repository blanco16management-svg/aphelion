// Aphelion's server: usernames, invites, everyone's public page, and the weather on its way through.
// What it keeps is in schema.sql. It writes no logs of its own.
import { pictureOf, badgesOf, mayWear, BADGES } from './faces.js';
import { rude } from './words.js';

/// A name of 3 characters takes one invited friend, one of 2 takes five. No number of friends gives you a single character: that takes a rare code.
export const needs = name => ({ 1: Infinity, 2: 5, 3: 1 })[name.length] ?? 0;
/// Letters, digits and _ in between, all lower case.
export const good = name => /^[a-z0-9](?:[a-z0-9_]{0,18}[a-z0-9])?$/.test(name) && !/__/.test(name);
// Names that could pass for Aphelion itself, or that the website may want one day.
const TAKEN = new Set(`aphelion aphelionbrowser hush admin administrator root system support help helpdesk contact about privacy terms legal security safety press news blog docs
download downloads get install update updates release releases changelog store shop buy pro one plus pay billing api app apps www mail email web site status login logout signin signup
register account accounts settings profile user users name names me you invite invites official team staff mod moderator owner founder mac macos windows iphone ios android linux
browser font fonts img image images js css static assets public null undefined true false test 404 index home en sv de fr es bro report reports rules guidelines abuse handle handles free hit get lists`.split(/\s+/));
/// The owner's name. Nobody else can have it, whatever code they bring.
const OWNER = 'bro', held = (name, p) => TAKEN.has(name) && !(name === OWNER && p?.boss);
/// Close to a name that is taken, and long enough for everyone. Nothing that sounds like Aphelion itself.
const near = name => TAKEN.has(name) || rude(name) ? [] : [`its${name}`, `${name}hq`, `${name}xo`, `the${name}`, `${name}one`, `hey${name}`, `${name}_${10 + name.length * 7 % 90}`, `real${name}`, `${name}zero`].filter(n => n.length > 3 && good(n) && !TAKEN.has(n));

const HEAD = { 'cache-control': 'no-store', 'x-content-type-options': 'nosniff', 'referrer-policy': 'no-referrer' };
const json = (o, status = 200, more = {}) => new Response(JSON.stringify(o), { status, headers: { ...HEAD, 'content-type': 'application/json', ...more } });
const no = (why, status = 400) => json({ error: why }, status);
const hex = b => [...new Uint8Array(b)].map(x => x.toString(16).padStart(2, '0')).join('');
const hash = async (what, s) => hex(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`aphelion ${what} ${s}`)));
/// The computer's own hash goes through a secret only the server has, so the list says nothing to anyone else.
const mark = async (env, s) => hex(await crypto.subtle.sign('HMAC', await crypto.subtle.importKey('raw', new TextEncoder().encode(env.PEPPER), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']), new TextEncoder().encode(s)));
const SECRET = /^[0-9a-f]{64}$/, CODE = /^[0-9A-HJKMNP-TV-Z]{20}$/, RARE = /^[0-9A-Z]{6,20}$/, month = () => new Date().toISOString().slice(0, 7);
const SWEDEN = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Europe/Stockholm' }), today = () => SWEDEN.format(new Date());
/// 0, O and 1, I, L are the same when you type a code by hand.
export const typed = c => String(c ?? '').toUpperCase().replace(/[^0-9A-Z]/g, '').replace(/O/g, '0').replace(/[IL]/g, '1');
const tell = p => ({ no: p.no, name: p.name, invited: p.invited, joined: p.joined, ...p.rare ? { rare: true } : {}, ...p.boss ? { boss: true } : {}, ...p.face ? { face: p.face } : {}, ...p.badges ? { badges: p.badges.split(',') } : {}, ...p.type ? { type: p.type } : {} });
/// What Aphelion Wrapped can say about somebody.
const TYPES = new Set(['Night owl', 'Early bird', 'Music lover', 'Explorer', 'Regular', 'Searcher', 'Tab collector', 'Weekender', 'All-rounder']);
const LETTERS = '0123456789ABCDEFGHJKMNPQRSTVWXYZ', newCode = () => [...crypto.getRandomValues(new Uint8Array(16))].map(b => LETTERS[b & 31]).join('');
/// A rare code that nobody has used. Nothing for one that was used, and nothing for one that never was.
const rare = async (env, c) => RARE.test(c) ? env.DB.prepare('SELECT * FROM codes WHERE code = ?').bind(await hash('rare', c)).first() : null;
/// Nobody can have it: it is rude or hateful, or it was taken away from someone. The owner's own name is never either.
const banned = async (env, name) => name !== OWNER && (rude(name) || !!await env.DB.prepare('SELECT 1 FROM removed WHERE name = ?').bind(name).first());
/// `rude` is for the iPhone, which can say why. To a computer the name is taken.
const never = () => json({ error: 'taken', rude: true }, 409);
/// What a report can be about.
export const WHY = new Set(['hate', 'rude', 'pretend', 'private', 'illegal', 'other']);
const MAIL = /^[^\s@<>",;:()\\[\]]{1,64}@[a-z0-9-]+(\.[a-z0-9-]+)+$/i;
/// The owner can choose a code. It says exactly what they typed, in capitals with - in between. Nothing for something that can't be one.
/// 20 with every -, because the field where people type it takes no more in 2.3.2 and older.
const chosen = s => { const c = s.trim().toUpperCase().replace(/[\s_-]+/g, '-'); return /^[0-9A-Z]+(-[0-9A-Z]+)*$/.test(c) && c.length <= 20 && RARE.test(typed(c)) ? c : null };
/// Nobody's name is a code. People type names in the same field, and would get what was meant for someone else.
const called = (env, c) => [...TAKEN].some(n => typed(n) === c) || env.DB.prepare("SELECT 1 FROM people WHERE replace(replace(replace(replace(upper(name), '_', ''), 'O', '0'), 'I', '1'), 'L', '1') = ?").bind(c).first();
/// The other way around: a new name that is an unused code, unless it is the one that was brought along. Whoever typed that name would get the code.
const hidden = async (env, name, c) => { const w = typed(name), i = RARE.test(w) && await hash('rare', w); return !!i && i !== c?.code && !!await env.DB.prepare('SELECT 1 FROM codes WHERE code = ? AND used IS NULL').bind(i).first() };
const unique = e => /UNIQUE/i.test(String(e?.message));

async function me(req, env) {
  const key = (req.headers.get('authorization') || '').replace(/^Bearer /, '');
  const p = SECRET.test(key) ? await env.DB.prepare('SELECT p.* FROM keys k JOIN people p ON p.no = k.no WHERE k.key = ?').bind(await hash('key', key)).first() : null;
  // An iPhone asks not to be counted, and isn't.
  // The last day someone was here, and only the last. The owner sees how many that are in a week, to know whether anyone uses Aphelion.
  if (p && req.headers.get('dnt') !== '1' && p.seen !== today()) await env.DB.prepare('UPDATE people SET seen = ? WHERE no = ?').bind(today(), p.no).run();
  return p;
}

/// No name belongs to this key. If it was taken away, the person hears which one and why.
async function gone(req, env) {
  const key = (req.headers.get('authorization') || '').replace(/^Bearer /, '');
  const r = SECRET.test(key) ? await env.DB.prepare('SELECT r.name, r.why FROM gone g JOIN removed r ON r.name = g.name WHERE g.key = ?').bind(await hash('key', key)).first() : null;
  return json({ error: 'key', ...r ? { removed: { name: r.name, why: r.why } } : {} }, 401);
}

const API = {
  /// Is it free, and how many friends does it take?
  async 'GET name'(req, env, name) {
    if (!good(name)) return no('name');
    if (await banned(env, name)) return json({ free: false, rude: true, ideas: [] });
    const old = TAKEN.has(name) || await env.DB.prepare('SELECT 1 FROM people WHERE name = ?').bind(name).first();
    if (!old) return json({ free: true });
    const ideas = near(name), gone = ideas.length ? (await env.DB.prepare(`SELECT name FROM people WHERE name IN (${ideas.map(() => '?')})`).bind(...ideas).all()).results.map(p => p.name) : [];
    return json({ free: false, ideas: ideas.filter(n => !gone.includes(n)).slice(0, 3) });
  },
  /// One field for both: the name of a friend, or a rare code. This says which it is.
  async 'POST enter'(req, env) {
    const b = await req.json().catch(() => ({})), word = String(b.word ?? '').trim(), c = word[0] === '@' ? null : await rare(env, typed(word)), name = word.toLowerCase().replace(/^@/, '');
    if (c) return c.used == null ? json(c.boss ? { rare: true, name: OWNER } : { rare: true }) : no('used', 409);
    if (good(name) && await env.DB.prepare('SELECT 1 FROM people WHERE name = ?').bind(name).first()) return json({ friend: name });
    return no(/-/.test(word) ? 'rare' : 'by', 404);
  },
  async 'GET me'(req, env) { const p = await me(req, env); return p ? json(tell(p)) : gone(req, env) },
  /// A new name, made on a computer or an iPhone that has none. An iPhone sends no `computer` and no `by`: nobody is invited there, and nothing about the device is told.
  async 'POST me'(req, env) {
    const b = await req.json().catch(() => ({})), name = String(b.name ?? '').toLowerCase(), code = typed(b.code), by = String(b.by ?? '').trim().toLowerCase().replace(/^@/, ''), ticket = typed(b.rare);
    if (!good(name)) return no('name');
    if (!SECRET.test(b.key) || !CODE.test(code) || b.computer !== undefined && !SECRET.test(b.computer) || by && !b.computer) return no('broken');
    if (await banned(env, name)) return never();
    // First of all: if the answer got lost the last time, this device has its name already, and its code was used by itself.
    const key = await hash('key', b.key);
    if (await env.DB.prepare('SELECT 1 FROM keys WHERE key = ?').bind(key).first()) return no('have', 409);
    const c = ticket ? await rare(env, ticket) : null;
    if (ticket && !c) return no('rare', 404);
    if (c?.used != null) return no('used', 409);
    if (held(name, c) || await hidden(env, name, c)) return no('taken', 409);
    if (needs(name) && !c) return no('short', 403);
    if (by && !(good(by) && await env.DB.prepare('SELECT 1 FROM people WHERE name = ?').bind(by).first())) return no('by', 404);
    const computer = b.computer && await mark(env, b.computer);
    const seen = !computer || !!await env.DB.prepare('SELECT 1 FROM computers WHERE id = ?').bind(computer).first();
    // All of it happens, or none of it. Two who want the same name at the same time: the second is told it is taken.
    const all = [
      env.DB.prepare('INSERT INTO people (no, name, code, joined, rare, boss, seen) VALUES (?, ?, ?, ?, ?, ?, ?)').bind(c?.boss ? 1 : null, name, await hash('code', code), month(), c ? 1 : 0, c?.boss ? 1 : 0, computer ? today() : ''),
      env.DB.prepare('INSERT INTO keys (key, no, at) SELECT ?, no, ? FROM people WHERE name = ?').bind(key, Math.floor(Date.now() / 1000), name),
    ];
    // Someone else may have used the code a moment ago. Then the first line here runs into the code that is there already, and nothing of all this happens.
    if (c) all.push(env.DB.prepare('INSERT INTO codes (code, start, made, boss, used) SELECT code, start, made, boss, (SELECT no FROM people WHERE name = ?1) FROM codes WHERE code = ?2 AND used IS NOT NULL').bind(name, c.code), env.DB.prepare('UPDATE codes SET used = (SELECT no FROM people WHERE name = ?1) WHERE code = ?2').bind(name, c.code));
    // Without OR IGNORE: when the same computer asks twice at once, only one of them counts.
    if (!seen) all.push(env.DB.prepare('INSERT INTO computers (id) VALUES (?)').bind(computer));
    if (by && !seen) all.push(env.DB.prepare('UPDATE people SET invited = invited + 1 WHERE name = ?').bind(by));
    try { await env.DB.batch(all) } catch (e) { if (unique(e)) return no(/codes\./.test(e.message) ? 'used' : /keys\./.test(e.message) ? 'have' : 'taken', 409); throw e }
    return json({ ...tell(await env.DB.prepare('SELECT * FROM people WHERE name = ?').bind(name).first()), counted: !!by && !seen });
  },
  /// Another name instead. The old one is free at once.
  async 'POST me/name'(req, env) {
    const p = await me(req, env), b = await req.json().catch(() => ({})), name = String(b.name ?? '').toLowerCase();
    if (!p) return no('key', 401);
    if (!good(name)) return no('name');
    if (held(name, p) || name !== p.name && await hidden(env, name)) return no('taken', 409);
    if (await banned(env, name)) return never();
    if (p.invited < needs(name) && !p.rare) return no('short', 403);
    try { await env.DB.prepare('UPDATE people SET name = ? WHERE no = ?').bind(name, p.no).run() } catch (e) { if (unique(e)) return no('taken', 409); throw e }
    return json(tell({ ...p, name }));
  },
  /// The picture, and which badges everyone can see. Both have to be yours.
  async 'POST me/look'(req, env) {
    const p = await me(req, env), b = await req.json().catch(() => ({}));
    if (!p) return no('key', 401);
    const type = TYPES.has(b.type) ? b.type : p.type, face = typeof b.face === 'string' ? b.face : p.face, has = badgesOf({ ...p, type }).map(x => x[0]);
    if (!mayWear(p, face)) return no('face', 403);
    const badges = (Array.isArray(b.badges) ? has.filter(x => b.badges.includes(x)) : p.badges.split(',').filter(x => has.includes(x))).join(',');
    // Nobody hears what kind of browser you are before you show it.
    const now = { ...p, face, badges, type: badges.includes('wrapped') ? type : '' };
    await env.DB.prepare('UPDATE people SET face = ?, badges = ?, type = ? WHERE no = ?').bind(now.face, now.badges, now.type, p.no).run();
    return json(tell(now));
  },
  /// A rare code for someone who already has a name. After this they can change it to any length.
  async 'POST me/rare'(req, env) {
    const p = await me(req, env), b = await req.json().catch(() => ({})), c = await rare(env, typed(b.rare));
    if (!p) return no('key', 401);
    if (!c || c.boss) return no('rare', 404);
    // The same person with the same code again: the last answer got lost.
    if (p.rare) return c.used === p.no ? json(tell(p)) : no('have', 409);
    if (c.used != null) return no('used', 409);
    // Both, or neither: a code is never gone without giving anything.
    const [took] = await env.DB.batch([env.DB.prepare('UPDATE codes SET used = ? WHERE code = ? AND used IS NULL').bind(p.no, c.code), env.DB.prepare('UPDATE people SET rare = 1 WHERE no = ?1 AND EXISTS (SELECT 1 FROM codes WHERE code = ?2 AND used = ?1)').bind(p.no, c.code)]);
    if (!took.meta.changes) return no('used', 409);
    return json(tell({ ...p, rare: 1 }));
  },
  /// Only for the owner: a new rare code, made here or chosen by the owner, and which ones were used. Anyone else hears that there is nothing here.
  async 'POST me/codes'(req, env) {
    if (!(await me(req, env))?.boss) return no('nothing here', 404);
    const b = await req.json().catch(() => ({}));
    // Takes back a code that nobody has used.
    // One that isn't there any more is just as gone: maybe the answer got lost the last time.
    if (b.gone) {
      await env.DB.prepare('DELETE FROM codes WHERE code = ? AND boss = 0 AND used IS NULL').bind(String(b.gone)).run();
      return await env.DB.prepare('SELECT 1 FROM codes WHERE code = ?').bind(String(b.gone)).first() ? no('used', 409) : json({ gone: true });
    }
    const own = String(b.code ?? '').trim(), c = own ? chosen(own) : newCode().match(/.{4}/g).join('-'), mine = own && b.random !== true;
    if (!c) return no('own');
    if (mine && await called(env, typed(c))) return no('person', 409);
    const id = await hash('rare', typed(c));
    // The beginning tells them apart in the list. One that the owner chose ends in dots. `random`: Aphelion made it, and sends the same one again when no answer came.
    try { await env.DB.prepare('INSERT INTO codes (code, start, made) VALUES (?, ?, ?)').bind(id, c.slice(0, 4) + (mine ? '…' : ''), Math.floor(Date.now() / 1000)).run() } catch (e) {
      if (!unique(e)) throw e;
      // It is there already. As long as nobody has used it, that is what was asked for: maybe the answer got lost the last time.
      const old = await env.DB.prepare('SELECT used, boss FROM codes WHERE code = ?').bind(id).first();
      return !old || old.boss || old.used != null ? no('used', 409) : json({ code: c, id, again: true });
    }
    return json({ code: c, id });
  },
  async 'GET me/codes'(req, env) {
    if (!(await me(req, env))?.boss) return no('nothing here', 404);
    return json({ codes: (await env.DB.prepare('SELECT c.code AS id, c.start, c.made, c.used, p.name FROM codes c LEFT JOIN people p ON p.no = c.used WHERE c.boss = 0 ORDER BY c.made DESC, c.rowid DESC LIMIT 200').all()).results });
  },
  /// The recovery code brings your name to this computer. The others keep it too.
  async 'POST me/recover'(req, env) {
    const b = await req.json().catch(() => ({})), code = typed(b.code);
    if (!CODE.test(code) || !SECRET.test(b.key)) return no('code', 404);
    const p = await env.DB.prepare('SELECT * FROM people WHERE code = ?').bind(await hash('code', code)).first();
    if (!p) {
      const r = await env.DB.prepare('SELECT name, why FROM removed WHERE code = ?').bind(await hash('code', code)).first();
      return json({ error: 'code', ...r ? { removed: r } : {} }, 404);
    }
    await env.DB.batch([
      env.DB.prepare('INSERT OR REPLACE INTO keys (key, no, at) VALUES (?, ?, ?)').bind(await hash('key', b.key), p.no, Math.floor(Date.now() / 1000)),
      // Ten computers are plenty. The oldest makes room.
      env.DB.prepare('DELETE FROM keys WHERE no = ?1 AND key NOT IN (SELECT key FROM keys WHERE no = ?1 ORDER BY at DESC, rowid DESC LIMIT 10)').bind(p.no),
    ]);
    return json(tell(p));
  },
  /// Only this device forgets the name. Its key stops working, and the others keep theirs.
  async 'POST me/leave'(req, env) {
    const p = await me(req, env);
    if (!p) return no('key', 401);
    await env.DB.prepare('DELETE FROM keys WHERE key = ?').bind(await hash('key', req.headers.get('authorization').replace(/^Bearer /, ''))).run();
    return json({ left: true });
  },
  /// Everything about you is gone, and your name is free.
  async 'DELETE me'(req, env) {
    const p = await me(req, env);
    if (!p) return no('key', 401);
    // A code that was used stays used, but no longer says by whom.
    await env.DB.batch([env.DB.prepare('UPDATE codes SET used = 0 WHERE used = ?').bind(p.no), env.DB.prepare('DELETE FROM reports WHERE no = ?').bind(p.no), env.DB.prepare('DELETE FROM keys WHERE no = ?').bind(p.no), env.DB.prepare('DELETE FROM people WHERE no = ?').bind(p.no)]);
    return json({ gone: true });
  },
  /// Someone says that a name is not all right. The owner reads it in the dashboard. A mail address is only there if they want an answer.
  async 'POST report'(req, env) {
    const b = await req.json().catch(() => ({})), name = String(b.name ?? '').trim().toLowerCase().replace(/^@/, ''), note = String(b.note ?? '').trim().slice(0, 1000), email = String(b.email ?? '').trim().toLowerCase();
    if (!WHY.has(b.why)) return no('why');
    if (email && (email.length > 120 || !MAIL.test(email))) return no('email');
    const p = good(name) && await env.DB.prepare('SELECT no FROM people WHERE name = ?').bind(name).first();
    if (!p) return no('who', 404);
    // Fifty about the same name say enough. The one who sends another hears the same as everyone.
    await env.DB.prepare('INSERT INTO reports (no, name, why, note, email, at) SELECT ?1, ?2, ?3, ?4, ?5, ?6 WHERE (SELECT COUNT(*) FROM reports WHERE no = ?1) < 50').bind(p.no, name, b.why, note, email, Math.floor(Date.now() / 1000)).run();
    return json({ got: true });
  },
  /// The Norwegian weather service sees this server, and not who asked. The same place is only asked for again when there is something new.
  async 'GET weather'(req, env, spot, ctx) {
    const m = /^(-?\d{1,2}\.\d\d),(-?\d{1,3}\.\d\d)$/.exec(spot);
    if (!m || Math.abs(m[1]) > 90 || Math.abs(m[2]) > 180) return no('place');
    const at = new Request(`https://api.aphelionbrowser.com/weather/${spot}`), kept = await caches.default.match(at);
    if (kept) return kept;
    const r = await fetch(`https://api.met.no/weatherapi/locationforecast/2.0/compact?lat=${+m[1]}&lon=${+m[2]}`, { headers: { 'user-agent': env.AGENT } });
    if (!r.ok) return no('weather', 502);
    const d = await r.json(), hours = (d.properties?.timeseries || []).map(t => {
      const next = t.data.next_1_hours || t.data.next_6_hours || t.data.next_12_hours;
      return next && [Date.parse(t.time) / 1000, t.data.instant.details.air_temperature, next.summary.symbol_code];
    }).filter(Boolean);
    const fresh = Math.min(7200, Math.max(1800, Math.round((Date.parse(r.headers.get('expires')) - Date.now()) / 1000) || 0));
    const out = json({ hours }, 200, { 'cache-control': `public, max-age=${fresh}` });
    ctx.waitUntil(caches.default.put(at, out.clone()));
    return out;
  },
};

/// How wide a name is, in its own font size, so that every name fits on one line of every screen.
const wide = name => [...'@' + name].reduce((w, c) => w + (c === '@' ? .97 : /[mw]/.test(c) ? .84 : /[ijl]/.test(c) ? .25 : /[frt1]/.test(c) ? .41 : .60), 0).toFixed(2);
const LOOK = `@font-face{font-family:Inter;src:url(/font/inter.woff2);font-weight:100 900}*{box-sizing:border-box;margin:0}:root{color-scheme:dark;--out:cubic-bezier(.16,1,.3,1)}html{background:#08090a;-webkit-text-size-adjust:100%}
body{position:relative;min-height:100vh;min-height:100svh;display:flex;flex-direction:column;align-items:center;justify-content:center;padding:clamp(20px,4svh,48px) 20px clamp(24px,5svh,56px);text-align:center;color:#d0d6e0;font:17px/1.5 Inter,-apple-system,"Segoe UI",system-ui,sans-serif;font-feature-settings:"cv01","ss03";letter-spacing:-.011em;-webkit-font-smoothing:antialiased;overflow-x:hidden}
#g{position:fixed;left:0;top:0;width:100%;height:100vh;height:100lvh;opacity:0;transition:opacity .9s ease-out;touch-action:pan-y}#g.on{opacity:1}main{--s:clamp(84px,17svh,176px);position:relative;display:flex;flex-direction:column;align-items:center;width:100%;pointer-events:none}main a{pointer-events:auto}a{color:inherit;text-underline-offset:.2em;text-decoration-thickness:1px;text-decoration-color:#ffffff4d}a:hover{text-decoration-color:currentColor}a:focus-visible{outline:2px solid #6cb2ff;outline-offset:3px;border-radius:4px}
.pic{flex:none;width:var(--s);height:var(--s);pointer-events:auto}.pic:empty{pointer-events:none}.face{display:block;width:100%;height:auto;border-radius:50%}.hop{transform-box:view-box;transform-origin:50% 100%}.eyes{transform-box:fill-box;transform-origin:50% 55%}.pic:hover .hop{animation:hop .5s cubic-bezier(.3,.6,.3,1)}.pic:hover .eyes{animation:blink .34s .3s ease-in-out}
@keyframes hop{0%{transform:none}14%{transform:scale(1.04,.95)}46%{transform:translateY(-4.5px) scale(.985,1.02)}78%{transform:scale(1.025,.975)}100%{transform:none}}@keyframes blink{45%,55%{transform:scaleY(.08)}}
h1{margin-top:clamp(6px,2.2svh,24px);color:#f7f8f8;font-weight:590;font-size:min(172px,17svh,calc((100vw - 40px)/var(--w)));line-height:1.12;letter-spacing:-.045em;white-space:nowrap}.rare{color:#f6d084}
.no{margin-top:clamp(4px,1svh,10px);font-variant-numeric:tabular-nums}.badges{list-style:none;padding:0;display:flex;flex-wrap:wrap;justify-content:center;gap:12px clamp(20px,3vw,40px);margin-top:clamp(10px,2svh,20px);color:#949aa4;font-size:14px;line-height:1.3}.shape{display:block;width:clamp(38px,6svh,56px);aspect-ratio:1;margin:0 auto 6px;color:#d0d6e0}.shape svg{display:block;width:100%;height:100%;fill:currentColor}.gold{color:#f6d084}
h2{margin-top:clamp(18px,4.6svh,60px);color:#f7f8f8;font-weight:590;font-size:clamp(24px,2.5vw,36px);line-height:1.2;letter-spacing:-.026em;text-wrap:balance;overflow-wrap:anywhere}.is{margin-top:8px;max-width:34em;text-wrap:balance}
.get{position:relative;margin-top:clamp(20px,3.6svh,36px)}.btn{position:relative;z-index:1;display:inline-flex;align-items:center;justify-content:center;height:54px;padding:0 30px;border-radius:27px;font-size:17px;font-weight:530;letter-spacing:-.014em;line-height:1;white-space:nowrap;text-decoration:none;color:#08090a;background:#e5e5e6;transition:background-color .12s,transform .12s}.btn:hover{background-color:#fff}.btn:active{transform:scale(.975)}.btn:focus-visible{border-radius:27px}.line{position:absolute;pointer-events:none;max-width:none}
.end{min-height:66px;margin-top:18px;font-size:14px;color:#949aa4}.how{max-width:31em;text-wrap:balance}.how b{font-weight:530;color:#d0d6e0}.have{display:inline-block;margin-top:6px}.rep{display:block;width:fit-content;margin:10px auto 0;font-size:13px;color:#7c828c}.have:hover,.rep:hover{color:#f7f8f8}
.pic{animation:face 1s .1s var(--out) both}h1,.no,.badges,h2,.is,.get,.end{animation:come 1s var(--out) both}h1{animation-delay:.2s}.no{animation-delay:.95s}.badges{animation-delay:1.05s}h2{animation-delay:1.55s}.is{animation-delay:1.64s}.get{animation-delay:1.73s}.end{animation-delay:1.9s}
@keyframes come{from{opacity:0;transform:translateY(16px)}}@keyframes face{from{opacity:0;transform:scale(.7)}}
#dust{position:absolute;left:0;top:0;z-index:5;pointer-events:none}.stars{opacity:0}h1.stars{animation:none}.stars.solid{opacity:1;transition:opacity .34s ease-out}
@media(max-height:700px){.end{min-height:0;margin-top:12px}h2{margin-top:16px}.get{margin-top:16px}body{padding-top:14px;padding-bottom:14px}}
@media(prefers-reduced-motion:reduce){*{animation:none!important;transition:none!important}}`;

/// Someone's page, which is also their invite. A name is only letters, digits and _, and everything else here is ours, so nothing needs escaping.
export function page(p) {
  const at = '@' + p.name, n = p.invited, shown = (p.badges || '').split(','), badges = badgesOf(p).filter(b => shown.includes(b[0]));
  return `<!doctype html><html lang=en><head><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1,viewport-fit=cover"><title>${at} on Aphelion</title>
<meta name=description content="Aphelion is a free, private browser that blocks ads and trackers. For iPhone, Mac and Windows."><meta name=robots content=noindex><meta name=theme-color content="#08090a">
<meta property=og:type content=profile><meta property=og:site_name content=Aphelion><meta property=og:title content="${at} on Aphelion"><meta property=og:description content="A free, private browser that blocks ads and trackers. For iPhone, Mac and Windows."><meta property=og:url content="https://aphelionbrowser.com/${p.name}"><meta property=og:image content="https://aphelionbrowser.com/img/share.jpg"><meta property=og:image:width content=1200><meta property=og:image:height content=630><meta name=twitter:card content=summary_large_image>
<link rel=icon href=/favicon.svg><link rel=preload href=/font/inter.woff2 as=font type=font/woff2 crossorigin><style>${LOOK}</style>
<noscript><style>html{overflow-x:hidden}body{overflow:hidden}main:before{content:"";position:absolute;z-index:-1;left:50%;top:calc(var(--s)/2);width:max(130vw,165svh);aspect-ratio:5/3;transform:translate(-50%,-46%);background:linear-gradient(#08090a33 46%,#08090ad9 57%),url(/img/galaxy.webp) 0 0/100% 100%}</style></noscript>
${['galaxy', 'words', 'line', 'invite'].map(f => `<script src="/js/${f}.js?v=iphone-2" defer></script>`).join('')}</head>
<body data-name=${p.name}><canvas id=g aria-hidden=true></canvas><main>
<div class=pic>${pictureOf(p)}</div>
<h1 style="--w:${wide(p.name)}"${p.rare ? ' class=rare' : ''}>${at}</h1>
<p class=no>No. ${p.no.toLocaleString('en')}${n ? ` · ${n.toLocaleString('en')} friend${n === 1 ? '' : 's'} invited` : ''}</p>
${badges.length ? `<ul class=badges aria-label=Badges>${badges.map(([k, title, line]) => `<li title="${line}"><span class="shape${k === 'rare' ? ' gold' : ''}"><svg viewBox="0 0 24 24" aria-hidden=true><path fill-rule=evenodd d="${BADGES[k]}"/></svg></span>${title}</li>`).join('')}</ul>\n` : ''}<h2>${at} invited you</h2>
<p class=is>Aphelion is a free, private browser for iPhone, Mac and Windows. It blocks ads and trackers.</p>
<div class=get><a class="btn big" href=/download>Get Aphelion</a></div>
<div class=end><p class=how role=status>When Aphelion asks if you were invited, type <b>${at}</b>.</p>
<a class=have href="aphelion-invite:${p.name}">I already have Aphelion</a>
<a class=rep href="/report#${p.name}">Report ${at}</a></div>
</main></body></html>`;
}
const PAGE = { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'no-cache', 'x-content-type-options': 'nosniff', 'referrer-policy': 'no-referrer', 'strict-transport-security': 'max-age=31536000; includeSubDomains',
  'content-security-policy': "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src 'self' data:; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'" };

/// The website asks here for an address it has no page for. That can only be a name. On its front page you can also look whether one is free.
async function person(req, env, url) {
  const ask = /^\/free\/([a-z0-9_]{1,20})$/.exec(url.pathname)?.[1];
  if (ask) return req.method !== 'GET' ? no('nothing here', 404) : await flood(req, env.READS) ? no('slow', 429) : API['GET name'](req, env, ask);
  // The page aphelionbrowser.com/report sends what was written there.
  if (url.pathname === '/report' && req.method === 'POST') return req.headers.get('origin') !== url.origin || +req.headers.get('content-length') > 6000 ? no('nothing here', 404) : await flood(req, env.WRITES) ? no('slow', 429) : API['POST report'](req, env);
  const name = /^\/@?([A-Za-z0-9_]{1,20})\/?$/.exec(url.pathname)?.[1].toLowerCase();
  const p = name && good(name) && ['GET', 'HEAD'].includes(req.method) && await env.DB.prepare('SELECT * FROM people WHERE name = ?').bind(name).first();
  return p ? new Response(req.method === 'HEAD' ? null : page(p), { headers: PAGE }) : new Response(null, { status: 404, headers: HEAD });
}

// Nobody needs more than this. Cloudflare counts for a minute and forgets.
/// These take a key nobody can guess, so they count like reading. Someone who tries all pictures isn't stopped after twelve.
const OFTEN = new Set(['POST me/look', 'POST me/codes']);
const flood = async (req, slow) => slow && !(await slow.limit({ key: req.headers.get('cf-connecting-ip') || '' })).success;

export default {
  async fetch(req, env, ctx) {
    const url = new URL(req.url);
    if (url.hostname !== env.API_HOST) return person(req, env, url).catch(() => new Response(null, { status: 503, headers: HEAD }));
    const path = url.pathname.slice(1).split('/'), [a, b] = path;
    const what = `${req.method} ${a}`, whole = `${what}/${b}`, f = API[whole] || (b === undefined) === (a === 'me' || a === 'enter' || a === 'report') && API[what];
    if (!f || path.length > 2) return no('nothing here', 404);
    if (await flood(req, req.method === 'GET' || OFTEN.has(whole) ? env.READS : env.WRITES)) return no('slow', 429);
    if (+req.headers.get('content-length') > 6000) return no('broken', 413);
    try { return await f(req, env, b ?? '', ctx) } catch { return no('server', 500) }
  },
};
