// The chat beside your tabs. It only shows what Aphelion hands it (chat.rs) and says what you pressed: it has no way out to the internet, no key and no
// address in it. What people write is put on the page with textContent, so words stay words.
const CALM = matchMedia('(prefers-reduced-motion:reduce)').matches, $ = id => document.getElementById(id), wait = ms => new Promise(r => setTimeout(r, ms));
const tell = (what, more = {}) => send('chat', JSON.stringify({ do: what, ...more }));
const NAMES = 'bug globe star picture folder plus go check reload trash copy key lock x clock alert starred back smile reply shield info'.split(' '), I = k => $('icons').children[NAMES.indexOf(k)].firstElementChild.cloneNode(true);
const button = (cls, words, run, ic) => { const b = E('button', cls); b.type = 'button'; if (ic) b.append(I(ic)); if (words) b.append(words); b.onclick = e => { e.stopPropagation(); run(b, e) }; return b };
const round = (ic, words, run) => { const b = button('round', '', run, ic); b.setAttribute('aria-label', words); b.title = words; return b };
const many = (n, one) => n + ' ' + one + (n === 1 ? '' : 's'), own = (o, k) => typeof k === 'string' && Object.hasOwn(o, k) ? o[k] : null;
const rise = (els, y = 14, gap = 34) => { if (!CALM) els.forEach((e, i) => { e.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 170, delay: i * gap, fill: 'backwards', easing: 'ease-out' }); play(e, [{ transform: `translateY(${y}px)` }, { transform: 'none' }], MOVE, { delay: i * gap, fill: 'backwards' }) }) };
const fade = async (e, to = 'translateY(-10px) scale(.98)') => { if (!CALM) { e.style.pointerEvents = 'none'; await e.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: to }], { duration: 150, easing: 'ease-in', fill: 'forwards' }).finished.catch(() => {}) } e.remove() };
/// Whatever fn does, these glide to where they are then.
const glide = (els, fn) => { const l = CALM ? [] : els.filter(e => e.isConnected).map(e => [e, e.getBoundingClientRect().top]), r = fn(); for (const [e, y] of l) if (e.isConnected) { const d = y - e.getBoundingClientRect().top; if (Math.abs(d) > .5) play(e, [{ transform: `translateY(${d}px)` }, { transform: 'none' }], MOVE, { composite: 'add' }) } return r };

let S = null, about = '', pic = null, re = null, closing = false, open = false, draft = 0;
/// Yours that Aphelion hasn't heard of yet, and those you just took back.
const fresh = new Map, dropped = new Set, pics = new Map, asked = new Set, ups = new Set, too = new Set, ON = { site: false, info: false };
/// A face on a message travels as a message of its own, but is never shown as one. faced: the ones you just gave, until Aphelion says the same.
const face = w => w.as === 'react', faced = new Map;
const talking = () => !!S?.talk && (S.talk.list.some(n => !face(n.w)) || !S.talk.known) || fresh.size > 0;
const DID = { fixed: ['You said it works now', 'check'], still: ['You said it isn’t fixed yet', 'alert'], updated: ['You pressed Update now', 'reload'], refreshed: ['You got the newest lists', 'reload'], yes: ['You said yes', 'check'], no: ['You said no', 'x'] };
const ABOUT = { bug: ['Bug', 'bug', 'What did you do, and what happened?'], site: ['Broken site', 'globe', 'What doesn’t work there?'], idea: ['Idea', 'star', 'What should Aphelion do?'] };

// ── one message ──
const facts = i => i && [i.system, i.arch, i.version && 'Aphelion ' + i.version, i.engine, i.signin, Number.isFinite(i.open) && many(i.open, 'tab') + (i.asleep ? `, ${i.asleep} asleep` : '')].filter(Boolean).join(', ');
const words = w => typeof w?.text === 'string' ? w.text : '';
function fill(m) {
  const { w } = m, t = words(w), did = own(DID, w.did), e = emoji(t), info = m.mine ? [w.site, facts(w.info)].filter(Boolean).join(', ') : '';
  if (w.k === 'broken') return { is: 'bubble', nodes: ['This message can’t be opened.'] };
  if (w.k === 'did') return { is: 'line', cls: w.did === 'fixed' ? 'good' : '', nodes: did ? [I(did[1]), E('span', '', did[0])] : [] };
  if (w.k === 'card') return card(m);
  if (!m.mine && Object.hasOwn(DEALT, w.deck || '')) return dealt(m);
  if (m.pic || w.pic) return { is: 'pic', nodes: [picture(m), ...t ? [E('span', 'txt', t)] : []], info };
  return e ? { is: 'bare', cls: e === 1 ? 'big1' : 'big2', nodes: [t], info } : { is: 'bubble', nodes: [t], info };
}
function blank(m) { const c = E('canvas', 'shot wait'), W = Math.max(80, +m.w.pic?.w || 1200), H = Math.max(80, +m.w.pic?.h || 750), k = Math.min(240 / W, 300 / H); c.width = W * k; c.height = H * k; size(c, W, H); return c }
const size = (c, W, H) => { c.style.setProperty('--w', Math.max(90, W * Math.min(240 / W, 300 / H)) + 'px'); c.setAttribute('role', 'img'); c.setAttribute('aria-label', 'A picture') };
function picture(m) { let c = pics.get(m.mid); if (!c) { c = blank(m); pics.set(m.mid, c) } if (c.classList.contains('wait') && !asked.has(m.mid)) { asked.add(m.mid); tell('picture', { mid: m.mid }) } c.onclick = () => { if (!c.classList.contains('wait')) enlarge(c, CALM) }; return c }
globalThis.pictured = async (mid, b) => { const c = pics.get(mid); if (!c || !c.classList.contains('wait')) return; try { const s = await shot(Uint8Array.from(atob(b), x => x.charCodeAt(0))); c.width = s.width; c.height = s.height; size(c, s.width, s.height); c.getContext('2d').drawImage(s, 0, 0); c.classList.remove('wait') } catch {} };

/// A message in a few words, for whoever answers it.
const gist = w => (words(w).trim() || own({ fixed: `Fixed in ${w.version}`, thanks: 'Thank you', refresh_lists: 'Newer lists may solve it', screenshot: 'Can you show me?', status: 'Logged. Working on it' }, w.card) || (w.pic ? 'A picture' : 'A message')).replace(/\s+/g, ' ').slice(0, 140);
const brief = n => gist(n.w), find = mid => fresh.get(mid) || S?.talk?.list.find(n => n.mid === mid);

