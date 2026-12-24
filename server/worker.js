// Aphelion's server: usernames, invites, everyone's public page, and the weather on its way through.
// What it keeps is in schema.sql. It writes no logs of its own.
import { face, starsOf, badgesOf, mayWear, BADGES } from './faces.js';

/// A name of 3 characters takes one invited friend, one of 2 takes five. No number of friends gives you a single character: that takes a rare code.
export const needs = name => ({ 1: Infinity, 2: 5, 3: 1 })[name.length] ?? 0;
/// Letters, digits and _ in between, all lower case.
export const good = name => /^[a-z0-9](?:[a-z0-9_]{0,18}[a-z0-9])?$/.test(name) && !/__/.test(name);
// Names that could pass for Aphelion itself, or that the website may want one day.
const TAKEN = new Set(`aphelion aphelionbrowser hush admin administrator root system support help helpdesk contact about privacy terms legal security safety press news blog docs
download downloads get install update updates release releases changelog store shop buy pro one plus pay billing api app apps www mail email web site status login logout signin signup
register account accounts settings profile user users name names me you invite invites official team staff mod moderator owner founder mac macos windows iphone ios android linux
browser font fonts img image images js css static assets public null undefined true false test 404 index home en sv de fr es bro`.split(/\s+/));
/// The owner's name. Nobody else can have it, whatever code they bring.
const OWNER = 'bro', held = (name, p) => TAKEN.has(name) && !(name === OWNER && p?.boss);
/// Close to a name that is taken, and long enough for everyone. Nothing that sounds like Aphelion itself.
const near = name => TAKEN.has(name) ? [] : [`its${name}`, `${name}hq`, `${name}xo`, `the${name}`, `${name}one`, `hey${name}`, `${name}_${10 + name.length * 7 % 90}`, `real${name}`, `${name}zero`].filter(n => n.length > 3 && good(n) && !TAKEN.has(n));

