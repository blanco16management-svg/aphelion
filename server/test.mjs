// node --test server/test.mjs   The server against a database in memory. `node server/test.mjs serve 8933` runs it for the app's tests.
import { DatabaseSync } from 'node:sqlite';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { test } from 'node:test';
import assert from 'node:assert/strict';
import worker, { good, needs, typed, page } from './worker.js';

function database() {
  const db = new DatabaseSync(':memory:'); db.exec('PRAGMA foreign_keys = ON'); db.exec(readFileSync(new URL('./schema.sql', import.meta.url), 'utf8'));
  const st = (sql, args = []) => ({ bind: (...a) => st(sql, a), first: async () => db.prepare(sql).get(...args) ?? null, run: async () => db.prepare(sql).run(...args), go: () => db.prepare(sql).run(...args) });
  return { raw: db, prepare: s => st(s), async batch(l) { db.exec('BEGIN'); try { const r = l.map(s => s.go()); db.exec('COMMIT'); return r } catch (e) { db.exec('ROLLBACK'); throw e } } };
}
const make = () => ({ DB: database(), API_HOST: 'api.test', PEPPER: 'pepper', AGENT: 'test' }), ctx = { waitUntil() {}, passThroughOnException() {} };
const id = n => String(n).padStart(64, '0'), code = n => String(n).padStart(20, '0');
const call = async (env, method, path, body, key) => { const r = await worker.fetch(new Request('https://api.test/' + path, { method, body: body && JSON.stringify(body), headers: key ? { authorization: 'Bearer ' + key } : {} }), env, ctx); return [r.status, await r.json()] };
const join = (env, name, n, more = {}) => call(env, 'POST', 'me', { name, key: id(n), code: code(n), computer: id(1000 + n), ...more });

if (process.argv[2] === 'serve') {
  const env = make(); env.API_HOST = '127.0.0.1'; const now = Math.floor(Date.now() / 3600e3) * 3600;
  createServer(async (q, a) => {
    let b = ''; for await (const c of q) b += c;
    if (q.url.startsWith('/weather/')) return a.setHeader('content-type', 'application/json').end(JSON.stringify({ hours: Array.from({ length: 60 }, (_, i) => [now + i * 3600, i % 9, ['partlycloudy_day', 'rain', 'lightsnow'][i % 3]]) }));
    const r = await worker.fetch(new Request('http://127.0.0.1' + q.url, { method: q.method, headers: q.headers.authorization ? { authorization: q.headers.authorization } : {}, body: ['GET', 'HEAD'].includes(q.method) ? undefined : b }), env, ctx);
    console.log(q.method, q.url, r.status); a.writeHead(r.status, { 'content-type': 'application/json' }).end(await r.text());
  }).listen(+process.argv[3], '127.0.0.1');
} else {
  test('names', () => {
    for (const n of ['lowe', 'a_b', 'x1', '42', 'a'.repeat(20)]) assert.ok(good(n), n);
    for (const n of ['', 'a', '_ab', 'ab_', 'a__b', 'Lowe', 'å12', 'a b', 'a-b', 'a'.repeat(21), '../x', '<b>']) assert.ok(!good(n), n);
    assert.deepEqual(['ab', 'abc', 'abcd'].map(needs), [5, 1, 0]);
    assert.equal(typed('oil0-abcd'), '0110ABCD');
  });
  test('a name is made once, and numbers count up', async () => {
    const e = make();
    assert.deepEqual(await join(e, 'Lowe', 1), [200, { no: 1, name: 'lowe', invited: 0, joined: new Date().toISOString().slice(0, 7), counted: false }]);
    assert.deepEqual(await join(e, 'lowe', 2), [409, { error: 'taken' }]);
    assert.deepEqual(await join(e, 'other', 1), [409, { error: 'have' }]);
    assert.equal((await join(e, 'maja', 3))[1].no, 2);
    assert.deepEqual(await join(e, 'admin', 4), [409, { error: 'taken' }]);
    assert.deepEqual(await call(e, 'GET', 'name/lowe'), [200, { free: false, needs: 0 }]);
    assert.deepEqual(await call(e, 'GET', 'name/ab'), [200, { free: true, needs: 5 }]);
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
    assert.equal((await join(e, 'lowe', 70))[1].no, 2);
  });
  test('nothing kept says who you are', async () => {
    const e = make(); await join(e, 'lowe', 1); await join(e, 'friend', 2, { by: 'lowe' });
    const all = JSON.stringify(['people', 'keys', 'computers'].map(t => e.DB.raw.prepare(`SELECT * FROM ${t}`).all()));
    for (const s of [id(1), code(1), id(1001), id(1002)]) assert.ok(!all.includes(s));
    assert.deepEqual(Object.keys(e.DB.raw.prepare('SELECT * FROM people').get()), ['no', 'name', 'code', 'invited', 'joined']);
  });
  test('wrong things are turned away', async () => {
    const e = make();
    assert.equal((await call(e, 'POST', 'me', { name: 'lowe' }))[0], 400);
    assert.equal((await call(e, 'POST', 'me', { name: { a: 1 }, key: [], code: {}, computer: 5 }))[0], 400);
    for (const p of ['', 'me/x', 'name', 'name/a/b', 'constructor', 'weather']) assert.equal((await call(e, 'GET', p))[0], 404, p);
    assert.equal((await call(e, 'GET', 'weather/1,2'))[0], 400);
    assert.equal((await call({ ...e, WRITES: { limit: async () => ({ success: false }) } }, 'POST', 'me', {}))[0], 429);
  });
  test('the website comes first, then the names', async () => {
    const e = make(); await join(e, 'lowe', 1); await join(e, 'help', 2).catch(() => {});
    const real = globalThis.fetch; globalThis.fetch = async r => { const p = new URL(r.url).pathname; return ['/', '/help', '/download'].includes(p) ? new Response('the site') : new Response('not found', { status: 404 }) };
    const get = async (p, method = 'GET') => { const r = await worker.fetch(new Request('https://aphelion.test' + p, { method }), e, ctx); return [r.status, await r.text()] };
    try {
      assert.deepEqual(await get('/'), [200, 'the site']); assert.deepEqual(await get('/help'), [200, 'the site']);
      for (const p of ['/lowe', '/Lowe', '/@lowe', '/lowe/']) assert.match((await get(p))[1], /<h1>lowe<\/h1>/);
      for (const p of ['/maja', '/lowe/x', '/a.b', '/js/site.js']) assert.deepEqual(await get(p), [404, 'not found'], p);
      // When the database is down, the website still is what it was.
      const down = { ...e, DB: { prepare: () => ({ bind: () => ({ first: async () => { throw new Error('down') } }) }) } };
      assert.equal((await worker.fetch(new Request('https://aphelion.test/lowe'), down, ctx)).status, 404);
    } finally { globalThis.fetch = real }
  });
  test('the page says what is so', () => {
    assert.match(page({ no: 1234, name: 'ab', invited: 1, joined: '2026-12' }), /No\. 1,234.*1 friend invited\. Joined in December 2026/s);
    assert.match(page({ no: 1, name: 'ab', invited: 0, joined: '2026-12' }), /No friends invited yet/);
  });
}