// ── what the owner sends with a button in it ──
/// Something you write by pressing a button on a card. It answers exactly that card, and the button names what goes along.
const quick = (text, re, more = {}) => { const m = { mid: id(), mine: true, at: Date.now() / 1000, state: 'going', w: { k: 'text', text, re, ...more.site ? { site: S.site } : {}, ...more.info ? { info: S.info } : {} } }; put(m, null); tell('say', { mid: m.mid, text, re, ...more }) };
const replied = mid => [...S?.talk?.list || [], ...fresh.values()].some(n => n.mine && n.w.re === mid);
/// The cards that come as a message with a name beside it. Each says what it is about, and has a button for yes and one for no. Nothing happens before you press.
/// is: what you said to it already. Gives the icon, the title and what stands under it.
const DEALT = {
  works: (m, is) => ['check', 'Does it work now?', ...is.over ? [is.over] : [worked(m.mid)]],
  restart: (m, is) => ['reload', 'Try a restart', is.over || 'Close Aphelion and open it again. Your tabs come back, and so does this chat. Did it help?', ...is.over ? [] : [worked(m.mid)]],
  where: (m, is) => ['globe', 'Which site is it?', is.no ? 'That’s fine.' : is.done ? 'Thank you.' : S?.site ? `Only the name goes along: ${S.site}` : 'Open it first, or write its name.', ...is.no || is.done ? [] : [[...S?.site ? [button('main', 'Send it', () => quick('This one', m.mid, { site: true }))] : [], nope(m, 'Rather not')]]],
  machine: (m, is) => ['info', 'Which computer is it?', is.no ? 'That’s fine.' : is.done ? 'Thank you.' : facts(S?.info), ...is.no || is.done ? [] : [[button('main', 'Send this', () => quick('This one', m.mid, { info: true })), nope(m, 'Rather not')]]],
  invite: (m, is) => { const t = S?.thanks?.is; return t === 'shown' ? ['starred', 'You’re on the Thanks page', [button('main', 'See it', () => tell('thankspage'))]] : t === 'waiting' ? ['starred', 'Thank you', 'Your nickname goes on the Thanks page once the owner has looked at it.'] : ['star', 'Want to be on the Thanks page?', is.no ? 'That’s fine. Thank you anyway.' : S?.way !== 'mine' ? 'You helped to make Aphelion better. It only works from a normal window, because this one keeps nothing.' : 'You helped to make Aphelion better. Everybody can read your nickname there, and you can take it off again at any time.', ...is.no ? [] : [[...S?.way === 'mine' ? [button('main', 'Yes, gladly', () => naming(m))] : [], nope(m)]]] },
  beta: (m, is) => ['star', 'Try new versions early?', ...is.no ? ['That’s fine.'] : S?.update?.is === 'store' ? ['This Aphelion comes from the Microsoft Store, and that only brings the finished ones.', [nope(m, 'Good')]] : is.yes && S?.update?.early === false ? ['You’re back on Stable. In Settings, Updates, Channel you can choose Beta again.'] : is.yes ? ['You get them first now. In Settings, Updates, Channel you can go back at any time.', upping(m, true)] : S?.update?.early ? ['You get them first already.', [button('main', 'Good', b => switching(m, b))]] : ['You get them before everyone else. Now and then something in them doesn’t work yet.', [button('main', 'Yes, try it', b => switching(m, b)), nope(m)]]],
  blocker: (m, is) => ['shield', 'Try without the ad blocker', ...is.fixed ? ['Then it was the ad blocker. It stays off on that site.', ...on1()] : is.still ? ['Then it wasn’t the ad blocker.', ...on1()] : is.yes ? ['It’s off there, and the page loads again. Does it work now?', worked(m.mid, () => { if (S?.bare && S.site) tell('shield', { on: true }) })] : is.no ? ['That’s fine.'] : !S?.site ? ['Open the page that doesn’t work first.', [nope(m)]] : S.bare ? [`It’s off on ${S.site} already. Does it work there?`, worked(m.mid)] : [`Only on ${S.site}, and you can turn it on again right here.`, [button('main', 'Turn it off there', () => tell('shield', { on: false, to: m.mid, mid: id() })), nope(m)]]],
  close: (m, is) => ['check', 'Is everything solved?', is.no ? 'Good, it stays open.' : 'Then we can close this chat. Every message and picture in it is deleted on both sides.', ...is.no ? [] : [[button('main', 'Close it', () => ending()), nope(m, 'Keep it')]]],
  ask: (m, is) => ['', words(m.w), ...is.done ? [] : [[button('main', 'Yes', () => quick('Yes', m.mid)), button('', 'No', () => quick('No', m.mid))]]],
};
const nope = (m, t = 'No thanks') => button('', t, () => say('no', m.mid));
const on1 = () => S?.bare && S.site ? [[button('', 'Turn it on again', () => tell('shield', { on: true }))]] : [];
const switching = (m, b) => { b.disabled = true; b.textContent = 'Switching…'; tell('beta', { to: m.mid, mid: id() }) };
const upping = (m, early) => { const up = E('div', 'up'); up.mid = m.mid; up.early = early; ups.add(up); upgrade(up); return up };
function dealt(m) {
  const is = Object.fromEntries(['fixed', 'still', 'yes', 'no'].map(k => [k, answered(m.mid, k)])); is.done = replied(m.mid); is.over = is.fixed ? 'Good to hear.' : is.still ? 'Then it isn’t over. Tell me what still happens.' : '';
  const [ic, title, ...rest] = DEALT[m.w.deck](m, is); return { is: 'card', cls: 'ask', nodes: [E('div', 'head', null, ...ic ? [I(ic)] : [], E('span', '', title)), ...rest.map(x => typeof x === 'string' ? E('p', '', x) : Array.isArray(x) ? E('div', 'do', null, ...x) : x)] };
}
/// Yes to the Thanks page: which nickname, and that you may.
function naming(m) {
  let old = false; const nick = E('input'), bad = E('p', 'say1'), b = button('primary', 'Put me on it', () => { b.disabled = true; bad.textContent = ''; tell('thank', { nick: nick.value.trim(), old, to: m.mid, mid: id() }) }), check = () => { b.disabled = !old || nick.value.trim().length < 2 };
  nick.placeholder = 'Nickname'; nick.maxLength = 24; nick.spellcheck = false; nick.autocomplete = 'off'; nick.setAttribute('aria-label', 'Nickname'); nick.oninput = check; nick.onkeydown = e => { if (e.key === 'Enter' && !b.disabled) b.click() }; check();
  sheet(E('h2', '', 'Which name should be there?'), E('p', '', 'Everybody can read it, and what you helped with. The owner looks at it first.'), nick, E('div', 'opt', null, SW('I’m 16 or older', '', on => { old = on; check() })), bad, E('div', 'acts', null, b, button('quiet', 'Not now', () => layer?.())));
  globalThis.thanked = is => { if (is === 'ok') { layer?.(); return hint('Thank you!') } check(); bad.textContent = is === 'name' ? 'That name doesn’t work. Take 2 to 24 letters or numbers.' : 'That didn’t get through. Try again.' };
}
/// The same face again takes it back.
function react(n, f) { const on = n.marks?.mine === f ? '' : f; faced.set(n.mid, on); tell('react', { mid: id(), to: n.mid, face: on }); refresh() }
const answered = (mid, ...what) => S?.talk?.list.some(n => n.w.k === 'did' && n.w.to === mid && (!what.length || what.includes(n.w.did))) || [...fresh.values()].some(n => n.w.to === mid && (!what.length || what.includes(n.w.did)));
const say = (did, to) => { const m = { mid: id(), mine: true, at: Date.now() / 1000, state: 'going', w: { k: 'did', did, to } }; put(m, null); tell('did', { mid: m.mid, did, to }) };
/// `not`: what else happens when it didn't help.
const worked = (mid, not) => [button('main', 'Yes, it works', () => { say('fixed', mid); setTimeout(() => ending('yes'), 1100) }), button('', 'Not yet', () => { say('still', mid); not?.() })];
function card(m) {
  const { w } = m, top = (ic, t) => E('div', 'head', null, I(ic), E('span', '', t)), p = t => E('p', '', t), acts = (...b) => E('div', 'do', null, ...b), is = 'card', cls = 'ask';
  if (w.card === 'fixed') { const up = E('div', 'up'); up.mid = m.mid; up.have = w.have; ups.add(up); upgrade(up); return { is, cls, nodes: [top('check', `Fixed in ${w.version.replace('-beta.', ' beta ')}`), up] } }
  if (w.card === 'thanks') return { is, cls, nodes: [top('starred', w.name ? `Thank you, ${w.name}` : 'Thank you'), p('You’re on the Thanks page now.'), acts(button('main', 'See it', () => tell('thankspage')))] };
  if (w.card === 'refresh_lists') {
    if (answered(m.mid, 'fixed', 'still')) return { is, cls, nodes: [top('reload', 'Newer lists may solve it'), p('You have them now.')] };
    if (answered(m.mid, 'refreshed')) return { is, cls, nodes: [top('reload', 'You have the newest lists'), p('The page loads again with them. Does it work now?'), acts(...worked(m.mid))] };
    return { is, cls, nodes: [top('reload', 'Newer lists may solve it'), p('Aphelion gets the newest ones and loads the page again.'), acts(button('main', 'Get them', b => { b.disabled = true; b.textContent = 'Getting them…'; tell('lists', { to: m.mid, mid: id() }) }))] };
  }
  if (w.card === 'screenshot') return { is, cls, nodes: [top('picture', 'Can you show me?'), p('A picture of the tab beside this. You see it first, and can cover what is private.'), acts(button('main', 'Take a picture', () => tell('snap')))] };
  return { is, cls: '', nodes: [I('clock'), E('span', '', 'Logged. Working on it')] };
}
/// The card about a new version. Its buttons only talk to Aphelion's own updater; there is no address in the message, and none here.
function upgrade(up) {
  const u = S?.update || {}, p = t => E('p', '', t), acts = (...b) => E('div', 'do', null, ...b), go = (t, what = 'update') => acts(button('main', t, () => { if (!answered(up.mid, 'updated')) say('updated', up.mid); tell(what) }));
  const k = answered(up.mid, 'fixed') ? 'yes' : answered(up.mid, 'still') ? 'no' : up.have ? 'have' : u.is; up.style.setProperty('--at', (u.part || 0) * 100 + '%'); if (up.k === k + u.why) return; up.k = k + u.why;
  up.replaceChildren(...{ yes: [p('Good to hear.')], no: [p('Then it isn’t over. Tell me what still happens.')], have: [p('You have this version. Does it work now?'), acts(...worked(up.mid))], checking: [p('Looking for it…')], loading: [p('It’s on its way.'), E('div', 'come', null, E('i'))],
    ready: [p('It’s here. Your tabs come back after the restart.'), go('Restart now')], store: [p('The Microsoft Store brings it.'), go('Open the Store')], told: [p(u.why || 'Aphelion can’t put it in by itself here.'), go('Download it', 'download')],
    failed: [p(u.why || 'That didn’t work.'), go('Try again')], fresh: [p(!up.early ? 'It isn’t out just yet. Aphelion gets it by itself once it is.' : u.beta ? 'You have the newest one.' : 'There is no beta right now. The next one comes by itself.'), go('Look again')] }[k] || [p('One press, and it’s yours.'), go('Update now')]);
}
globalThis.updating = u => { if (!S) return; const early = S.update?.early; S.update = u; if (early !== u.early) refresh(); for (const e of ups) e.isConnected ? upgrade(e) : ups.delete(e) };
globalThis.switched = ok => { if (!ok) { hint('That didn’t switch. Open Settings, Updates, and choose Beta under Channel.'); T.again() } };
globalThis.listed = ok => { if (!ok) { hint('The lists didn’t come. Try again in a moment.'); T.again() } };

