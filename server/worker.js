// Aphelion's server: usernames, invites, everyone's public page, and the weather on its way through.
// What it keeps is in schema.sql. It writes no logs of its own.

/// A name of 3 characters takes one invited friend, one of 2 takes five.
export const needs = name => ({ 2: 5, 3: 1 })[name.length] ?? 0;
/// Letters, digits and _ in between, all lower case.
export const good = name => /^[a-z0-9](?:[a-z0-9_]{0,18}[a-z0-9])$/.test(name) && !/__/.test(name);
// Names that could pass for Aphelion itself, or that the website may want one day.
const TAKEN = new Set(`aphelion aphelionbrowser hush admin administrator root system support help helpdesk contact about privacy terms legal security safety press news blog docs
download downloads get install update updates release releases changelog store shop buy pro one plus pay billing api app apps www mail email web site status login logout signin signup
register account accounts settings profile user users name names me you invite invites official team staff mod moderator owner founder mac macos windows iphone ios android linux
browser font fonts img image images js css static assets public null undefined true false test index home en sv de fr es`.split(/\s+/));

const HEAD = { 'cache-control': 'no-store', 'x-content-type-options': 'nosniff', 'referrer-policy': 'no-referrer' };
const json = (o, status = 200, more = {}) => new Response(JSON.stringify(o), { status, headers: { ...HEAD, 'content-type': 'application/json', ...more } });
const no = (why, status = 400) => json({ error: why }, status);
const hex = b => [...new Uint8Array(b)].map(x => x.toString(16).padStart(2, '0')).join('');
const hash = async (what, s) => hex(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(`aphelion ${what} ${s}`)));
/// The computer's own hash goes through a secret only the server has, so the list says nothing to anyone else.
const mark = async (env, s) => hex(await crypto.subtle.sign('HMAC', await crypto.subtle.importKey('raw', new TextEncoder().encode(env.PEPPER), { name: 'HMAC', hash: 'SHA-256' }, false, ['sign']), new TextEncoder().encode(s)));
const SECRET = /^[0-9a-f]{64}$/, CODE = /^[0-9A-HJKMNP-TV-Z]{20}$/, month = () => new Date().toISOString().slice(0, 7);
/// 0, O and 1, I, L are the same when you type a code by hand.
export const typed = c => String(c ?? '').toUpperCase().replace(/[^0-9A-Z]/g, '').replace(/O/g, '0').replace(/[IL]/g, '1');
const tell = p => ({ no: p.no, name: p.name, invited: p.invited, joined: p.joined });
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
    return json({ free: !old, needs: needs(name) });
  },
  async 'GET me'(req, env) { const p = await me(req, env); return p ? json(tell(p)) : no('key', 401) },
  /// A new name, made on a computer that has none.
  async 'POST me'(req, env) {
    const b = await req.json().catch(() => ({})), name = String(b.name ?? '').toLowerCase(), code = typed(b.code), by = String(b.by ?? '').trim().toLowerCase().replace(/^@/, '');
    if (!good(name)) return no('name');
    if (!SECRET.test(b.key) || !CODE.test(code) || !SECRET.test(b.computer)) return no('broken');
    if (needs(name)) return no('short', 403);
    if (TAKEN.has(name)) return no('taken', 409);
    if (by && !(good(by) && await env.DB.prepare('SELECT 1 FROM people WHERE name = ?').bind(by).first())) return no('by', 404);
    const key = await hash('key', b.key), computer = await mark(env, b.computer);
    if (await env.DB.prepare('SELECT 1 FROM keys WHERE key = ?').bind(key).first()) return no('have', 409);
    const seen = !!await env.DB.prepare('SELECT 1 FROM computers WHERE id = ?').bind(computer).first();
    // All of it happens, or none of it. Two who want the same name at the same time: the second is told it is taken.
    const all = [
      env.DB.prepare('INSERT INTO people (name, code, joined) VALUES (?, ?, ?)').bind(name, await hash('code', code), month()),
      env.DB.prepare('INSERT INTO keys (key, no, at) SELECT ?, no, ? FROM people WHERE name = ?').bind(key, Math.floor(Date.now() / 1000), name),
    ];
    // Without OR IGNORE: when the same computer asks twice at once, only one of them counts.
    if (!seen) all.push(env.DB.prepare('INSERT INTO computers (id) VALUES (?)').bind(computer));
    if (by && !seen) all.push(env.DB.prepare('UPDATE people SET invited = invited + 1 WHERE name = ?').bind(by));
    try { await env.DB.batch(all) } catch (e) { if (unique(e)) return no('taken', 409); throw e }
    return json({ ...tell(await env.DB.prepare('SELECT * FROM people WHERE name = ?').bind(name).first()), counted: !!by && !seen });
  },
  /// Another name instead. The old one is free at once.
  async 'POST me/name'(req, env) {
    const p = await me(req, env), b = await req.json().catch(() => ({})), name = String(b.name ?? '').toLowerCase();
    if (!p) return no('key', 401);
    if (!good(name)) return no('name');
    if (p.invited < needs(name)) return no('short', 403);
    if (TAKEN.has(name)) return no('taken', 409);
    try { await env.DB.prepare('UPDATE people SET name = ? WHERE no = ?').bind(name, p.no).run() } catch (e) { if (unique(e)) return no('taken', 409); throw e }
    return json(tell({ ...p, name }));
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
    await env.DB.batch([env.DB.prepare('DELETE FROM keys WHERE no = ?').bind(p.no), env.DB.prepare('DELETE FROM people WHERE no = ?').bind(p.no)]);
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
  return `<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content="width=device-width,initial-scale=1"><title>${p.name} on Aphelion</title>
<meta name=description content="${p.name} uses Aphelion, a private and fast browser. Join with this invite."><meta property=og:title content="${p.name} on Aphelion"><meta property=og:description content="No. ${p.no}. Join with this invite."><meta name=robots content=noindex>
<link rel=icon href=/favicon.svg><style>@font-face{font-family:Inter;src:url(/font/inter.woff2);font-weight:100 900}*{box-sizing:border-box;margin:0}:root{color-scheme:dark}
body{min-height:100vh;min-height:100svh;display:flex;flex-direction:column;align-items:center;justify-content:center;padding:32px 24px 9vh;text-align:center;background:#08090a;color:#f7f8f8;font:15px/1.6 Inter,-apple-system,"Segoe UI",system-ui,sans-serif;-webkit-font-smoothing:antialiased}
h1{font-size:clamp(44px,11vw,104px);font-weight:590;letter-spacing:-.04em;line-height:1.05;overflow-wrap:anywhere}.no{color:#8a8f98;font-size:17px;font-variant-numeric:tabular-nums}.is{color:#d0d6e0;margin-top:14px}
.do{display:flex;flex-wrap:wrap;justify-content:center;gap:10px;margin-top:40px}a{color:inherit;text-decoration:none}.do a{height:44px;padding:0 22px;border-radius:22px;display:flex;align-items:center;font-weight:510;background:#1e1f22;transition:background .12s}.do a:hover{background:#2a2b2f}.do .first{background:#e5e5e6;color:#08090a}.do .first:hover{background:#fff}.how{color:#8a8f98;max-width:400px;margin-top:22px;text-wrap:balance}a:focus-visible{outline:2px solid #3b8cff;outline-offset:3px}</style>
<p class=no>No. ${p.no.toLocaleString('en')}</p><h1>${p.name}</h1><p class=is>${friends}. Joined in ${words(p.joined)}.</p>
<div class=do><a class=first href=/download>Get Aphelion</a><a href="aphelion-invite:${p.name}">I have Aphelion</a></div><p class=how>Aphelion is a private and fast browser. Type “${p.name}” when it asks who invited you.</p></html>`;
}
const PAGE = { 'content-type': 'text/html; charset=utf-8', 'cache-control': 'public, max-age=60', 'x-content-type-options': 'nosniff', 'referrer-policy': 'no-referrer', 'strict-transport-security': 'max-age=31536000; includeSubDomains',
  'content-security-policy': "default-src 'none'; style-src 'unsafe-inline'; img-src 'self'; font-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'" };

