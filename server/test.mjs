// node server/test.mjs share   Takes the pictures and badges over from the app, after they changed there.
// node --test server/test.mjs   The server against a database in memory. `node server/test.mjs serve 8933` runs it for the app's tests.
import { DatabaseSync } from 'node:sqlite';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import worker, { good, needs, typed, page } from './worker.js';
import { rude } from './words.js';

function database() {
  const db = new DatabaseSync(':memory:'); db.exec('PRAGMA foreign_keys = ON'); db.exec(readFileSync(new URL('./schema.sql', import.meta.url), 'utf8'));
  const st = (sql, args = []) => ({ bind: (...a) => st(sql, a), first: async () => db.prepare(sql).get(...args) ?? null, all: async () => ({ results: db.prepare(sql).all(...args) }), run: async () => ({ meta: { changes: db.prepare(sql).run(...args).changes } }), go: () => ({ meta: { changes: db.prepare(sql).run(...args).changes } }) });
  return { raw: db, prepare: s => st(s), async batch(l) { db.exec('BEGIN'); try { const r = l.map(s => s.go()); db.exec('COMMIT'); return r } catch (e) { db.exec('ROLLBACK'); throw e } } };
}
const make = () => ({ DB: database(), API_HOST: 'api.test', PEPPER: 'pepper', AGENT: 'test' }), ctx = { waitUntil() {}, passThroughOnException() {} };
const id = n => String(n).padStart(64, '0'), code = n => String(n).padStart(20, '0');
const call = async (env, method, path, body, key) => { const r = await worker.fetch(new Request('https://api.test/' + path, { method, body: body && JSON.stringify(body), headers: key ? { authorization: 'Bearer ' + key } : {} }), env, ctx); return [r.status, await r.json()] };
/// Codes for the tests. The real ones are made at random and never written down.
const RARE = '7777-7777-7777-7777', RARE2 = '8888-8888-8888-8888', OWN = '0000-0000-0000-0000';
const put = async (env, c, boss = 0) => env.DB.raw.prepare('INSERT INTO codes (code, start, made, boss) VALUES (?, ?, 1, ?)').run(Buffer.from(await crypto.subtle.digest('SHA-256', new TextEncoder().encode('aphelion rare ' + c.replaceAll('-', '')))).toString('hex'), c.slice(0, 4), boss);
const join = (env, name, n, more = {}) => call(env, 'POST', 'me', { name, key: id(n), code: code(n), computer: id(1000 + n), ...more });

/// The app's own file, as something the server can import.
const photos = new URL('../src/pages/portraits/', import.meta.url);
const gallery = () => Object.fromEntries(readdirSync(photos).sort().filter(f => /^[a-z]+\.webp$/.test(f)).map(f =>
  [f.slice(0,-5), 'data:image/webp;base64,' + readFileSync(new URL(f, photos)).toString('base64')]));
const APP = new URL('../src/pages/faces.js', import.meta.url), OURS = new URL('./faces.js', import.meta.url), shared = () => '// Made by `node server/test.mjs share` from src/pages/faces.js. Change it there.\n' + readFileSync(APP, 'utf8').replace('/*PORTRAITS*/{}', JSON.stringify(gallery(), null, 2)) + 'export { FACES, BADGES, face, starsOf, pictureOf, badgesOf, mayWear };\n';