// ── the list ──
const head = E('div', 'day lock', 'You’re talking to the person who makes Aphelion. Only you two can read this.');
const T = talk($('msgs'), { calm: CALM, head, fill, under: n => n.state === 'stuck' ? button('', n.why || 'Not sent. Press to try again.', () => tell('again')) : n.mine && n.mid === seen ? E('span', '', 'Seen') : null,
  icon: I, faces: FACES, react, reply: n => answer(n), quote: n => { if (!n.w.re) return null; const o = find(n.w.re); return { text: o ? brief(o) : 'A message that is gone', mid: o?.mid } },
  menu: n => [...words(n.w) ? [{ ic: 'copy', words: 'Copy', run: () => { tell('copy', { text: words(n.w) }); hint('Copied') } }] : [], ...n.mine && n.w.k !== 'did' ? [{ ic: 'trash', words: 'Delete on both sides', run: () => take(n), bad: true }] : []] });
const id = () => [...crypto.getRandomValues(new Uint8Array(8))].map(b => b.toString(16).padStart(2, '0')).join('');
const look = n => { n.v = [n.state, n.why, ...n.w.k === 'card' || n.w.deck ? [...['fixed', 'still', 'refreshed', 'yes', 'no'].map(k => +answered(n.mid, k)), +replied(n.mid)] : [], ...n.w.deck ? [S?.site, S?.bare, S?.thanks?.is, S?.update?.early] : []].join(); return n };
function take(n) { dropped.add(n.mid); fresh.delete(n.mid); tell('unsay', { mid: n.mid }); T.away([n.mid]).then(() => { if (!talking()) mode() }) }
/// What is on the screen: every message, with the faces that belong to it.
/// A yes or a no stands on its card already, so it needs no line of its own. Unless it didn't get through.
let quiet = true, seen = null; const plain = n => ['yes', 'no'].includes(n.w.did) && n.state !== 'stuck';
function visible() {
  const l = S?.talk?.list || [], on = new Map; for (const n of l) if (face(n.w) && !dropped.has(n.mid)) { const o = on.get(n.w.to) || {}; o[n.mine ? 'mine' : 'theirs'] = n.w.text; on.set(n.w.to, o) }
  for (const [mid, f] of faced) { if ((on.get(mid)?.mine || '') === f && !l.some(n => face(n.w) && n.mine && n.state === 'going')) faced.delete(mid); else on.set(mid, { ...on.get(mid), mine: f || undefined }) }
  const out = [...l, ...fresh.values()].filter(n => !face(n.w) && !dropped.has(n.mid) && !plain(n)), at = l.findIndex(n => n.mid === S?.talk?.seen); seen = at < 0 ? null : l.slice(0, at + 1).findLast(n => n.mine && out.includes(n))?.mid;
  return out.map(n => { n.marks = on.get(n.mid); return look(n) });
}
const refresh = () => { quiet = false; T.set(visible(), { typing: !!S?.talk?.typing }) };
/// You are answering exactly this one.
function answer(n) {
  const old = field.querySelector('.re'), same = re && n; re = n ? { mid: n.mid } : null; const strip = n && answers(brief(n), I('x'), () => answer(null)); if (same && old) { old.replaceWith(strip); return box.focus() }
  shift(() => { old?.remove(); if (strip) field.prepend(strip) }); if (strip && !CALM) play(strip, [{ opacity: 0, transform: 'translateY(8px)' }, { opacity: 1, transform: 'none' }], SOFT); box.focus({ preventScroll: true });
}
/// Puts what you just said in the list. from: what it flies out of.
function put(m, from, before) { fresh.set(m.mid, look(m)); const r = from?.getBoundingClientRect(), s = from && getComputedStyle(from); T.send(m, r && { left: r.left, right: r.right, top: r.top, bottom: r.bottom, width: r.width, height: r.height, color: s.backgroundColor, ink: getComputedStyle(from === field ? box : from).color }, before) }