async function site(req, env, url) {
  // The website comes first. Only an address it doesn't have can be a name.
  const there = await fetch(req);
  const name = /^\/@?([A-Za-z0-9_]{2,20})\/?$/.exec(url.pathname)?.[1].toLowerCase();
  if (there.status !== 404 || !name || !good(name) || !['GET', 'HEAD'].includes(req.method)) return there;
  const p = await env.DB.prepare('SELECT * FROM people WHERE name = ?').bind(name).first().catch(() => null);
  return p ? new Response(req.method === 'HEAD' ? null : page(p), { headers: PAGE }) : there;
}

export default {
  async fetch(req, env, ctx) {
    const url = new URL(req.url);
    if (url.hostname !== env.API_HOST) { ctx.passThroughOnException(); return site(req, env, url) }
    const path = url.pathname.slice(1).split('/'), [a, b] = path;
    const what = `${req.method} ${a}`, whole = `${what}/${b}`, f = API[whole] || (b === undefined) === (a === 'me') && API[what];
    if (!f || path.length > 2) return no('nothing here', 404);
    // Nobody needs more than this. Cloudflare counts for a minute and forgets.
    const slow = req.method === 'GET' ? env.READS : env.WRITES;
    if (slow && !(await slow.limit({ key: req.headers.get('cf-connecting-ip') || '' })).success) return no('slow', 429);
    if (+req.headers.get('content-length') > 2000) return no('broken', 413);
    try { return await f(req, env, b ?? '', ctx) } catch { return no('server', 500) }
  },
};