if (process.argv[2] === 'share') writeFileSync(OURS, shared());
else if (process.argv[2] === 'serve') {
  const env = make(); await put(env, RARE); await put(env, RARE2); await put(env, OWN, 1); await join(env, 'nova', 900); env.API_HOST = '127.0.0.1'; const now = Math.floor(Date.now() / 3600e3) * 3600;
  createServer(async (q, a) => {
    let b = ''; for await (const c of q) b += c;
    if (q.url.startsWith('/weather/')) return a.setHeader('content-type', 'application/json').end(JSON.stringify({ hours: Array.from({ length: 60 }, (_, i) => [now + i * 3600, i % 9, ['partlycloudy_day', 'rain', 'lightsnow'][i % 3]]) }));
    const r = await worker.fetch(new Request('http://127.0.0.1' + q.url, { method: q.method, headers: q.headers.authorization ? { authorization: q.headers.authorization } : {}, body: ['GET', 'HEAD'].includes(q.method) ? undefined : b }), env, ctx);
    console.log(q.method, q.url, r.status); a.writeHead(r.status, { 'content-type': 'application/json' }).end(await r.text());
  }).listen(+process.argv[3], '127.0.0.1');
} else {
  test('names', () => {
    for (const n of ['lowe', 'a_b', 'x1', '42', 'a', '7', 'a'.repeat(20)]) assert.ok(good(n), n);
    for (const n of ['', '_', '_ab', 'ab_', 'a__b', 'Lowe', 'å12', 'a b', 'a-b', 'a'.repeat(21), '../x', '<b>']) assert.ok(!good(n), n);
    assert.deepEqual(['a', 'ab', 'abc', 'abcd'].map(needs), [Infinity, 5, 1, 0]);
    assert.equal(typed('oil0-abcd'), '0110ABCD');
  });
  test('a name is made once, and numbers count up', async () => {
    const e = make();
    assert.deepEqual(await join(e, 'Lowe', 1), [200, { no: 2, name: 'lowe', invited: 0, joined: new Date().toISOString().slice(0, 7), counted: false }]);
    assert.deepEqual(await join(e, 'lowe', 2), [409, { error: 'taken' }]);
    assert.deepEqual(await join(e, 'other', 1), [409, { error: 'have' }]);
    assert.equal((await join(e, 'maja', 3))[1].no, 3);
    for (const n of ['admin', 'bro']) assert.deepEqual(await join(e, n, 4), [409, { error: 'taken' }]);
    assert.deepEqual(await call(e, 'GET', 'name/ab'), [200, { free: true }]);
    assert.equal((await call(e, 'GET', 'me', null, id(1)))[1].name, 'lowe');
    assert.equal((await call(e, 'GET', 'me', null, id(9)))[0], 401);
  });
  test('friends unlock short names, one per computer', async () => {
    const e = make(); await join(e, 'lowe', 1);
    assert.deepEqual(await join(e, 'abc', 2), [403, { error: 'short' }]);
    assert.deepEqual(await call(e, 'POST', 'me/name', { name: 'abc' }, id(1)), [403, { error: 'short' }]);
    assert.deepEqual(await join(e, 'friend', 2, { by: 'nobody_here' }), [404, { error: 'by' }]);
    assert.equal((await join(e, 'friend', 2, { by: '@Lowe' }))[1].counted, true);
    // The same computer again, under another name: it is welcome, but counts no more.
    assert.equal((await join(e, 'friend2', 3, { by: 'lowe', computer: id(1002) }))[1].counted, false);
    // Neither does your own computer.
    assert.equal((await join(e, 'friend3', 4, { by: 'lowe', computer: id(1001) }))[1].counted, false);
    assert.equal((await call(e, 'GET', 'me', null, id(1)))[1].invited, 1);
    assert.deepEqual((await call(e, 'POST', 'me/name', { name: 'abc' }, id(1)))[1].name, 'abc');
    assert.equal((await call(e, 'POST', 'me/name', { name: 'ab' }, id(1)))[0], 403);
    // The old name is free at once.
    assert.equal((await join(e, 'lowe', 5))[0], 200);
    for (let i = 0; i < 4; i++) assert.equal((await join(e, 'more' + i, 20 + i, { by: 'abc' }))[1].counted, true);
    assert.equal((await call(e, 'POST', 'me/name', { name: 'ab' }, id(1)))[1].name, 'ab');
  });
  test('a name that is taken comes with three that are free', async () => {
    const e = make(); await join(e, 'nova', 1);
    const [, r] = await call(e, 'GET', 'name/nova');
    assert.equal(r.free, false); assert.deepEqual(r.ideas, ['itsnova', 'novahq', 'novaxo']);
    await join(e, 'novahq', 2); assert.deepEqual((await call(e, 'GET', 'name/nova'))[1].ideas, ['itsnova', 'novaxo', 'thenova']);
    for (const n of ['a'.repeat(20), 'a', 'ab']) { await put(e, n === 'a' ? RARE : n === 'ab' ? RARE2 : '9999-9999-9999-9999'); await join(e, n, 30 + n.length, { rare: n === 'a' ? RARE : n === 'ab' ? RARE2 : '9999-9999-9999-9999' }); for (const i of (await call(e, 'GET', 'name/' + n))[1].ideas) assert.ok(good(i) && i.length > 3, i) }
    // Nothing that sounds like Aphelion or its owner.
    for (const n of ['aphelion', 'admin', 'bro']) assert.deepEqual((await call(e, 'GET', 'name/' + n))[1], { free: false, ideas: [] });
  });
  test('a rare code works once, for any length', async () => {
    const e = make(); await put(e, RARE); await put(e, RARE2); await join(e, 'nova', 1);
    const enter = word => call(e, 'POST', 'enter', { word });
    assert.deepEqual(await enter('@Nova'), [200, { friend: 'nova' }]); assert.deepEqual(await enter(' ' + RARE.replaceAll('-', '').toLowerCase()), [200, { rare: true }]);
    assert.deepEqual(await enter('nobody'), [404, { error: 'by' }]); assert.deepEqual(await enter('1234-1234-1234-1234'), [404, { error: 'rare' }]); assert.equal((await call(e, 'POST', 'enter', { word: { a: 1 } }))[0], 404);
    assert.deepEqual(await join(e, 'x', 2), [403, { error: 'short' }]);
    assert.deepEqual(await join(e, 'x', 2, { rare: '1234-1234-1234-1234' }), [404, { error: 'rare' }]);
    // Asking what a code is doesn't use it, and neither does a name that is taken.
    assert.equal((await join(e, 'nova', 2, { rare: RARE }))[1].error, 'taken'); assert.equal((await join(e, 'bro', 2, { rare: RARE }))[1].error, 'taken');
    const [s, x] = await join(e, 'x', 2, { rare: RARE }); assert.equal(s, 200); assert.equal(x.rare, true); assert.equal(x.boss, undefined);
    assert.deepEqual(await enter(RARE), [409, { error: 'used' }]); assert.deepEqual(await join(e, 'y', 3, { rare: RARE }), [409, { error: 'used' }]);
    assert.equal((await call(e, 'POST', 'me/name', { name: 'qq' }, id(2)))[1].name, 'qq');
    // Someone who leaves doesn't make the code new again.
    assert.equal((await call(e, 'DELETE', 'me', null, id(2)))[0], 200); assert.equal((await enter(RARE))[1].error, 'used'); assert.equal(e.DB.raw.prepare('SELECT used FROM codes ORDER BY used DESC').get().used, 0);
    // Someone who already has a name can use one too.
    assert.equal((await call(e, 'POST', 'me/rare', { rare: RARE }, id(1)))[1].error, 'used'); assert.equal((await call(e, 'POST', 'me/rare', { rare: RARE2 }))[0], 401);
    assert.equal((await call(e, 'POST', 'me/rare', { rare: RARE2 }, id(1)))[1].rare, true); assert.equal((await call(e, 'POST', 'me/rare', { rare: RARE2 }, id(1)))[1].rare, true);
    assert.equal((await call(e, 'POST', 'me/name', { name: 'z' }, id(1)))[1].name, 'z');
    assert.match(page({ no: 5, name: 'x', invited: 0, joined: '2026-12', rare: 1 }), /<h1 [^>]*class=rare>@x<\/h1>/);
  });
  test('five at once with the same code: one gets in', async () => {
    const e = make(); await put(e, RARE);
    const r = await Promise.all([1, 2, 3, 4, 5].map(n => join(e, 'abcde'[n - 1], n, { rare: RARE })));
    assert.deepEqual(r.map(x => x[0]).sort(), [200, 409, 409, 409, 409]); assert.ok(r.filter(x => x[0] === 409).every(x => x[1].error === 'used'));
    assert.equal(e.DB.raw.prepare('SELECT count(*) n FROM people').get().n, 1);
  });
  test('the owner is No. 1, and only the owner makes codes', async () => {
    const e = make(); await put(e, OWN, 1); await join(e, 'nova', 1);
    assert.deepEqual((await call(e, 'POST', 'enter', { word: OWN }))[1], { rare: true, name: 'bro' });
    assert.equal((await call(e, 'POST', 'me/rare', { rare: OWN }, id(1)))[0], 404);
    const o = (await join(e, 'bro', 2, { rare: OWN }))[1]; assert.deepEqual([o.no, o.name, o.rare, o.boss], [1, 'bro', true, true]);
    assert.equal((await join(e, 'maja', 3))[1].no, 3);
    for (const m of ['GET', 'POST']) for (const k of [undefined, id(1), id(3)]) assert.deepEqual(await call(e, m, 'me/codes', m === 'POST' ? {} : null, k), [404, { error: 'nothing here' }]);
    const c = (await call(e, 'POST', 'me/codes', {}, id(2)))[1].code; assert.match(c, /^([0-9A-HJKMNP-TV-Z]{4}-){3}[0-9A-HJKMNP-TV-Z]{4}$/);
    assert.equal((await join(e, 'q', 4, { rare: c }))[1].rare, true);
    const l = (await call(e, 'GET', 'me/codes', null, id(2)))[1].codes; assert.equal(l.length, 1); assert.deepEqual([l[0].start, l[0].name], [c.slice(0, 4), 'q']);
    // A code the owner chose. It is typed like the others, and works once.
    const own = (code, k = id(2)) => call(e, 'POST', 'me/codes', { code }, k), first = await own(' wajahat  2027 '); assert.equal(first[1].code, 'WAJAHAT-2027'); assert.match(first[1].id, /^[0-9a-f]{64}$/);
    // Typed again before anyone used it, it is the same code, and shown again.
    assert.deepEqual(await own('Wajahat2o27'), [200, { code: 'WAJAHAT2O27', id: first[1].id, again: true }]); assert.equal((await call(e, 'GET', 'me/codes', null, id(2)))[1].codes.length, 2);
    assert.equal((await own('hello2', id(3)))[0], 404);
    for (const bad of ['short', '-----', 'a b c d e', 'wåjahat2027', '<b>hello</b>', 'x'.repeat(21), 'THANK-YOU-FOR-TESTING', 'a-b-c-d-e-f-g-h-i-j-k-l-m-n', '😀😀😀😀😀😀']) assert.deepEqual(await own(bad), [400, { error: 'own' }], bad);
    // What is somebody's name, or Aphelion's own, stays a name.
    await join(e, 'mr_olli', 7); for (const n of ['MrOlli', 'mr-0111', 'aphelion', 'Support']) assert.deepEqual(await own(n), [409, { error: 'person' }], n);
    assert.deepEqual((await call(e, 'POST', 'enter', { word: '@wajahat2027' }))[1], { error: 'by' }); assert.deepEqual((await call(e, 'POST', 'enter', { word: 'wajahat-2027' }))[1], { rare: true });
    assert.equal((await call(e, 'POST', 'me/rare', { rare: 'wajahat2027' }, id(3)))[1].rare, true); assert.equal((await call(e, 'POST', 'me/name', { name: 'w' }, id(3)))[1].name, 'w');
    assert.equal((await call(e, 'POST', 'me/rare', { rare: 'WAJAHAT-2027' }, id(7)))[1].error, 'used'); assert.deepEqual(await own('WAJAHAT-2027'), [409, { error: 'used' }]);
    // One that nobody has used can be taken back. The owner's own code can't.
    const list = async () => (await call(e, 'GET', 'me/codes', null, id(2)))[1].codes, gone = (i, k = id(2)) => call(e, 'POST', 'me/codes', { gone: i }, k), two = (await own('second-one'))[1];
    assert.deepEqual([(await list())[0].start, (await list())[0].id], ['SECO…', two.id]); assert.equal((await gone(two.id, id(3)))[0], 404); assert.equal((await gone(first[1].id))[1].error, 'used'); assert.deepEqual(await gone(two.id), [200, { gone: true }]); assert.deepEqual(await gone(two.id), [200, { gone: true }]);
    assert.deepEqual((await call(e, 'POST', 'enter', { word: 'second-one' }))[1], { error: 'rare' }); assert.equal((await list()).length, 2); assert.equal((await gone(e.DB.raw.prepare('SELECT code FROM codes WHERE boss = 1').get().code))[1].error, 'used');
    // The owner can leave the name and come back to it. Nobody else gets it meanwhile.
    await call(e, 'POST', 'me/name', { name: 'boss1' }, id(2)); assert.equal((await call(e, 'POST', 'me/name', { name: 'bro' }, id(4)))[1].error, 'taken');
    assert.equal((await call(e, 'POST', 'me/name', { name: 'bro' }, id(2)))[1].name, 'bro');
  });
  test('a lost answer costs nobody a code or a name', async () => {
    const e = make(); await put(e, OWN, 1); await put(e, RARE); await put(e, RARE2); await join(e, 'bro', 1, { rare: OWN });
    // The same request twice, as Aphelion sends it when no answer came.
    const mk = b => call(e, 'POST', 'me/codes', b, id(1)), list = async () => (await call(e, 'GET', 'me/codes', null, id(1)))[1].codes, n = (await list()).length;
    const a = await mk({ code: 'ABCD-EFGH-JKMN-PQRS', random: true }), b = await mk({ code: 'ABCD-EFGH-JKMN-PQRS', random: true });
    assert.equal(a[1].again, undefined); assert.deepEqual(b, [200, { ...a[1], again: true }]); assert.equal((await list()).length, n + 1); assert.equal((await list())[0].start, 'ABCD');
    assert.deepEqual(await mk({ code: OWN }), [409, { error: 'used' }]);
    // A name with a rare code: the second time the app hears that it has it, and asks for it.
    assert.equal((await join(e, 'q', 2, { rare: RARE }))[0], 200); assert.deepEqual(await join(e, 'q', 2, { rare: RARE }), [409, { error: 'have' }]); assert.equal((await call(e, 'GET', 'me', null, id(2)))[1].name, 'q');
    // Using one on a name that is there already.
    await join(e, 'maja', 3); const use = k => call(e, 'POST', 'me/rare', { rare: RARE2 }, id(k)); assert.equal((await use(3))[1].rare, true); assert.equal((await use(3))[0], 200); assert.deepEqual(await use(2), [409, { error: 'have' }]);
    await join(e, 'olle', 4); assert.deepEqual(await use(4), [409, { error: 'used' }]); assert.equal((await call(e, 'GET', 'me', null, id(4)))[1].rare, undefined);
    // Two at once: one code makes one of them rare, and only one.
    await mk({ code: 'one for two' }); await join(e, 'axel', 5); const r = await Promise.all([4, 5].map(k => call(e, 'POST', 'me/rare', { rare: 'one-for-two' }, id(k)))); assert.deepEqual(r.map(x => x[0]).sort(), [200, 409]);
    assert.equal(e.DB.raw.prepare("SELECT sum(rare) n FROM people WHERE name IN ('olle', 'axel')").get().n, 1);
  });
  test('nobody can name themselves like a code that is still waiting', async () => {
    const e = make(); await put(e, OWN, 1); await join(e, 'bro', 1, { rare: OWN }); await call(e, 'POST', 'me/codes', { code: 'gold 2027' }, id(1)); await join(e, 'maja', 2);
    assert.deepEqual(await join(e, 'gold2027', 3), [409, { error: 'taken' }]); assert.deepEqual(await call(e, 'POST', 'me/name', { name: 'go1d_2027' }, id(2)), [409, { error: 'taken' }]);
    // Whoever brings the code can have it as a name too. After that it is only a name.
    assert.equal((await join(e, 'gold2027', 3, { rare: 'GOLD-2027' }))[1].name, 'gold2027'); assert.equal((await call(e, 'POST', 'me/name', { name: 'go1d_2027' }, id(2)))[0], 200);
  });
  test('badges and codes are not stopped by the limit for guessing', async () => {
    const e = make(); await put(e, OWN, 1); await join(e, 'bro', 1, { rare: OWN }); let w = 0, r = 0; e.WRITES = { limit: async () => ({ success: ++w <= 12 }) }; e.READS = { limit: async () => ({ success: ++r <= 120 }) };
    for (let i = 0; i < 40; i++) assert.equal((await call(e, 'POST', 'me/look', { badges: i % 2 ? ['early'] : [] }, id(1)))[0], 200);
    for (let i = 0; i < 20; i++) assert.equal((await call(e, 'POST', 'me/codes', {}, id(1)))[0], 200);
    assert.equal(w, 0); for (let i = 0; i < 12; i++) await call(e, 'POST', 'enter', { word: 'aaaa-' + i }); assert.deepEqual(await call(e, 'POST', 'enter', { word: 'bbbb-1' }), [429, { error: 'slow' }]); assert.deepEqual(await call(e, 'POST', 'me/rare', { rare: RARE }, id(1)), [429, { error: 'slow' }]);
  });
  test('the public page shows a badge at once', async () => {
    const e = make(); await join(e, 'lowe', 1); const see = async () => { const r = await worker.fetch(new Request('https://aphelionbrowser.com/lowe'), e, ctx); return [r.headers.get('cache-control'), (await r.text()).includes('Early member')] };
    assert.deepEqual(await see(), ['no-cache', false]); await call(e, 'POST', 'me/look', { badges: ['early'] }, id(1)); assert.deepEqual(await see(), ['no-cache', true]);
  });
  test('the 29 desktop portraits work on a public profile without fetching external images', async () => {
    const { pictureOf, mayWear } = await import('./faces.js');
    const pictures = Object.entries(gallery());
    assert.equal(pictures.length, 29);
    for (const [face, inline] of pictures) {
      const me = { name: 'nova', no: 2500, invited: 0, face };
      assert.equal(mayWear(me, face), true, face);
      assert.ok(pictureOf(me).includes(inline), face);
    }
  });

  test('a picture and badges, and only your own', async () => {
    assert.equal(readFileSync(OURS, 'utf8'), shared(), 'run: node server/test.mjs share');
    const { pictureOf } = await import('./faces.js');
    const e = make(); await put(e, RARE); await join(e, 'lowe', 1); const look = (b, n = 1) => call(e, 'POST', 'me/look', b, id(n));
    assert.equal((await look({ face: 'moon' }, 9))[0], 401);
    assert.equal((await look({ face: 'moon' }))[1].face, 'moon'); assert.equal((await look({ face: 'stars' }))[1].face, 'stars');
    // One that is gone: its wearer has the stars, and can still change everything else.
    for (const f of ['grump', 'stonks', 'fine']) { const bare = x => pictureOf({ name: 'nova', face: x }).replace(/\b[a-z]\d+[a-z]?\b/g, ''); assert.equal(bare(f), bare('stars')); assert.equal((await look({ face: f }))[0], 200, f) }
    for (const f of ['rocket', 'twins', 'hole', 'constructor', '<b>']) assert.deepEqual(await look({ face: f }), [403, { error: 'face' }], f);
    assert.equal((await look({ face: 'sun' }))[1].face, 'sun');
    // Nothing is shown before it is switched on, and nothing you don't have.
    assert.equal((await call(e, 'GET', 'me', null, id(1)))[1].badges, undefined);
    assert.deepEqual((await look({ badges: ['early', 'inviter', 'rare', 'wrapped', 'x'] }))[1].badges, ['early']);
    await join(e, 'friend', 2, { by: 'lowe' }); assert.equal((await look({ face: 'rocket' }))[1].face, 'rocket');
    let m = (await look({ badges: ['inviter', 'early', 'wrapped'], type: 'Night owl' }))[1]; assert.deepEqual([m.badges, m.type, m.face], [['early', 'inviter', 'wrapped'], 'Night owl', 'rocket']);
    assert.equal((await look({ badges: ['wrapped'], type: '<script>' }))[1].type, 'Night owl');
    // Taking the badge away takes the type from the server too.
    m = (await look({ badges: [] }))[1]; assert.deepEqual([m.badges, m.type], [undefined, undefined]); assert.equal(e.DB.raw.prepare('SELECT type FROM people WHERE no = 2').get().type, '');
    assert.equal((await look({ face: '' }))[1].face, undefined);
    await call(e, 'POST', 'me/rare', { rare: RARE }, id(1)); assert.equal((await look({ face: 'hole', badges: ['rare'] }))[1].face, 'hole');
    // Another name keeps them.
    m = (await call(e, 'POST', 'me/name', { name: 'q' }, id(1)))[1]; assert.deepEqual([m.face, m.badges], ['hole', ['rare']]);
  });
  test('OG is for the first 50 member numbers, and only the server says who that is', async () => {
    const e = make(), on = async n => (await call(e, 'POST', 'me/look', { badges: ['og', 'early'] }, id(n)))[1], seat = n => e.DB.raw.prepare("UPDATE sqlite_sequence SET seq = ? WHERE name = 'people'").run(n - 1);
    seat(49); await join(e, 'nr_49', 1); await join(e, 'nr_50', 2); await join(e, 'nr_51', 3);
    assert.deepEqual([await on(1), await on(2), await on(3)].map(m => [m.no, m.badges]), [[49, ['og', 'early']], [50, ['og', 'early']], [51, ['early']]]);
    // Saying another number, or the badge again and again, changes nothing.
    assert.deepEqual((await call(e, 'POST', 'me/look', { no: 1, boss: true, badges: ['og'] }, id(3)))[1].badges, undefined);
    assert.equal((await join(e, 'nr_one', 4, { no: 1, badges: ['og'] }))[1].no, 52); assert.deepEqual((await on(4)).badges, ['early']);
    // Not even when it stands in the database is it shown to anyone.
    e.DB.raw.prepare("UPDATE people SET badges = 'og,early' WHERE no = 51").run(); const see = async n => (await (await worker.fetch(new Request('https://aphelionbrowser.com/' + n), e, ctx)).text()).includes('One of the first 50');
    assert.deepEqual([await see('nr_50'), await see('nr_51')], [true, false]);
    // Another name keeps it. Whoever deletes theirs takes the number along: nobody moves up.
    assert.deepEqual((await call(e, 'POST', 'me/name', { name: 'renamed' }, id(2)))[1].badges, ['og', 'early']);
    assert.equal((await call(e, 'DELETE', 'me', null, id(2)))[0], 200); assert.equal((await join(e, 'nr_50', 5))[1].no, 53); assert.deepEqual((await on(5)).badges, ['early']);
  });
  test('however many come at once, never more than 50 are OG', async () => {
    const e = make(), all = Array.from({ length: 140 }, (_, i) => i + 1); await put(e, OWN, 1);
    // The owner's number is always 1, also when others were quicker.
    const made = await Promise.all(all.map(n => join(e, 'many_' + n, n, n === 90 ? { rare: OWN } : {}))); assert.ok(made.every(r => r[0] === 200)); assert.equal(new Set(made.map(r => r[1].no)).size, 140);
    const worn = await Promise.all(all.map(n => call(e, 'POST', 'me/look', { badges: ['og'] }, id(n)))), og = worn.map(r => r[1]).filter(m => m.badges?.includes('og')).map(m => m.no).sort((a, b) => a - b);
    assert.deepEqual(og, Array.from({ length: 50 }, (_, i) => i + 1));
  });
  test('the database from before gets the same columns', () => {
    const now = make().DB.raw, old = new DatabaseSync(':memory:'), schema = readFileSync(new URL('./schema.sql', import.meta.url), 'utf8');
    old.exec(schema.replace(/DEFAULT 0,( +-- makes the rare codes[^\n]*\n)[^;]*?\);/, 'DEFAULT 0$1);')); assert.equal(old.prepare('PRAGMA table_info(people)').all().length, 7);
    old.exec(readFileSync(new URL('./two.sql', import.meta.url), 'utf8')); old.exec(readFileSync(new URL('./seen.sql', import.meta.url), 'utf8')); const look = d => d.prepare('PRAGMA table_info(people)').all().map(c => [c.name, c.type, c.notnull, c.dflt_value]);
    assert.deepEqual(look(old), look(now));
  });
  test('two at once: one gets the name, and an invite counts once', async () => {
    const e = make(); await join(e, 'lowe', 1);
    const r = await Promise.all([2, 3, 4, 5].map(n => join(e, 'same', n, { by: 'lowe' })));
    assert.deepEqual(r.map(x => x[0]).sort(), [200, 409, 409, 409]);
    assert.equal((await call(e, 'GET', 'me', null, id(1)))[1].invited, 1);
    assert.equal(e.DB.raw.prepare('SELECT count(*) n FROM keys').get().n, 2);
  });
  test('the code brings it back, and deleting leaves nothing', async () => {
    const e = make(); await join(e, 'lowe', 1, { code: 'ABCDE-FGHJK-MNPQR-0123O' });
    assert.equal((await call(e, 'POST', 'me/recover', { code: code(7), key: id(2) }))[0], 404);
    assert.equal((await call(e, 'POST', 'me/recover', { code: 'abcde fghjk mnpqr 01230', key: id(2) }))[1].name, 'lowe');
    assert.equal((await call(e, 'GET', 'me', null, id(1)))[0], 200); assert.equal((await call(e, 'GET', 'me', null, id(2)))[0], 200);
    for (let i = 0; i < 12; i++) await call(e, 'POST', 'me/recover', { code: 'ABCDEFGHJKMNPQR01230', key: id(50 + i) });
    assert.equal(e.DB.raw.prepare('SELECT count(*) n FROM keys').get().n, 10);
    assert.equal((await call(e, 'DELETE', 'me', null, id(61)))[0], 200);
    assert.deepEqual(['people', 'keys'].map(t => e.DB.raw.prepare(`SELECT count(*) n FROM ${t}`).get().n), [0, 0]);
    // The number isn't given out again.
    assert.equal((await join(e, 'lowe', 70))[1].no, 3);
  });
  test('nothing kept says who you are', async () => {
    const e = make(); await put(e, RARE); await join(e, 'lowe', 1); await join(e, 'friend', 2, { by: 'lowe' }); await join(e, 'x', 3, { rare: RARE });
    const all = JSON.stringify(['people', 'keys', 'computers', 'codes'].map(t => e.DB.raw.prepare(`SELECT * FROM ${t}`).all()));
    for (const s of [id(1), code(1), id(1001), id(1002), RARE, RARE.replaceAll('-', '')]) assert.ok(!all.includes(s));
    assert.deepEqual(Object.keys(e.DB.raw.prepare('SELECT * FROM people').get()), ['no', 'name', 'code', 'invited', 'joined', 'rare', 'boss', 'face', 'badges', 'type', 'seen']);
  });
  test('wrong things are turned away', async () => {
    const e = make();
    assert.equal((await call(e, 'POST', 'me', { name: 'lowe' }))[0], 400);
    assert.equal((await call(e, 'POST', 'me', { name: { a: 1 }, key: [], code: {}, computer: 5 }))[0], 400);
    for (const p of ['', 'me/x', 'name', 'name/a/b', 'constructor', 'weather']) assert.equal((await call(e, 'GET', p))[0], 404, p);
    assert.equal((await call(e, 'GET', 'weather/1,2'))[0], 400);
    assert.equal((await call({ ...e, WRITES: { limit: async () => ({ success: false }) } }, 'POST', 'me', {}))[0], 429);
  });
  test('the website asks for a name it has no page for', async () => {
    const e = make(); await join(e, 'lowe', 1);
    const get = async (p, method = 'GET', env = e) => { const r = await worker.fetch(new Request('https://aphelion.test' + p, { method }), env, ctx); return [r.status, await r.text()] };
    for (const p of ['/lowe', '/Lowe', '/@lowe', '/lowe/']) { const r = await get(p); assert.equal(r[0], 200); assert.match(r[1], /<h1 [^>]*>@lowe<\/h1>/) }
    for (const p of ['/', '/maja', '/lowe/x', '/a.b', '/js/site.js', '/me', '/name/lowe']) assert.deepEqual(await get(p), [404, ''], p);
    assert.equal((await get('/lowe', 'POST'))[0], 404);
    assert.deepEqual(await get('/lowe', 'HEAD'), [200, '']);
    // When the database is down it says so, and the website shows its own page.
    assert.equal((await get('/lowe', 'GET', { ...e, DB: { prepare: () => ({ bind: () => ({ first: async () => { throw new Error('down') } }) }) } }))[0], 503);
  });
  test('the page says what is so', () => {
    assert.match(page({ no: 1234, name: 'ab', invited: 1, joined: '2026-12' }), /No\. 1,234 · 1 friend invited</);
    assert.match(page({ no: 1, name: 'ab', invited: 0, joined: '2026-12' }), /No\. 1</);
  });
}