// ── where you write ──
const box = E('textarea'), go = E('button', 'go'), field = E('div', 'field', null, box, go), plus = round('plus', 'Pictures and details', () => drawer(!open)), form = E('form', 'write', null, plus, field), tiles = E('div', 'tiles'), more = E('div', 'more'), file = E('input');
go.type = 'submit'; go.append(I('go')); go.setAttribute('aria-label', 'Send'); box.rows = 1; box.maxLength = 4000; box.setAttribute('aria-label', 'Message'); plus.setAttribute('aria-expanded', 'false'); file.type = 'file'; file.accept = 'image/png,image/jpeg,image/webp'; file.hidden = true; $('foot').append(form, file);
const ready = () => !!box.value.trim() || !!pic, can = () => { go.classList.toggle('on', ready()); go.disabled = !ready() };
const grow = () => { const H = box.style.height; box.style.height = '44px'; const h = Math.min(160, box.scrollHeight); box.style.height = H; if (parseFloat(H || 44) !== h) shift(() => { box.style.height = h + 'px' }) };
box.oninput = () => { can(); grow(); clearTimeout(draft); draft = setTimeout(() => tell('draft', { text: box.value }), 300) };
box.onkeydown = e => { if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) { e.preventDefault(); post() } };
form.onsubmit = e => { e.preventDefault(); post() }; field.onclick = e => { if (e.target === field) box.focus() };
/// The bottom changes its height: the messages, or what stands there before the first one, move along.
const shift = fn => T.change(() => glide([...$('stage').querySelectorAll('.start>*'), more, tiles], fn));
function post() {
  if (!ready() || closing || S?.old) return; const t = box.value.trim(), first = !talking(), m = { mid: id(), mine: true, at: Date.now() / 1000, state: 'going', w: { k: 'text', text: t } }, out = { mid: m.mid, text: t, site: ON.site, info: ON.info };
  if (first && about) out.about = m.w.about = about; if (ON.site && S.site) m.w.site = S.site; if (ON.info) m.w.info = S.info; if (re) out.re = m.w.re = re.mid;
  if (pic) { const c = pic; Object.assign(out, { pic: jpeg(c), w: c.width, h: c.height }); m.pic = true; m.w.pic = { w: c.width, h: c.height }; const mine = E('canvas', 'shot'); mine.width = c.width; mine.height = c.height; mine.getContext('2d').drawImage(c, 0, 0); size(mine, c.width, c.height); pics.set(m.mid, mine) }
  const from = pic ? field.querySelector('.thumb canvas') : field; clearTimeout(draft);
  put(m, from, () => { box.value = ''; box.style.height = '44px'; field.querySelector('.re')?.remove(); re = null; hold(null, true); for (const k in ON) ON[k] = false; can(); if (open) drawer(false); mode(); extras() });
  if (first && !CALM) for (const e of [head, ...$('msgs').querySelectorAll('.day:not(.lock)')]) e.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 260, delay: 150, fill: 'backwards', easing: 'ease-out' });
  tell('say', out); box.focus({ preventScroll: true });
}
/// As small as it has to be to fit: two megabytes.
function jpeg(c) { let q = .9, u; do { u = c.toDataURL('image/jpeg', q); q -= .12 } while (u.length > 2.6e6 && q > .2); return u }

