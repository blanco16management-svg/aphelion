// The questions of the offline game: every one of them can be answered, none is there twice, and what you type is understood.
// node --test test/trivia.mjs        node test/trivia.mjs list   shows them all
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import assert from 'node:assert/strict';
const at = n => readFileSync(new URL(`../src/pages/trivia/${n}`, import.meta.url), 'utf8');
const G = new Function(`${at('ask.js')};return{bank,judge,draw,mark,mix,stats,key,saying,TIERS,RAIN}`)();
const asks = ['nature', 'world', 'culture', 'life', 'trendy'].map(n => at(`${n}.txt`)).join('\n'), all = G.bank({ asks, rows: at('tables.txt') }), of = q => { const a = all.find(a => a.q.includes(q)); assert.ok(a, q); return a };
if (process.argv[2] === 'list') { for (const a of all) console.log(a.id, a.kind, '|', a.q, '|', a.of.length, [0, 1, 2, 3, 4, 5].map(t => a.of.filter(o => o.tier === t).length).join('/')); console.log(all.length) }
test('every question is whole', () => {
  assert.equal(new Set(all.map(a => a.id)).size, all.length, 'a number is there twice'); assert.equal(new Set(all.map(a => a.q)).size, all.length, 'a question is there twice');
  for (const a of all) {
    assert.ok(a.of.length >= 5, `${a.q}: ${a.of.length} answers`); assert.ok(a.of.every(o => o.name && o.tier >= 0 && o.tier < 6), a.q);
    assert.ok(a.of.some(o => o.tier < 2) && a.of.some(o => o.tier > 2), `${a.q}: nothing common, or nothing rare`); const far = a.of.filter(o => o.tier === 5).length; assert.ok(far > 0 && far < 4 && far <= a.of.length / 5, `${a.q}: ${far} in a Cosmillion`); assert.ok(a.q.length < 110 && a.fact.length < 190, `${a.q}: too long`); assert.ok(/[.!?”]$/.test(a.fact), a.fact);
    for (const o of a.of) { const j = G.judge(a, o.name); assert.ok(j.hit, `${a.q}: ${o.name} isn't understood`); assert.equal(j.hit.name, o.name, `${a.q}: ${o.name} is there twice, or is another one`) }
    for (const k of a.no.keys()) assert.ok(!a.by.has(k), `${a.q}: ${k} is right and wrong`); for (const k of a.say.keys()) assert.ok(a.by.has(k), `${a.q}: ${k} has something said about it, but isn't an answer`);
    for (const [k, v] of a.act) assert.ok(a.by.has(k) && (/^(shake|flip|spin)$/.test(v) || /^stamp [^a-z]{2,24}$/.test(v) || v.startsWith('rain ') && G.RAIN.includes(v.slice(5))), `${a.q}: ${v} can't happen`);
  }
});
test('the page’s own script can be read, together with the others', () => {
  const page = readFileSync(new URL('../src/pages/offline.html', import.meta.url), 'utf8').replace('/*ASK*/', () => at('ask.js')).replace('/*SKY*/', () => at('sky.js')).replace('%ASKS%', '""').replace('%ROWS%', '""').replace('%GAME%', '{}');
  const scripts = [...page.matchAll(/<script>([^]*?)<\/script>/g)].map(m => m[1]); assert.equal(scripts.length, 3); new Function(scripts.join('\n;\n'));
});
test('lists that have an end have all of it', () => {
  for (const [q, n] of [['88 constellations', 88], ['walked on the Moon', 12], ['prefectures', 47], ['regions of Italy', 20], ['autonomous', 17], ['Swiss cantons', 26], ['counties of Ireland', 32], ['borough of London', 32], ['provinces (landskap)', 25], ['Netherlands', 12], ['28 states of India', 28], ['Brazil’s 26', 26], ['German states', 16], ['Soviet Union', 15], ['European Union', 27], ['member of NATO', 32], ['deadly sins', 10], ['Major Arcana', 22], ['Chinese zodiac', 12], ['NATO alphabet', 26], ['Greek alphabet', 24], ['prime number', 25], ['151 Pokémon', 150], ['NBA', 30], ['NFL', 32], ['Formula 1', 35], ['Summer Olympics', 23], ['Premier League', 51], ['Champions League', 24], ['decathlon', 10], ['SI prefix', 23], ['labours', 12], ['chemical element', 118], ['state of the USA', 50], ['capital of a state', 50], ['country in Africa', 54], ['country in South America', 12], ['country in Oceania', 14], ['without a coast', 45], ['king, queen', 43], ['Arabic', 23], ['Spanish is', 20], ['Portuguese is', 9], ['Mexico’s states', 31]]) assert.equal(of(q).of.length, n, q);
});
test('what you type is understood', () => {
  const hit = (q, t, n = t) => assert.equal(G.judge(of(q), t).hit?.name, n, `${q}: ${t}`), maybe = (q, t, n) => assert.equal(G.judge(of(q), t).maybe?.name, n, `${q}: ${t}`), no = (q, t) => { const j = G.judge(of(q), t); assert.ok(!j.hit && !j.maybe, `${q}: ${t} → ${JSON.stringify(j)}`) };
  hit('country in Africa', 'cote divoire', 'Ivory Coast'); hit('country in Africa', 'SAO TOME AND PRINCIPE', 'São Tomé and Príncipe'); maybe('country in Asia', 'kyrgistan', 'Kyrgyzstan'); hit('species of bear', 'polar', 'Polar'); hit('species of bear', 'a Polar Bear', 'Polar'); hit('president of', 'obama', 'Barack Obama'); hit('president of', 'Roosevelt', 'Theodore Roosevelt'); hit('programming', 'c++', 'C++'); hit('programming', 'C#', 'C#'); hit('programming', 'c', 'C'); hit('Name a bird', 'eagles', 'Eagle'); hit('Pixar', 'monsters, inc.', 'Monsters Inc.'); hit('Name a planet', 'uranus', 'Uranus'); hit('song by The Beatles', 'lucy in the sky with diamonds', 'Lucy in the Sky with Diamonds');
  maybe('Name a bird', 'flamnigo', 'Flamingo'); maybe('painter', 'botticeli', 'Sandro Botticelli'); no('prime number', '91'); no('prime number', '4'); no('Name a planet', 'pluto'); no('Name a bird', 'x'); no('Name a bird', ''); no('Name a bird', 'my neighbour'); hit('web browser', 'aphelion', 'Aphelion');
  assert.match(G.judge(of('Name a planet'), 'Pluto').no, /2006/); assert.equal(G.saying(of('web browser'), G.judge(of('web browser'), 'aphelion').hit), 'You are using it. That was nearly cheating.');
});
test('you never get the same question twice', () => {
  for (let run = 0; run < 30; run++) {
    let kept = ''; const seen = new Set; let rounds = 0;
    for (;;) {
      const had = new Set(all.filter(a => (kept[a.id] || '.') !== '.').map(a => a.id)), round = [];
      for (let i = 0; i < 7; i++) { const a = G.draw(all, had, round); if (!a) break; assert.ok(!seen.has(a.id), a.q); seen.add(a.id); had.add(a.id); round.push(a); kept = G.mix(kept, G.mark('', a.id, 'x')) }
      if (!round.length) break; rounds++;
      if (round.length === 7 && rounds < 25) { assert.ok(new Set(round.map(a => a.kind)).size >= 4, round.map(a => a.kind).join()); assert.equal(round.filter(a => a.id > 400).length, 2) }
    }
    assert.equal(seen.size, all.length); assert.ok(kept.length < 1000, 'too long to be kept'); if (!run) console.log(`${all.length} questions, ${rounds} rounds, ${kept.length} letters to remember them`);
  }
});
test('how good you are', () => {
  // An answer takes the place of the x that was there when the question came. The other way around, and with something that isn't one, nothing gets lost.
  assert.equal(G.mark('', 3, 'x'), '...x'); assert.equal(G.mark('..5x', 1, '0'), '.05x'); assert.equal(G.mix('..x', '..4.x'), '..4.x'); assert.equal(G.mix('..4', '..x'), '..4'); assert.equal(G.mix('..4', '..2'), '..4'); assert.equal(G.mix('..4', '</script>'), '..4');
  const [a, b] = all, c = all.find(x => x.kind !== a.kind), log = G.mark(G.mark('', a.id, '5'), c.id, 'x'), s = G.stats(all, log);
  assert.deepEqual([s.n, s.points, s.none, s.tiers, s.each], [2, 100, 1, [0, 0, 0, 0, 0, 1], 50]); assert.deepEqual(s.kinds.map(k => [k.kind, k.each]), [[a.kind, 100], [c.kind, 0]]);
  assert.deepEqual([G.stats(all, '').n, G.stats(all, '').each], [0, 0]); assert.ok(b);
});