if (!process.argv[2]) test('the last day is kept, only the last, and nobody else sees it', async () => {
  const env = make(), day = new Intl.DateTimeFormat('sv-SE', { timeZone: 'Europe/Stockholm' }).format(new Date()), seen = () => env.DB.raw.prepare("SELECT seen FROM people WHERE name = 'nova'").get().seen;
  await join(env, 'nova', 1); assert.equal(seen(), day);
  env.DB.raw.exec("UPDATE people SET seen = '2020-01-01'");
  const r = await call(env, 'GET', 'me', null, id(1)); assert.equal(seen(), day); assert.ok(!JSON.stringify(r).includes(day));
});

if (!process.argv[2]) {
  test('an iPhone makes a name without saying anything about itself', async () => {
    const e = make(), r = await call(e, 'POST', 'me', { name: 'maja', key: id(1), code: code(1) });
    assert.deepEqual([r[0], r[1].name, r[1].counted], [200, 'maja', false]);
    assert.equal(e.DB.raw.prepare('SELECT COUNT(*) n FROM computers').get().n, 0);
    assert.equal(e.DB.raw.prepare('SELECT seen FROM people').get().seen, '');
    const ask = await worker.fetch(new Request('https://api.test/me', { headers: { authorization: 'Bearer ' + id(1), dnt: '1' } }), e, ctx);
    assert.equal(ask.status, 200); assert.equal(e.DB.raw.prepare('SELECT seen FROM people').get().seen, '');
    // Without a computer nobody can be the one who invited.
    assert.deepEqual(await call(e, 'POST', 'me', { name: 'other', key: id(2), code: code(2), by: 'maja' }), [400, { error: 'broken' }]);
    assert.equal((await call(e, 'POST', 'me/recover', { code: code(1), key: id(3) }))[1].name, 'maja');
    // One device leaves, and the other keeps the name.
    assert.deepEqual(await call(e, 'POST', 'me/leave', {}, id(1)), [200, { left: true }]);
    assert.equal((await call(e, 'GET', 'me', null, id(1)))[0], 401); assert.equal((await call(e, 'GET', 'me', null, id(3)))[1].name, 'maja');
  });
  test('rude and hateful names', async () => {
    const e = make(); await join(e, 'maja', 1);
    for (const n of ['fuck', 'f_u_c_k', 'fuuuuck', 'n1gger', 'h1tler', '1488', 'kys_now', 'white_power', 'killjews', 'horunge', 'big_tits']) assert.ok(rude(n), n);
    for (const n of ['dominique', 'nazir', 'rakshit', 'asuka', 'cassandra', 'hancock', 'essex', 'therapist', 'scunthorpe', 'pussycat', 'nigeria', '455', 'classic', 'bro', 'nova']) assert.ok(!rude(n), n);
    assert.deepEqual(await call(e, 'GET', 'name/fuckyou'), [200, { free: false, rude: true, ideas: [] }]);
    assert.deepEqual(await join(e, 'fuckyou', 2), [409, { error: 'taken', rude: true }]);
    assert.deepEqual(await call(e, 'POST', 'me/name', { name: 'fuckyou' }, id(1)), [409, { error: 'taken', rude: true }]);
  });
  test('reports, and a name that was taken away', async () => {
    const e = make(); await join(e, 'pretender', 1); await join(e, 'maja', 2);
    assert.deepEqual(await call(e, 'POST', 'report', { name: '@Pretender', why: 'pretend', note: 'It’s me', email: 'Ann@example.com' }), [200, { got: true }]);
    assert.deepEqual(await call(e, 'POST', 'report', { name: 'nobody_here', why: 'rude' }), [404, { error: 'who' }]);
    assert.deepEqual(await call(e, 'POST', 'report', { name: 'maja', why: 'x' }), [400, { error: 'why' }]);
    assert.deepEqual(await call(e, 'POST', 'report', { name: 'maja', why: 'rude', email: 'no' }), [400, { error: 'email' }]);
    assert.deepEqual({ ...e.DB.raw.prepare('SELECT no, name, why, note, email FROM reports').get() }, { no: 2, name: 'pretender', why: 'pretend', note: 'It’s me', email: 'ann@example.com' });
    for (let i = 0; i < 60; i++) await call(e, 'POST', 'report', { name: 'maja', why: 'rude' });
    assert.equal(e.DB.raw.prepare("SELECT COUNT(*) n FROM reports WHERE name = 'maja'").get().n, 50);
    // Deleting the name deletes what was said about it.
    await call(e, 'DELETE', 'me', null, id(2)); assert.equal(e.DB.raw.prepare("SELECT COUNT(*) n FROM reports WHERE name = 'maja'").get().n, 0);
    // What the dashboard does when the owner presses Remove.
    e.DB.raw.exec("INSERT INTO removed SELECT name, 'It pretends to be someone else.', code, 1 FROM people WHERE no = 2; INSERT INTO gone SELECT key, 'pretender', 1 FROM keys WHERE no = 2; DELETE FROM keys WHERE no = 2; DELETE FROM people WHERE no = 2");
    const why = { name: 'pretender', why: 'It pretends to be someone else.' };
    assert.deepEqual(await call(e, 'GET', 'me', null, id(1)), [401, { error: 'key', removed: why }]);
    assert.deepEqual(await call(e, 'POST', 'me/recover', { code: code(1), key: id(5) }), [404, { error: 'code', removed: why }]);
    assert.deepEqual(await join(e, 'pretender', 3), [409, { error: 'taken', rude: true }]);
    assert.equal((await join(e, 'someoneelse', 1))[0], 200);
  });
  test('the page can be reported, and only from the website itself', async () => {
    const e = make(); await join(e, 'maja', 1);
    const send = origin => worker.fetch(new Request('https://aphelionbrowser.com/report', { method: 'POST', headers: { origin }, body: JSON.stringify({ name: 'maja', why: 'rude' }) }), e, ctx);
    assert.equal((await send('https://elsewhere.example')).status, 404); assert.equal((await send('https://aphelionbrowser.com')).status, 200);
    const html = await (await worker.fetch(new Request('https://aphelionbrowser.com/maja'), e, ctx)).text();
    assert.ok(html.includes('href="/report#maja"')); for (const n of ['report', 'rules']) assert.equal((await join(e, n, 7))[1].error, 'taken');
  });
}