// ── pictures ──
/// A picture that goes along with what you write next.
function hold(c, silent) { pic = c; const old = field.querySelector('.thumb'), work = () => { old?.remove(); if (c) { const small = E('canvas'), k = Math.min(1, 380 / Math.max(c.width, c.height)), x = button('', '', () => hold(null), 'x'), t = E('div', 'thumb', null, small, x); small.width = c.width * k; small.height = c.height * k; small.getContext('2d').drawImage(c, 0, 0, small.width, small.height); x.setAttribute('aria-label', 'Leave the picture out'); (field.querySelector('.re')?.after(t), t.isConnected) || field.prepend(t); if (!CALM) play(small, [{ transform: 'scale(.6)' }, { transform: 'none' }], POP) } }; silent ? work() : shift(work); can(); if (c) { drawer(false); box.focus() } }
const left = () => S?.talk ? S.talk.room : 2;
async function bring(blob) { if (!blob) return; if (left() < 1) return hint('No room for more pictures in this chat.'); if (!/^image\/(png|jpeg|webp)$/.test(blob.type)) return hint('Pictures as PNG, JPEG or WebP.'); try { cover(await shot(await blob.arrayBuffer())) } catch { hint('That picture can’t be opened.') } }
file.onchange = () => { bring(file.files[0]); file.value = '' };
box.onpaste = e => { const f = [...e.clipboardData.files].find(f => f.type.startsWith('image/')); if (f) { e.preventDefault(); bring(f) } };
addEventListener('dragover', e => { e.preventDefault(); document.body.classList.toggle('drag', [...e.dataTransfer.types].includes('Files')) }); for (const n of ['dragleave', 'dragend', 'drop']) addEventListener(n, () => document.body.classList.remove('drag')); addEventListener('drop', e => { e.preventDefault(); bring(e.dataTransfer.files[0]) });
globalThis.snapped = async b => { if (!b) return hint('Open a website first. Then this takes a picture of it.'); try { cover(await shot(Uint8Array.from(atob(b), x => x.charCodeAt(0)))) } catch { hint('That didn’t work. Try again.') } };
/// You see it before anything goes anywhere, and paint over what is nobody's business. What you cover is gone from the picture, not just hidden.
function cover(src) {
  const c = E('canvas'), g = c.getContext('2d'), lens = E('canvas', 'lens'), lines = [], X = 2.4, R = 66, dpr = Math.min(2, devicePixelRatio || 1); c.width = src.width; c.height = src.height; lens.width = lens.height = R * 2 * dpr; let line = null;
  const scale = () => c.width / c.getBoundingClientRect().width, draw = () => { g.drawImage(src, 0, 0); g.strokeStyle = g.fillStyle = '#4a4e57'; g.lineCap = g.lineJoin = 'round'; for (const l of lines) { g.lineWidth = l.w; g.beginPath(); g.moveTo(...l.p[0]); for (const p of l.p) g.lineTo(...p); g.stroke() } back.disabled = !lines.length };
  const see = e => { const r = c.getBoundingClientRect(), k = scale(), x = (e.clientX - r.left) * k, y = (e.clientY - r.top) * k, w = R * 2 * k / X, l = lens.getContext('2d'); if (!lens.isConnected) { veil.append(lens); if (!CALM) lens.animate([{ opacity: 0, scale: .6 }, { opacity: 1, scale: 1 }], { duration: 140, easing: 'ease-out' }) } l.save(); l.fillStyle = '#08090a'; l.fillRect(0, 0, lens.width, lens.height); l.drawImage(c, x - w / 2, y - w / 2, w, w, 0, 0, lens.width, lens.height); l.restore(); l.strokeStyle = '#fff'; l.lineWidth = 1.5 * dpr; l.beginPath(); l.arc(R * dpr, R * dpr, 7 * X * dpr, 0, 7); l.stroke(); lens.style.transform = `translate(${clamp(e.clientX - R, 6, innerWidth - 2 * R - 6)}px,${e.clientY - 2 * R - 22 < 6 ? e.clientY + 26 : e.clientY - 2 * R - 22}px)`; return [x, y, k] };
  c.onpointermove = e => { const [x, y] = see(e); if (line) { line.p.push([x, y]); draw(); see(e) } }; c.onpointerdown = e => { const [x, y, k] = see(e); c.setPointerCapture(e.pointerId); line = { w: 14 * k, p: [[x, y]] }; lines.push(line); draw(); see(e) }; c.onpointerup = c.onpointercancel = () => { line = null }; c.onpointerleave = () => { if (!line) lens.remove() };
  const back = button('quiet', 'Undo', () => { lines.pop(); draw() }), veil = E('div', 'veil full', null, E('div', 'in', null, E('h2', '', 'Cover what’s private'), E('p', '', 'Draw over names, addresses or anything else. Then it is gone from the picture.'), E('div', 'paint', null, c), E('div', 'acts', null, button('primary', 'Add it', () => { lines.length || draw(); hold(c); away() }), back, button('quiet', 'Leave it out', () => away()))));
  const away = over(veil, null); draw(); if (!CALM) play(c, [{ transform: 'scale(.92)' }, { transform: 'none' }], POP);
}

// ── the drawer over it ──
const tile = (ic, t, s, run) => { const b = E('button', 'tile', null, I(ic), E('b', '', t), E('small', '', s)); b.type = 'button'; b.onclick = () => run(b); return b };
const tab = tile('picture', 'This tab', 'As you see it now', () => tell('snap')), disk = tile('folder', 'A picture', 'From this computer', () => file.click()); tiles.append(tab, disk);
const knob = (k, t) => { const s = E('small'), b = E('button', 'sw'), l = E('label', 'tap', null, E('span', '', null, E('b', '', t), s), b); b.type = 'button'; b.setAttribute('role', 'switch'); b.setAttribute('aria-label', t); b.onclick = () => { ON[k] = !ON[k]; b.setAttribute('aria-checked', String(ON[k])); tell('flip', { on: ON[k] }) }; l.words = s; l.sw = b; return l };
const kSite = knob('site', 'Include this site'), kInfo = knob('info', 'Attach details'); more.append(kSite, kInfo);
/// What would go along. Off, until you turn it on, and off again after every message.
function extras() {
  if (!S) return; if (!S.site) ON.site = false; kSite.hidden = !S.site; kSite.words.textContent = `Only its name: ${S.site}`; kInfo.words.textContent = facts(S.info); kSite.sw.setAttribute('aria-checked', String(ON.site)); kInfo.sw.setAttribute('aria-checked', String(ON.info));
  const full = left() < 1; for (const t of [tab, disk]) t.disabled = full; tab.disabled ||= !S.site; tab.lastChild.textContent = full ? 'No room for more' : S.site ? 'As you see it now' : 'Open a website first'; disk.lastChild.textContent = full ? 'No room for more' : 'From this computer';
  const on = open || !talking(); if (on && !more.isConnected) form.before(more); if (!on) more.remove();
}
function drawer(on) {
  if (on === open) return; open = on; plus.setAttribute('aria-expanded', String(on)); tell(on ? 'tick' : 'tock');
  shift(() => { if (on) $('foot').prepend(tiles); else tiles.remove(); extras() }); if (on) { rise([tiles.children[0], tiles.children[1]], 26, 40); if (talking()) rise([kSite, kInfo], 18, 40) }
}