const HEAD = { 'cache-control': 'no-store', 'x-content-type-options': 'nosniff', 'referrer-policy': 'no-referrer' };
const json = (o, status = 200, more = {}) => new Response(JSON.stringify(o), { status, headers: { ...HEAD, 'content-type': 'application/json', ...more } });
const no = (why, status = 400) => json({ error: why }, status);
const hex = b => [...new Uint8Array(b)].map(x => x.toString(16).padStart(2, '0')).join('');
const hash = async (what, s) => hex(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`aphelion ${what} ${s}`)));
/// The computer's own hash goes through a secret only the server has, so the list says nothing to anyone else.
const mark = async (env, s) => hex(await crypto.subtle.sign('HMAC', await crypto.subtle.importKey('raw', new TextEncoder().encode(env.PEPPER), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']), new TextEncoder().encode(s)));
const SECRET = /^[0-9a-f]{64}$/, CODE = /^[0-9A-HJKMNP-TV-Z]{20}$/, RARE = /^[0-9A-HJKMNP-TV-Z]{16}$/, month = () => new Date().toISOString().slice(0, 7);
/// 0, O and 1, I, L are the same when you type a code by hand.
export const typed = c => String(c ?? '').toUpperCase().replace(/[^0-9A-Z]/g, '').replace(/O/g, '0').replace(/[IL]/g, '1');
const tell = p => ({ no: p.no, name: p.name, invited: p.invited, joined: p.joined, ...p.rare ? { rare: true } : {}, ...p.boss ? { boss: true } : {}, ...p.face ? { face: p.face } : {}, ...p.badges ? { badges: p.badges.split(',') } : {}, ...p.type ? { type: p.type } : {} });
/// What Aphelion Wrapped can say about somebody.
const TYPES = new Set(['Night owl', 'Early bird', 'Music lover', 'Explorer', 'Regular', 'Searcher', 'Tab collector', 'Weekender', 'All-rounder']);
const LETTERS = '0123456789ABCDEFGHJKMNPQRSTVWXYZ', newCode = () => [...crypto.getRandomValues(new Uint8Array(16))].map(b => LETTERS[b & 31]).join('');
/// A rare code that nobody has used. Nothing for one that was used, and nothing for one that never was.
const rare = async (env, c) => RARE.test(c) ? env.DB.prepare('SELECT * FROM codes WHERE code = ?').bind(await hash('rare', c)).first() : null;
const unique = e => /UNIQUE/i.test(String(e?.message));

async function me(req, env) {
  const key = (req.headers.get('authorization') || '').replace(/^Bearer /, '');
  return SECRET.test(key) ? env.DB.prepare('SELECT p.* FROM keys k JOIN people p ON p.no = k.no WHERE k.key = ?').bind(await hash('key', key)).first() : null;
}

const API = {
  /// Is it free, and how many friends does it take?
  async 'GET name'(req, env, name) {
    if (!good(name)) return no('name');
    const old = TAKEN.has(name) || await env.DB.prepare('SELECT 1 FROM people WHERE name = ?').bind(name).first();
    if (!old) return json({ free: true });
    const ideas = near(name), gone = ideas.length ? (await env.DB.prepare(`SELECT name FROM people WHERE name IN (${ideas.map(() => '?')})`).bind(...ideas).all()).results.map(p => p.name) : [];
    return json({ free: false, ideas: ideas.filter(n => !gone.includes(n)).slice(0, 3) });
  },
  /// One field for both: the name of a friend, or a rare code. This says which it is.
  async 'POST enter'(req, env) {
    const b = await req.json().catch(() => ({})), word = String(b.word ?? '').trim(), c = await rare(env, typed(word)), name = word.toLowerCase().replace(/^@/, '');
    if (c) return c.used == null ? json(c.boss ? { rare: true, name: OWNER } : { rare: true }) : no('used', 409);
    if (good(name) && await env.DB.prepare('SELECT 1 FROM people WHERE name = ?').bind(name).first()) return json({ friend: name });
    return no(/-/.test(word) ? 'rare' : 'by', 404);
  },
  async 'GET me'(req, env) { const p = await me(req, env); return p ? json(tell(p)) : no('key', 401) },
  /// A new name, made on a computer that has none.
  async 'POST me'(req, env) {
    const b = await req.json().catch(() => ({})), name = String(b.name ?? '').toLowerCase(), code = typed(b.code), by = String(b.by ?? '').trim().toLowerCase().replace(/^@/, ''), ticket = typed(b.rare);
    if (!good(name)) return no('name');
    if (!SECRET.test(b.key) || !CODE.test(code) || !SECRET.test(b.computer)) return no('broken');
    const c = ticket ? await rare(env, ticket) : null;
    if (ticket && !c) return no('rare', 404);
    if (c?.used != null) return no('used', 409);
    if (held(name, c)) return no('taken', 409);
    if (needs(name) && !c) return no('short', 403);
    if (by && !(good(by) && await env.DB.prepare('SELECT 1 FROM people WHERE name = ?').bind(by).first())) return no('by', 404);
    const key = await hash('key', b.key), computer = await mark(env, b.computer);
    if (await env.DB.prepare('SELECT 1 FROM keys WHERE key = ?').bind(key).first()) return no('have', 409);
    const seen = !!await env.DB.prepare('SELECT 1 FROM computers WHERE id = ?').bind(computer).first();
    // All of it happens, or none of it. Two who want the same name at the same time: the second is told it is taken.
    const all = [
      env.DB.prepare('INSERT INTO people (no, name, code, joined, rare, boss) VALUES (?, ?, ?, ?, ?, ?)').bind(c?.boss ? 1 : null, name, await hash('code', code), month(), c ? 1 : 0, c?.boss ? 1 : 0),
      env.DB.prepare('INSERT INTO keys (key, no, at) SELECT ?, no, ? FROM people WHERE name = ?').bind(key, Math.floor(Date.now() / 1000), name),
    ];
    // Someone else may have used the code a moment ago. Then the first line here runs into the code that is there already, and nothing of all this happens.
    if (c) all.push(env.DB.prepare('INSERT INTO codes (code, start, made, boss, used) SELECT code, start, made, boss, (SELECT no FROM people WHERE name = ?1) FROM codes WHERE code = ?2 AND used IS NOT NULL').bind(name, c.code), env.DB.prepare('UPDATE codes SET used = (SELECT no FROM people WHERE name = ?1) WHERE code = ?2').bind(name, c.code));
    // Without OR IGNORE: when the same computer asks twice at once, only one of them counts.
    if (!seen) all.push(env.DB.prepare('INSERT INTO computers (id) VALUES (?)').bind(computer));
    if (by && !seen) all.push(env.DB.prepare('UPDATE people SET invited = invited + 1 WHERE name = ?').bind(by));
    try { await env.DB.batch(all) } catch (e) { if (unique(e)) return no(/codes\./.test(e.message) ? 'used' : 'taken', 409); throw e }
    return json({ ...tell(await env.DB.prepare('SELECT * FROM people WHERE name = ?').bind(name).first()), counted: !!by && !seen });
  },
  /// Another name instead. The old one is free at once.
  async 'POST me/name'(req, env) {
    const p = await me(req, env), b = await req.json().catch(() => ({})), name = String(b.name ?? '').toLowerCase();
    if (!p) return no('key', 401);
    if (!good(name)) return no('name');
    if (held(name, p)) return no('taken', 409);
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
    if (p.rare) return no('have', 409);
    if (c.used != null || !(await env.DB.prepare('UPDATE codes SET used = ? WHERE code = ? AND used IS NULL').bind(p.no, c.code).run()).meta.changes) return no('used', 409);
    await env.DB.prepare('UPDATE people SET rare = 1 WHERE no = ?').bind(p.no).run();
    return json(tell({ ...p, rare: 1 }));
  },
  /// Only for the owner: a new rare code, and which ones were used. Anyone else hears that there is nothing here.
  async 'POST me/codes'(req, env) {
    if (!(await me(req, env))?.boss) return no('nothing here', 404);
    const c = newCode();
    await env.DB.prepare('INSERT INTO codes (code, start, made) VALUES (?, ?, ?)').bind(await hash('rare', c), c.slice(0, 4), Math.floor(Date.now() / 1000)).run();
    return json({ code: c.match(/.{4}/g).join('-') });
  },
  async 'GET me/codes'(req, env) {
    if (!(await me(req, env))?.boss) return no('nothing here', 404);
    return json({ codes: (await env.DB.prepare('SELECT c.start, c.made, c.used, p.name FROM codes c LEFT JOIN people p ON p.no = c.used WHERE c.boss = 0 ORDER BY c.made DESC, c.rowid DESC LIMIT 200').all()).results });
  },
  /// The recovery code brings your name to this computer. The others keep it too.
  async 'POST me/recover'(req, env) {
    const b = await req.json().catch(() => ({})), code = typed(b.code);
    if (!CODE.test(code) || !SECRET.test(b.key)) return no('code', 404);
    const p = await env.DB.prepare('SELECT * FROM people WHERE code = ?').bind(await hash('code', code)).first();
    if (!p) return no('code', 404);
    await env.DB.batch([
      env.DB.prepare('INSERT OR REPLACE INTO keys (key, no, at) VALUES (?, ?, ?)').bind(await hash('key', b.key), p.no, Math.floor(Date.now() / 1000)),
      // Ten computers are plenty. The oldest makes room.
      env.DB.prepare('DELETE FROM keys WHERE no = ?1 AND key NOT IN (SELECT key FROM keys WHERE no = ?1 ORDER BY at DESC, rowid DESC LIMIT 10)').bind(p.no),
    ]);
    return json(tell(p));
  },
  /// Everything about you is gone, and your name is free.
  async 'DELETE me'(req, env) {
    const p = await me(req, env);
    if (!p) return no('key', 401);
    // A code that was used stays used, but no longer says by whom.
    await env.DB.batch([env.DB.prepare('UPDATE codes SET used = 0 WHERE used = ?').bind(p.no), env.DB.prepare('DELETE FROM keys WHERE no = ?').bind(p.no), env.DB.prepare('DELETE FROM people WHERE no = ?').bind(p.no)]);
    return json({ gone: true });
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

const words = m => new Date(m + '-15T12:00:00Z').toLocaleDateString('en', { month: 'long', year: 'numeric', timeZone: 'UTC' });
/// Someone's page, which is also their invite. A name is only letters, digits and _, so it needs no escaping.
export function page(p) {
  const friends = p.invited === 0 ? 'No friends invited yet' : p.invited === 1 ? '1 friend invited' : `${p.invited.toLocaleString('en')} friends invited`;
  return `<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>@${p.name} on Aphelion</title>
<meta name=description content="@${p.name} uses Aphelion, a private and fast browser. Join with this invite."><meta property=og:title content="@${p.name} on Aphelion"><meta property=og:description content="No. ${p.no}. Join with this invite."><meta name=robots content=noindex>
<link rel=icon href=/favicon.svg><style>@font-face{font-family:Inter;src:url(/font/inter.woff2);font-weight:100 900}*{box-sizing:border-box;margin:0}:root{color-scheme:dark}
body{min-height:100vh;min-height:100svh;display:flex;flex-direction:column;align-items:center;justify-content:center;padding:32px 24px 9vh;text-align:center;background:#08090a;color:#f7f8f8;font:15px/1.6 Inter,-apple-system,"Segoe UI",system-ui,sans-serif;-webkit-font-smoothing:antialiased}
h1{font-size:clamp(44px,11vw,104px);font-weight:590;letter-spacing:-.04em;line-height:1.05;overflow-wrap:anywhere}.rare{color:#f6d084;position:relative}.dusty{color:#0000}#dust{position:fixed;left:0;top:0;pointer-events:none}.no{color:#8a8f98;font-size:17px;font-variant-numeric:tabular-nums}.is{color:#d0d6e0;margin-top:14px}
.do{display:flex;flex-wrap:wrap;justify-content:center;gap:10px;margin-top:40px}a{color:inherit;text-decoration:none}.do a{height:44px;padding:0 22px;border-radius:22px;display:flex;align-items:center;font-weight:510;background:#1e1f22;transition:background .12s}.do a:hover{background:#2a2b2f}.do .first{background:#e5e5e6;color:#08090a}.do .first:hover{background:#fff}.how{color:#8a8f98;max-width:400px;margin-top:22px;text-wrap:balance}a:focus-visible{outline:2px solid #3b8cff;outline-offset:3px}</style>
<p class=no>No. ${p.no.toLocaleString('en')}</p><h1${p.rare ? ' class=rare' : ''}>@${p.name}</h1><p class=is>${p.rare ? 'Rare. ' : ''}${friends}. Joined in ${words(p.joined)}.</p>
<div class=do><a class=first href=/download>Get Aphelion</a><a href="aphelion-invite:${p.name}">I have Aphelion</a></div><p class=how>Aphelion is a private and fast browser. Type @${p.name} when it asks if you were invited.</p>${p.rare ? '<script src="/js/words.js?v=gold" defer></script><script src="/js/rare.js?v=1" defer></script>' : ''}</html>`;
}
const PAGE = { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'public, max-age=60', 'x-content-type-options': 'nosniff', 'referrer-policy': 'no-referrer', 'strict-transport-security': 'max-age=31536000; includeSubDomains',
  'content-security-policy': "default-src 'none'; script-src 'self'; style-src 'unsafe-inline'; img-src 'self'; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'" };

/// The website asks here for an address it has no page for. That can only be a name. On its front page you can also look whether one is free.
async function person(req, env, url) {
  const ask = /^\/free\/([a-z0-9_]{1,20})$/.exec(url.pathname)?.[1];
  if (ask) return req.method !== 'GET' ? no('nothing here', 404) : await flood(req, env.READS) ? no('slow', 429) : API['GET name'](req, env, ask);
  const name = /^\/@?([A-Za-z0-9_]{1,20})\/?$/.exec(url.pathname)?.[1].toLowerCase();
  const p = name && good(name) && ['GET', 'HEAD'].includes(req.method) && await env.DB.prepare('SELECT * FROM people WHERE name = ?').bind(name).first();
  return p ? new Response(req.method === 'HEAD' ? null : page(p), { headers: PAGE }) : new Response(null, { status: 404, headers: HEAD });
}

// Nobody needs more than this. Cloudflare counts for a minute and forgets.
const flood = async (req, slow) => slow && !(await slow.limit({ key: req.headers.get('cf-connecting-ip') || '' })).success;

export default {
  async fetch(req, env, ctx) {
    const url = new URL(req.url);
    if (url.hostname !== env.API_HOST) return person(req, env, url).catch(() => new Response(null, { status: 503, headers: HEAD }));
    const path = url.pathname.slice(1).split('/'), [a, b] = path;
    const what = `${req.method} ${a}`, whole = `${what}/${b}`, f = API[whole] || (b === undefined) === (a === 'me' || a === 'enter') && API[what];
    if (!f || path.length > 2) return no('nothing here', 404);
    if (await flood(req, req.method === 'GET' ? env.READS : env.WRITES)) return no('slow', 429);
    if (+req.headers.get('content-length') > 2000) return no('broken', 413);
    try { return await f(req, env, b ?? '', ctx) } catch { return no('server', 500) }
  },
};