// ── before the first message ──
let start = null; const chips = E('div', 'chips'), known = E('div', 'known'); chips.setAttribute('role', 'radiogroup'); chips.setAttribute('aria-label', 'What is it about?');
for (const [k, [t, ic, ask]] of Object.entries(ABOUT)) { const b = button('', t, () => choose(about === k ? '' : k), ic); b.k = k; b.ask = ask; b.setAttribute('role', 'radio'); chips.append(b) }
function choose(k) { about = k; for (const b of chips.children) b.setAttribute('aria-checked', String(b.k === k)); box.placeholder = own(ABOUT, k)?.[2] || 'Message'; tell('tick'); if (k === 'site' && S?.site && !CALM) play(kSite, [{ transform: 'none' }, { transform: 'scale(1.03)' }, { transform: 'none' }], SOFT); box.focus() }
function beginning() {
  const note = S.way === 'mine' ? '' : S.way === 'tor' ? 'This one goes through Tor, and lives only in this window. When you close the window, nobody can open it here again.' : 'This one lives only in this window. When you close it, nobody can open the chat here again.';
  return E('div', 'start', null, E('h2', '', 'What’s on your mind?'), E('p', '', 'You’re talking to the person who makes Aphelion. No name, no mail address, no account.'), ...note ? [E('p', '', note)] : [], chips, known);
}
function issues() {
  const l = S.issues || [], v = JSON.stringify(l) + [...too]; if (known.v === v) return; known.v = v; const was = known.childElementCount;
  glide(start ? [...start.children] : [], () => known.replaceChildren(...l.length ? [E('h3', '', 'Known already'), ...l.map(i => { const on = i.on || too.has(i.id), b = button('', on ? S.way === 'mine' ? 'We’ll tell you' : 'Counted' : 'Me too', () => { too.add(i.id); tell('too', { issue: i.id }); issues() }); b.disabled = on; if (!on) b.title = 'And tell me when it is fixed'; return E('div', '', null, E('span', '', i.title), b) })] : [])); if (l.length && !was && start) rise([known]);
}
/// The start, or the messages.
function mode() {
  const t = talking(); if ($('chat').classList.contains('talks') !== t) { const a = [$('face'), $('face').nextElementSibling, $('is'), $('safe')], h = $('face').offsetWidth; glide(a, () => $('chat').classList.toggle('talks', t)); if (!CALM && S) play($('face'), [{ scale: h / $('face').offsetWidth }, { scale: 1 }]) }
  $('msgs').style.visibility = t ? '' : 'hidden'; box.placeholder = t ? 'Message' : own(ABOUT, about)?.[2] || 'Message';
  if (t && start) { const s = start; start = null; fade(s) } if (!t && !start && !ended) { start = beginning(); $('stage').append(start); choose1(); rise([...start.children]) }
  const w = S?.talk && !S.talk.known; if (w && !lost) { lost = E('div', 'wait1'); $('stage').append(lost) } if (lost) { if (!w) { lost.remove(); lost = null } else lost.textContent = S.away ? 'The chat can’t be reached right now. It tries again by itself.' : 'Opening your chat…' }
}
const choose1 = () => { for (const b of chips.children) b.setAttribute('aria-checked', String(b.k === about)) };
let lost = null, ended = null;

// ── what Aphelion says ──
const STATUS = { on: 'Online', away: 'Away, answers later', busy: 'Many messages, so it may take a while' };
let was = false;
globalThis.state = s => {
  const first = !S; S = s; const is = $('is'), t = s.talk, w = s.away && !s.status ? 'Can’t be reached right now' : own(STATUS, s.status) || ''; is.classList.toggle('on', s.status === 'on'); if (is.lastChild.textContent !== w) { is.lastChild.textContent = w; if (!CALM && w) is.animate([{ opacity: 0 }, { opacity: 1 }], 200) }
  if (first && s.draft) { box.value = s.draft; can(); grow() } if (closing) return;
  if (t?.over === 'them') return finish('Aphelion closed this chat', 'Everything in it is deleted, on both sides.', !first && T.size);
  if (ended && t && t.list.some(n => !face(n.w))) { ended.remove(); ended = null }
  for (const n of t?.list || []) fresh.delete(n.mid); quiet = first || !was; const list = visible(); if (re && !list.some(n => n.mid === re.mid)) answer(null);
  mode(); if (list.length || T.size) { const n = T.set(list, { typing: !!t?.typing, first: quiet && fresh.size === 0 }); if (n) { if (!CALM) play($('face'), [{ transform: 'scale(1)' }, { transform: 'scale(1.12)' }, { transform: 'scale(1)' }], curve(.7, .1)); } } was = !t || t.known;
  issues(); extras(); updating(s.update);
  if (s.old) { form.inert = true; box.placeholder = 'Update Aphelion first'; if (!old) { old = E('div', 'acts', null, button('primary', 'Update now', () => tell('update'))); old.style.cssText = 'margin:0;padding:0 14px 10px'; form.before(old); hint('This Aphelion is too old for the chat.') } } else if (old) { old.remove(); old = null; form.inert = false }
  if (first) { if (T.size) rise([$('msgs')], 16); else if (more.isConnected) rise([kSite, kInfo], 14); rise([form], 14) }
};
let old = null;
globalThis.here = (s, bare) => { if (S) { S.site = s; S.bare = bare; extras(); if (T.size) refresh() } };
/// Opened from a page that didn't work, so it begins with that.
globalThis.begin = k => { if (k !== 'site') return box.focus(); if (talking()) drawer(true); else choose('site') };
globalThis.bye = async () => { tell('draft', { text: box.value }); $('chat').classList.add('away'); await wait(CALM ? 0 : 150); tell('shut') };

// ── menus and sheets ──
let layer = null; const rest = () => [...$('chat').children].filter(e => !e.classList.contains('veil') && !e.classList.contains('pop') && !e.classList.contains('toast'));
/// Something lies over the chat until you are done with it.
function over(veil, sheet) {
  layer?.(); const focus = document.activeElement; $('chat').append(veil); rest().forEach(e => { e.inert = true }); if (!CALM) { veil.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 180, easing: 'ease-out' }); if (sheet) play(sheet, [{ transform: 'translateY(calc(100% + 8px))' }, { transform: 'none' }], curve(.42, .1)) }
  const off = () => { if (layer !== off) return; layer = null; rest().forEach(e => { e.inert = false }); if (CALM) veil.remove(); else { veil.style.pointerEvents = 'none'; if (sheet) play(sheet, [{ transform: 'none' }, { transform: 'translateY(calc(100% + 8px))' }], curve(.3, 0), { fill: 'forwards' }); veil.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 200, delay: sheet ? 60 : 0, fill: 'forwards' }).finished.then(() => veil.remove()) } focus?.isConnected && focus.focus({ preventScroll: true }) };
  veil.onclick = e => { if (e.target === veil) off() }; layer = off; (veil.querySelector('input') || veil.querySelector('.primary') || veil.querySelector('button'))?.focus({ preventScroll: true }); return off;
}
const sheet = (...kids) => { const s = E('div', 'sheet', null, ...kids), v = E('div', 'veil', null, s); s.setAttribute('role', 'dialog'); s.setAttribute('aria-label', s.querySelector('h2')?.textContent || ''); return over(v, s) };
let toast = null; function hint(t) { toast?.remove(); const e = toast = E('div', 'toast', t); e.setAttribute('role', 'status'); $('chat').append(e); if (!CALM) { e.animate([{ opacity: 0 }, { opacity: 1 }], 140); play(e, [{ transform: 'translateY(16px) scale(.9)' }, { transform: 'none' }], POP) } setTimeout(() => { if (e.isConnected) fade(e, 'translateY(8px) scale(.96)') }, 2600 + t.length * 22) }
$('menu').onclick = e => {
  e.stopPropagation(); if (pop) return pop(); const t = S?.talk, l = [], item = (ic, words, run, cls = '') => { const b = button(cls, words, () => { pop?.(); run() }, ic); b.setAttribute('role', 'menuitem'); l.push(b) };
  if (t) item('key', 'Copy chat key', () => { tell('copykey'); hint('Copied. Whoever has this key can read the chat.') }); else item('key', 'Open a chat with its key', resume);
  item('lock', 'How it is locked', proof); if (['waiting', 'shown'].includes(S?.thanks?.is)) item('starred', 'Take my name off the Thanks page', () => { tell('unthank'); hint('Your name is gone from it.') }); if (t) item('trash', 'Close chat', () => ending(), 'bad');
  const p = E('div', 'pop', null, ...l), out = x => { if (!p.contains(x.target)) pop?.() }; p.setAttribute('role', 'menu'); $('chat').append(p); if (!CALM) { p.animate([{ opacity: 0 }, { opacity: 1 }], 110); play(p, [{ transform: 'scale(.6)' }, { transform: 'none' }], curve(.34, .2)) } l[0].focus({ preventScroll: true }); addEventListener('pointerdown', out, true);
  p.onkeydown = e => { const i = l.indexOf(document.activeElement), d = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (d) { e.preventDefault(); l[(i + d + l.length) % l.length].focus() } };
  pop = () => { pop = null; removeEventListener('pointerdown', out, true); fade(p, 'scale(.8)'); $('menu').focus({ preventScroll: true }) };
};
let pop = null; $('shut').onclick = () => bye(); $('safe').onclick = proof;
addEventListener('keydown', e => { if (e.key !== 'Escape' || e.defaultPrevented) return; e.preventDefault(); if (pop) pop(); else if (layer) layer(); else if (open) drawer(false); else if (re) answer(null); else bye() });
addEventListener('contextmenu', e => { if (!e.defaultPrevented && !e.target.closest('textarea,input') && !String(getSelection())) e.preventDefault() });
// Whatever you type belongs in the field, wherever you clicked last.
addEventListener('keydown', e => { if (e.key.length === 1 && !e.metaKey && !e.ctrlKey && !e.altKey && !layer && !pop && !form.inert && !closing && !['TEXTAREA', 'INPUT', 'BUTTON'].includes(document.activeElement?.tagName)) box.focus() });

/// How it is locked, in words that are true, and nothing more.
function proof() {
  const text = (box.value.trim() || 'Hi! Something doesn’t work on my computer.').slice(0, 80), plain = E('span', '', text), code = E('span', 'code'), L = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/', r = crypto.getRandomValues(new Uint8Array(88)), end = [...r].map(b => L[b & 63]).join(''), key = (S?.key || '').match(/.{4}/g)?.join(' ') || '', fact = (t, ...w) => E('div', '', null, E('h3', '', t), ...w);
  sheet(E('h2', '', 'Locked before it leaves'), E('p', '', 'Everything you write is locked on this computer. Only the person who makes Aphelion has the key that opens it. The server in between can’t.'),
    E('div', 'turns', null, E('div', '', null, E('small', '', 'You write'), plain), E('div', '', null, E('small', '', 'The server gets something like this'), code)),
    E('div', 'facts', null, fact('How', E('p', '', 'AES-256-GCM, with a new key for every message. Its keys are exchanged with X25519 and ML-KEM-768 together, so a quantum computer can’t open it later either.')),
      fact('What the server still sees', E('p', '', 'That there is a chat, when something is written, and roughly how long it is. It counts how often a connection writes, and forgets that a day later.')),
      fact('What stays', E('p', '', 'Closing the chat deletes every message and picture on both sides, right away. After 90 quiet days it closes by itself.')),
      ...key ? [fact('The key it is locked for', E('p', 'name', key), E('p', '', 'The same letters are in the privacy policy on aphelionbrowser.com.'))] : []),
    E('div', 'acts', null, button('primary', 'Good', () => layer?.()), button('quiet', 'Read the privacy policy', () => tell('policy')), button('quiet', 'Read the code', () => tell('source'))));
  if (CALM) { code.textContent = end; return } const t0 = performance.now(), n = text.length, step1 = now => { if (!code.isConnected) return; const k = (now - t0 - 260) / 900; if (k >= 1) { code.textContent = end; return } let s = ''; const head = Math.max(0, k) * end.length * 1.2; for (let i = 0; i < Math.min(end.length, head); i++) s += i < head - 14 ? end[i] : L[Math.random() * 64 | 0]; code.textContent = s; requestAnimationFrame(step1) }; step1(t0);
}
function resume() {
  const i = E('input'), bad = E('p', 'say1'), b = button('primary', 'Open it', () => { bad.textContent = ''; b.disabled = true; tell('resume', { words: i.value.trim() }) }); i.placeholder = 'Chat key'; i.spellcheck = false; i.autocomplete = 'off'; i.setAttribute('aria-label', 'Chat key'); i.onkeydown = e => { if (e.key === 'Enter') b.click() };
  sheet(E('h2', '', 'Open a chat with its key'), E('p', '', 'You get the key from “Copy chat key” in the chat itself.'), i, bad, E('div', 'acts', null, b, button('quiet', 'Cancel', () => layer?.())));
  globalThis.resumed = is => { b.disabled = false; if (is === 'ok') { layer?.(); was = false; T.set([], { first: true }); return } bad.textContent = { bad: 'That isn’t a chat key.', closed: 'That chat is closed, and everything in it is deleted.' }[is] || 'No answer. Try again in a moment.' };
}

// ── the end ──
const SW = (t, s, run) => { const b = E('button', 'sw'), l = E('label', 'tap', null, E('span', '', null, E('b', '', t), ...s ? [E('small', '', s)] : []), b); b.type = 'button'; b.setAttribute('role', 'switch'); b.setAttribute('aria-checked', 'false'); b.setAttribute('aria-label', t); b.onclick = () => { const on = b.getAttribute('aria-checked') !== 'true'; b.setAttribute('aria-checked', String(on)); tell('flip', { on }); run(on) }; return l };
/// Closing deletes everything on both sides. It asks whether it helped, and only then whether you want to be thanked for it: that is off, and stays off unless you turn it on.
function ending(fixed = '') {
  if (!S?.talk || S.talk.over || closing) return; let want = false, old = false; const yes = button('', 'Yes, it’s fixed', () => pick('yes')), no = button('', 'No', () => pick('no')), nick = E('input'), bad = E('p', 'say1'), opt = E('div', 'opt'), who = E('div');
  nick.placeholder = 'Nickname'; nick.maxLength = 24; nick.spellcheck = false; nick.autocomplete = 'off'; nick.setAttribute('aria-label', 'Nickname');
  const fold = (e, on) => { if (on === !!e.isOn) return; e.isOn = on; const h = e.scrollHeight; e.style.height = on ? h + 'px' : '0'; if (!CALM) play(e, [{ height: (on ? 0 : h) + 'px', opacity: on ? 0 : 1 }, { height: (on ? h : 0) + 'px', opacity: on ? 1 : 0 }], SOFT).onfinish = () => { if (e.isOn) e.style.height = 'auto' }; else if (on) e.style.height = 'auto' };
  who.className = 'opt'; who.append(nick, SW('I’m 16 or older', '', on => { old = on; check() })); who.style.height = '0'; opt.append(SW('Thank me on the website', 'Everybody can read your nickname and what you helped with. You can take it off again at any time.', on => { want = on; fold(who, on); check(); if (on) nick.focus() }), who); opt.style.height = '0';
  const b = button('primary', 'Close and delete', () => { b.disabled = true; b.textContent = 'Deleting…'; bad.textContent = ''; closing = true; tell('close', { fixed, ...thank() ? { nick: nick.value.trim(), old } : {} }) }), thank = () => want && fixed === 'yes', check = () => { b.disabled = thank() && (!old || nick.value.trim().length < 2) }, pick = k => { fixed = fixed === k ? '' : k; yes.setAttribute('aria-checked', String(fixed === 'yes')); no.setAttribute('aria-checked', String(fixed === 'no')); fold(opt, fixed === 'yes' && S.way === 'mine' && !['waiting', 'shown'].includes(S.thanks?.is)); tell('tick'); check() }; nick.oninput = check; for (const x of [yes, no]) x.setAttribute('role', 'radio');
  const off = sheet(E('h2', '', 'Did that fix it?'), E('p', '', 'Closing deletes every message and picture on both sides, right away.'), E('div', 'pair', null, yes, no), opt, bad, E('div', 'acts', null, b, button('quiet', 'Keep the chat', () => off()))); const first = fixed; fixed = ''; if (first) pick(first);
  globalThis.finished = async is => {
    if (is !== 'ok') { closing = false; b.disabled = false; b.textContent = 'Close and delete'; bad.textContent = is === 'name' ? 'That name doesn’t work. Take 2 to 24 letters or numbers.' : 'That didn’t get through, so nothing is deleted yet. Try again.'; return }
    off(); await wait(CALM ? 0 : 190); const thanked = thank(); tell('dust'); await finish('Everything is deleted', thanked ? 'Here and on the server. Your nickname goes on the Thanks page once the owner has looked at it.' : 'Here and on the server. Thank you for writing.', true); closing = false;
  };
}
async function finish(title, text, dust) {
  if (ended) return; ended = E('div', 'over', null, E('h2', '', title), E('p', '', text), E('div', 'btns', null, button('', 'New chat', () => { const e = ended; ended = null; faced.clear(); fresh.clear(); dropped.clear(); pics.clear(); asked.clear(); about = ''; T.whole(); T.set([], { first: true }); tell('new'); if (S) S.talk = null; form.inert = false; fade(e).then(() => { mode(); extras(); box.focus() }) })));
  closing = true; form.inert = true; if (open) drawer(false); if (start) { fade(start); start = null } if (dust) await T.crumble(); T.whole(); fresh.clear(); T.set([], { first: true }); $('msgs').style.visibility = 'hidden'; more.remove(); $('stage').append(ended); rise([...ended.children], 16, 50); closing = false;
}
can(); extras(); box.placeholder = 'Message'; Promise.race([Promise.all([430, 590].map(w => document.fonts.load(w + ' 15px Aphelion'))), wait(400)]).finally(() => tell('open')); const from = location.hash.slice(1); const once = setInterval(() => { if (!S) return; clearInterval(once); from === 'site' ? begin('site') : box.focus() }, 30);
