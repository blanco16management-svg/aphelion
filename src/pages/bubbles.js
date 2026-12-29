// The bubbles of the chat and how they move. The same as in the owner’s panel (admin/page/bubbles.js of the website), where it comes from.
// No packages. Whatever people wrote is put on the page with textContent, so words stay words and never become part of the page.
const E = (tag, cls = '', text, ...kids) => { const e = document.createElement(tag); if (cls) e.className = cls; if (text != null) e.textContent = text; e.append(...kids); return e };

// ── springs ──
/// d: how long one swing takes, b: how much it bounces. The browser gets the whole curve at once and moves things by itself, so it stays smooth while the page works.
const CAN = globalThis.CSS?.supports?.('transition-timing-function', 'linear(0,1)');
function curve(d, b = 0) {
  const w = 2 * Math.PI / d, z = 1 - b, q = w * Math.sqrt(Math.max(1e-6, 1 - z * z)), at = t => 1 - Math.exp(-z * w * t) * (Math.cos(q * t) + z * w / q * Math.sin(q * t));
  let end = 0; for (let t = 0; t < 4; t += 1 / 120) if (Math.abs(1 - at(t)) > .0015) end = t; end += 1 / 60;
  const n = Math.ceil(end * 48); return { at, end, duration: end * 1000, easing: CAN ? `linear(${Array.from({ length: n + 1 }, (_, i) => i === n ? 1 : +at(i / n * end).toFixed(4)).join()})` : 'cubic-bezier(.2,.9,.25,1)' };
}
/// What you can answer a message with in one press.
const FACES = ['❤️', '👍', '😂', '😮', '😢', '🎉'];
const MOVE = curve(.42, .22), POP = curve(.44, .32), SOFT = curve(.4, 0);
const play = (e, frames, c = MOVE, more = {}) => e.animate(frames, { duration: c.duration, easing: c.easing, ...more });
const mix = (a, b, t) => a + (b - a) * t, clamp = (v, a = 0, b = 1) => v < a ? a : v > b ? b : v, step = (a, b, v) => { v = clamp((v - a) / (b - a)); return v * v * (3 - 2 * v) };
const rgb = s => (s.match(/[\d.]+/g) || [0, 0, 0]).slice(0, 3).map(Number), tone = (a, b, t) => `rgb(${a.map((v, i) => Math.round(mix(v, b[i], t)))})`;
/// One to three emoji on their own are large and need no bubble.
const emoji = s => { s = s.trim(); if (!s || s.length > 40 || !/^(?:\p{Extended_Pictographic}|\p{Emoji_Component}|\s)+$/u.test(s) || !/\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(s)) return 0; const n = [...new Intl.Segmenter().segment(s.replace(/\s/g, ''))].length; return n <= 3 ? n : 0 };
const clock = d => d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
const day = t => { const d = new Date(t * 1000), x = new Date, y = new Date(+x - 864e5); return (d.toDateString() === x.toDateString() ? 'Today' : d.toDateString() === y.toDateString() ? 'Yesterday' : d.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'short' })) + ' ' + clock(d) };

// ── the list ──
/// box: what scrolls. fill(n): what stands in a message, as { is: 'bubble' | 'card' | 'pic' | 'bare' | 'line', cls, nodes, info }. under(n): the small line below it.
/// menu(n): what you can do with it, as { ic, words, run, bad }. icon(ic): the sign for it. faces: what you can answer it with in one press, and react(n, face) what happens then; the same one again takes it back.
/// quote(n): what it answers, as { text, mid }. reply(n): you want to answer exactly this one.
/// A message is { mid, mine, at, state, v, marks }: v is anything that changes when it has to be drawn again, marks: { mine, theirs }, the faces on it.
function talk(box, { fill, under = () => null, menu = () => [], icon = () => '', faces = [], react, quote = () => null, reply, calm = false, head }) {
  const flow = E('div', 'flow'), all = new Map(), of = new WeakMap; box.append(flow); if (head) flow.append(head);
  const dots = E('div', 'msg turn'); dots.append(E('div', 'bub dots', null, E('i'), E('i'), E('i'))); dots.setAttribute('aria-label', 'Writing');
  /// Where the bottom is. A bubble on its way counts for scrollHeight, so that one is too large while something moves.
  const end = () => Math.max(0, flow.offsetTop + flow.offsetHeight - box.clientHeight), low = () => end() - box.scrollTop < 80, touch = matchMedia('(pointer:coarse)').matches, place = e => e.offsetTop - box.scrollTop;
  /// Whatever fn changes, everything on the screen slides to its new place instead of jumping there. Several at once add up.
  function change(fn, down) {
    const stick = down || low(), H = box.clientHeight, Y = box.getBoundingClientRect().top, was = calm ? [] : [...flow.children].map(e => [e, place(e)]).filter(([e, y]) => y < H + 40 && y + e.offsetHeight > -40), r = fn(); if (stick) box.scrollTop = end(); const up = Y - box.getBoundingClientRect().top;
    for (const [e, y] of was) if (e.isConnected) { const d = clamp(y + up - place(e), -H, H); if (Math.abs(d) > .5) play(e, [{ transform: `translateY(${d}px)` }, { transform: 'translateY(0)' }], MOVE, { composite: 'add' }) }
    near = low(); tell(); return r;
  }
  /// A bubble is as wide as its longest line, not as wide as it could have been.
  function snug() {
    const w = box.clientWidth, l = []; if (!w) return;
    for (const it of all.values()) if (it.wide !== w && it.el.isConnected) { it.wide = w; const e = it.is === 'bubble' && !it.quoted ? it.bub : it.is === 'pic' ? it.bub.querySelector('.txt') : null; if (e) { e.style.width = ''; l.push(e) } }
    const r = document.createRange(), to = l.map(e => { r.selectNodeContents(e.firstChild); const q = [...r.getClientRects()], z = e.offsetWidth / (e.getBoundingClientRect().width || 1); return new Set(q.map(x => Math.round(x.top))).size > 1 ? Math.ceil((Math.max(...q.map(x => x.right)) - Math.min(...q.map(x => x.left))) * z + 1) + 30 : 0 }), tall = l.map(e => e.offsetHeight);
    l.forEach((e, i) => { if (to[i]) e.style.width = to[i] + 'px' }); const now = l.map(e => e.offsetHeight); l.forEach((e, i) => { if (now[i] !== tall[i]) e.style.width = '' });
  }
  let near = true, missed = 0;
  /// Further up, a button brings you back to the newest, and says how many came in the meantime.
  const down = E('button', 'down'), count = E('span'); down.type = 'button'; { const N = 'http://www.w3.org/2000/svg', v = document.createElementNS(N, 'svg'), q = document.createElementNS(N, 'path'); v.setAttribute('viewBox', '0 0 20 20'); q.setAttribute('d', 'M10 4.4V15.4M5.2 10.6L10 15.4L14.8 10.6'); for (const [k, x] of [['fill', 'none'], ['stroke', 'currentColor'], ['stroke-width', 1.9], ['stroke-linecap', 'round'], ['stroke-linejoin', 'round']]) q.setAttribute(k, x); v.append(q); down.append(v, count) }; down.setAttribute('aria-label', 'To the newest message'); const deep = E('div', 'deep', null, down); down.onclick = e => { e.stopPropagation(); glide() };
  const tell = () => { const on = !low() && all.size > 0; if (!on) missed = 0; count.textContent = missed ? missed + ' new' : ''; down.classList.toggle('news', missed > 0); down.classList.toggle('on', on); down.tabIndex = on ? 0 : -1 };
  function glide() { const a = box.scrollTop, b = end(); if (calm || b - a < 2) { box.scrollTop = b; return } const from = Math.max(a, b - 1.6 * box.clientHeight), t0 = performance.now(), c = SOFT; let was = -1; const go = now => { const k = Math.min(1, (now - t0) / 460); if (was >= 0 && Math.abs(box.scrollTop - was) > 3) return; box.scrollTop = from + (end() - from) * c.at(k * c.end); was = box.scrollTop; if (k < 1) requestAnimationFrame(go) }; go(t0) }
  box.after(deep); tell(); box.addEventListener('scroll', () => { near = low(); tell() }, { passive: true }); const again = () => { snug(); if (near) box.scrollTop = end(); tell() }; new ResizeObserver(again).observe(box); new ResizeObserver(() => { if (near && !held) box.scrollTop = end(); tell() }).observe(flow); document.fonts?.load(`430 15px ${getComputedStyle(box).fontFamily}`).then(() => { all.forEach(i => { i.wide = 0 }); again() }).catch(() => {});
  function make(n) {
    const it = { n, el: E('div', 'msg' + (n.mine ? ' mine' : '')), day: E('div', 'day'), bub: E('div', 'bub'), info: E('div', 'info'), under: E('div', 'under') };
    it.el.append(it.day, it.bub, it.info, it.under); all.set(n.mid, it); of.set(it.el, it); draw(it); return it;
  }
  function draw(it) {
    const { n } = it, f = fill(n); it.wide = 0; it.is = f.is; it.v = n.v; it.el.classList.toggle('line', f.is === 'line'); it.bub.className = ['bub', f.is, f.cls || '', it.bub.classList.contains('flies') ? 'flies' : ''].filter(Boolean).join(' '); it.bub.replaceChildren(...f.nodes); it.info.textContent = f.info || ''; it.quoted = false; it.tag = null; it.mk = '';
    const a = f.is === 'line' ? null : quote(n); if (a) { const b = E('button', 'quote', a.text); b.type = 'button'; b.setAttribute('aria-label', 'Answers: ' + a.text); b.onclick = e => { e.stopPropagation(); if (a.mid) T.show(a.mid) }; it.quoted = f.is === 'bubble'; it.bub.classList.toggle('quoted', it.quoted); it.quoted ? it.bub.prepend(b) : it.bub.before(b); it.over?.remove(); it.over = it.quoted ? null : b } else { it.over?.remove(); it.over = null }
    // Beside it while the mouse is on it: answer it, or everything else.
    it.menu = null; if (f.is !== 'line' && !touch && (reply || react || menu(n).length)) { const b = (ic, words, run) => { const b = E('button', '', null, icon(ic)); b.type = 'button'; b.title = words; b.setAttribute('aria-label', words); b.onclick = e => { e.stopPropagation(); run() }; return b }; it.menu = E('div', 'menu', null, ...reply && n.state === 'there' ? [b('reply', 'Reply', () => reply(n))] : [], b(react ? 'smile' : 'menu', 'React and more', () => hold(it))); it.bub.append(it.menu) }
    it.bub.title = clock(new Date(n.at * 1000)); const live = it.live; it.live = false; mark(it); it.live = live;
  }
  /// The faces on a message: a small shape on its lower corner.
  function mark(it) {
    const m = it.is === 'line' ? null : it.n.marks, l = [m?.theirs, m?.mine].filter(Boolean), k = l.join(); if (k === it.mk) return; const was = it.mk; it.mk = k; it.el.classList.toggle('marked', l.length > 0);
    if (!l.length) { const t = it.tag; it.tag = null; if (t) calm ? t.remove() : t.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'scale(.3)' }], { duration: 130, easing: 'ease-in', fill: 'forwards' }).onfinish = () => t.remove(); return }
    const t = E('span', 'tag', null, ...[...new Set(l)].map(x => E('span', '', x))); t.setAttribute('aria-label', 'Reactions: ' + l.join(' ')); it.tag?.remove(); it.tag = t; it.bub.append(t); if (react) { t.classList.add('can'); t.onclick = e => { e.stopPropagation(); if (m.mine) react(it.n, m.mine); else hold(it) } }
    if (!calm && it.live) { play(t, [{ transform: `scale(${was ? .7 : 0}) rotate(${was ? 0 : -24}deg)` }, { transform: 'none' }], curve(.46, .42)); }
  }

  // ── what you can do with a message ──
  let held = null;
  /// The rest steps back, faces stand above it, and what else there is below it.
  function hold(it) {
    held?.(true); if (it.going || it.n.state === 'going') return; const { n } = it, acts = [...reply && n.state === 'there' ? [{ ic: 'reply', words: 'Reply', run: () => reply(n) }] : [], ...menu(n)], ok = react && n.state === 'there', focus = document.activeElement; if (!acts.length && !ok) return;
    const row = E('div', 'faces'), list = E('div', 'do1'), back = E('div', 'held1', null, ...ok ? [row] : [], ...acts.length ? [list] : []), shut = quick => { if (held !== shut) return; held = null; removeEventListener('keydown', key, true); box.classList.remove('held'); it.el.classList.remove('up'); box.removeEventListener('scroll', gone); back.style.pointerEvents = 'none'; if (calm || quick === true) return back.remove(); for (const e of back.children) e.animate([{ opacity: 1, transform: 'none' }, { opacity: 0, transform: 'scale(.88)' }], { duration: 120, easing: 'ease-in', fill: 'forwards' }); setTimeout(() => back.remove(), 120); if (focus?.isConnected) focus.focus({ preventScroll: true }) }, gone = () => shut();
    for (const f of ok ? faces : []) { const b = E('button', n.marks?.mine === f ? 'on' : '', f); b.type = 'button'; b.setAttribute('aria-label', 'React with ' + f); b.setAttribute('aria-pressed', String(n.marks?.mine === f)); b.onclick = () => { shut(); react(n, f) }; row.append(b) }
    for (const a of acts) { const b = E('button', a.bad ? 'bad' : '', null, icon(a.ic), a.words); b.type = 'button'; b.onclick = () => { shut(); a.run() }; list.append(b) }
    const key = e => { const l = [...back.querySelectorAll('button')], i = l.indexOf(document.activeElement), d = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key]; if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); shut() } else if (d) { e.preventDefault(); e.stopPropagation(); l[(i + d + l.length) % l.length].focus() } else if (e.key === 'Tab') { e.preventDefault(); l[(i + (e.shiftKey ? -1 : 1) + l.length) % l.length].focus() } };
    held = shut; back.onpointerdown = e => { if (e.target === back) { e.preventDefault(); shut() } }; back.oncontextmenu = e => e.preventDefault(); addEventListener('keydown', key, true); document.body.append(back); box.classList.add('held'); it.el.classList.add('up'); setTimeout(() => box.addEventListener('scroll', gone, { passive: true }), 60);
    const q = it.bub.getBoundingClientRect(), Q = box.getBoundingClientRect(), w1 = row.offsetWidth, h1 = ok ? row.offsetHeight + 8 : 0, w2 = list.offsetWidth, h2 = acts.length ? list.offsetHeight + 8 : 0, side = w => clamp(n.mine ? q.right - w : q.left, Math.max(8, Q.left + 8), Math.min(innerWidth, Q.right) - w - 8), top = Math.max(8, Q.top), end = innerHeight - 10;
    let y = Math.max(top, q.top - h1), z = q.bottom + 8 + (n.marks?.mine || n.marks?.theirs ? 10 : 0); if (z + h2 - 8 > end) z = Math.max(y + h1, end - h2 + 8); Object.assign(row.style, { left: side(w1) + 'px', top: y + 'px', transformOrigin: `${n.mine ? '88%' : '12%'} 100%` }); Object.assign(list.style, { left: side(w2) + 'px', top: z + 'px', transformOrigin: `${n.mine ? '92%' : '8%'} 0` });
    if (!calm) { for (const e of back.children) { e.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 100 }); play(e, [{ transform: 'scale(.5)' }, { transform: 'none' }], curve(.36, .24)) } [...row.children].forEach((b, i) => play(b, [{ transform: 'translateY(16px) scale(.3)' }, { transform: 'none' }], POP, { delay: 26 * (n.mine ? row.children.length - 1 - i : i), fill: 'backwards' })) }
    back.querySelector('button').focus({ preventScroll: true });
  }
  const under1 = e => { const m = e.target.closest?.('.msg'), it = m && of.get(m); return it && it.is !== 'line' && it.bub.contains(e.target) ? it : null };
  box.addEventListener('contextmenu', e => { const it = under1(e); if (it && (touch || !String(getSelection()))) { e.preventDefault(); hold(it) } });
  /// Who stands next to whom: the time above, the tail at the last one, the space between two sides.
  function group() {
    const l = [...flow.children].map(e => of.get(e)).filter(i => i && all.has(i.n.mid));
    l.forEach((it, i) => {
      const b = l[i - 1], a = l[i + 1], fresh = !b || it.n.at - b.n.at > 3600, last = !a || a.n.mine !== it.n.mine || a.is === 'line' || a.n.at - it.n.at > 3600; it.el.classList.toggle('tail', last); it.el.classList.toggle('turn', !fresh && (b.n.mine !== it.n.mine || b.is === 'line'));
      const d = fresh ? day(it.n.at) : ''; if (it.day.textContent !== d) it.day.textContent = d; const u = under(it.n, last), k = u?.tagName === 'SPAN' ? u.textContent : null; if (k == null || k !== it.uk) { const had = it.under.childElementCount; it.under.replaceChildren(...u ? [u] : []); if (u && !had && it.live && !calm) play(u, [{ opacity: 0, transform: 'translateY(-6px)' }, { opacity: 1, transform: 'none' }], SOFT) } it.uk = k; it.live = true;
    }); snug();
  }
  /// It grows out of its tail.
  const pop = it => { if (calm) return; const s = it.is === 'line' ? .8 : .28; it.bub.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 130, easing: 'ease-out' }); play(it.bub, [{ transform: `scale(${s})` }, { transform: 'scale(1)' }], POP) };
  /// The dots turn into what was being written: it opens from their size to its own. Its words come out from under a cover in the color of the bubble:
  /// if they were see-through themselves for a moment, WebKit would leave every emoji in them see-through.
  const grow = (it, w, h) => { if (calm || it.is !== 'bubble') return pop(it); const r = '19px'; play(it.bub, [{ clipPath: `inset(calc(100% - ${h}px) calc(100% - ${w}px) -1px -8px round ${r})` }, { clipPath: `inset(-1px -1px -1px -8px round ${r})` }], curve(.4, .06)); it.bub.classList.add('opens'); it.bub.animate([{ opacity: 1 }, { opacity: 1, offset: .25 }, { opacity: 0 }], { duration: 300, easing: 'ease-out', fill: 'forwards', pseudoElement: '::before' }).onfinish = e => { it.bub.classList.remove('opens'); e.target.cancel() } };
  const T = {
    box, down: glide, low, change, get size() { return all.size }, has: mid => all.has(mid),
    /// The list as it is now. first: it was not there a moment ago, so nothing in it is new.
    set(list, { typing = false, first = false } = {}) {
      const dot = dots.on && dots.isConnected ? [dots.firstChild.offsetWidth, dots.firstChild.offsetHeight] : null, keep = new Set(list.map(n => n.mid)), gone = [...all.values()].filter(i => !keep.has(i.n.mid) && !i.going), fresh = [];
      change(() => {
        for (const n of list) { let it = all.get(n.mid); if (!it) { it = make(n); fresh.push(it) } else { it.n = n; if (it.v !== n.v) draw(it); else mark(it) } }
        // What was already here keeps its place; the rest goes where it belongs.
        let at = head || null; for (const n of list) { const e = all.get(n.mid).el, want = at ? at.nextSibling : flow.firstChild; let w = want; while (w && of.has(w) && !keep.has(of.get(w).n.mid)) w = w.nextSibling; if (w !== e) flow.insertBefore(e, w); at = e }
        if (typing) flow.append(dots); else dots.remove(); group();
      }, first);
      if (typing && !dots.on && !calm) play(dots.firstChild, [{ transform: 'scale(.28)' }, { transform: 'scale(1)' }], POP); dots.on = typing;
      if (!first) { const one = dot && !typing && fresh.find(i => !i.n.mine); fresh.forEach(i => i === one ? grow(i, ...dot) : pop(i)); if (!low()) missed += fresh.filter(i => !i.n.mine).length } if (gone.length) T.away(gone.map(i => i.n.mid)); tell(); return first ? 0 : fresh.filter(i => !i.n.mine).length;
    },
    /// What you wrote flies out of from (a rectangle with its colors) and becomes its bubble on the way.
    send(n, from, before = () => {}) { const it = change(() => { before(); const it = make(n); flow.insertBefore(it.el, dots.isConnected ? dots : null); group(); return it }, true); if (it.is === 'bare' || !from || calm) pop(it); else if (it.is === 'pic') lift(it, from); else fly(it, from) },
    again() { change(() => { for (const it of all.values()) if (it.v !== it.n.v) draw(it); else mark(it); group() }) },
    /// Goes to a message and lights it up for a moment.
    show(mid) { const it = all.get(mid); if (!it) return; const y = it.el.offsetTop - box.clientHeight / 2 + it.el.offsetHeight / 2; box.scrollTo({ top: y, behavior: calm ? 'auto' : 'smooth' }); if (!calm) setTimeout(() => play(it.bub, [{ transform: 'scale(1)' }, { transform: 'scale(1.05)' }, { transform: 'scale(1)' }], curve(.6, .1)), Math.abs(box.scrollTop - y) > 40 ? 320 : 0) },
    shut: () => held?.(),
    /// These fall apart, and the rest closes the gap.
    async away(mids) { const l = mids.map(m => all.get(m)).filter(i => i && !i.going); l.forEach(i => { i.going = true }); if (!calm) { dust(l.map(i => i.el), 50); await new Promise(r => setTimeout(r, 430)) } change(() => { for (const i of l) { i.el.remove(); all.delete(i.n.mid) } group() }) },
    /// The whole chat, the newest first.
    async crumble() { const l = [...flow.children].reverse().filter(e => { const y = place(e); return y < box.clientHeight && y + e.offsetHeight > 0 }); all.forEach(i => { i.going = true }); if (calm) return; await dust(l, 46) },
    whole() { all.forEach(i => { i.going = false }); [...flow.children].forEach(e => { e.style.visibility = '' }) },
  };

  // ── the flight ──
  const X = curve(.36, .12), Y = curve(.46, .24);
  function fly(it, from) {
    const { bub, el } = it, me = E('div', 'fly' + (it.is === 'card' ? ' card' : '')), shape = E('div', 'fly-shape'), inside = E('div', 'fly-in'), css = getComputedStyle(bub), A = rgb(from.color), B = rgb(css.backgroundColor), a = rgb(from.ink), b = rgb(css.color), t0 = performance.now();
    inside.append(...[...bub.childNodes].filter(x => x !== it.menu).map(x => x.cloneNode(true))); inside.style.width = bub.offsetWidth + .5 + 'px'; inside.style.padding = css.padding; me.append(shape, inside); bub.classList.add('flies'); document.body.append(me);
    const go = now => {
      const t = Math.max(0, now - t0) / 1000, x = X.at(t), y = Y.at(t), c = step(0, .26, t), q = box.getBoundingClientRect(), to = { r: q.left + el.offsetLeft + bub.offsetLeft + bub.offsetWidth, b: q.top + el.offsetTop + bub.offsetTop - box.scrollTop + bub.offsetHeight }, k = Math.min(1, x), w = mix(from.width, bub.offsetWidth, k), h = mix(from.height, bub.offsetHeight, k);
      if (t > Y.end || !bub.isConnected) { bub.classList.remove('flies'); return me.remove() }
      me.style.transform = `translate(${mix(from.right, to.r, x) - w}px,${mix(from.bottom, to.b, y) - h}px)`; me.style.width = w + 'px'; me.style.height = h + 'px'; me.style.setProperty('--tail', c); shape.style.background = tone(A, B, c); inside.style.color = tone(a, b, step(.3, .52, c)); requestAnimationFrame(go);
    }; go(t0);
  }

  /// A picture grows from the small one you were about to send to its place in the list.
  function lift(it, from) {
    const c = it.bub.querySelector('canvas'), t = it.bub.querySelector('.txt'), q = c.getBoundingClientRect(), o = E('canvas', 'fly-pic'); o.width = c.width; o.height = c.height; o.getContext('2d').drawImage(c, 0, 0); Object.assign(o.style, { left: q.left + 'px', top: q.top + 'px', width: q.width + 'px', height: q.height + 'px' }); document.body.append(o); c.style.visibility = 'hidden';
    if (t) { t.style.transformOrigin = '100% 0'; play(t, [{ transform: 'scale(.28)' }, { transform: 'none' }], POP, { delay: 90, fill: 'backwards' }) }
    play(o, [{ transform: `translate(${from.left - q.left}px,${from.top - q.top}px) scale(${from.width / q.width},${from.height / q.height})` }, { transform: 'none' }], curve(.46, .2)).finished.catch(() => {}).then(() => { c.style.visibility = ''; o.remove() });
  }

  // ── the dust ──
  const toss = (x, y) => { const s = Math.sin(x * 127.1 + y * 311.7) * 43758.5453; return s - Math.floor(s) }, soft = (x, y) => { const i = Math.floor(x), j = Math.floor(y); let u = x - i, v = y - j; u = u * u * (3 - 2 * u); v = v * v * (3 - 2 * v); return mix(mix(toss(i, j), toss(i + 1, j), u), mix(toss(i, j + 1), toss(i + 1, j + 1), u), v) };
  const s0 = e => getComputedStyle(e).opacity === '0';
  /// Everything in e, drawn again on a canvas: bubbles, words, icons and pictures.
  function snap(e, K, Q) {
    const r = e.getBoundingClientRect(), pad = 8, w = Math.ceil((r.width + 2 * pad) * K), h = Math.ceil((r.height + 2 * pad) * K), c = document.createElement('canvas'); if (!r.height) return null; c.width = w; c.height = h; const g = c.getContext('2d', { willReadFrequently: true }); g.setTransform(K, 0, 0, K, (pad - r.left) * K, (pad - r.top) * K);
    for (const b of e.querySelectorAll('.bub,.pic>.txt,.do button,.quote,.tag')) { const s = getComputedStyle(b), q = b.getBoundingClientRect(); if (s.backgroundColor === 'rgba(0, 0, 0, 0)' || !q.width) continue; g.fillStyle = s.backgroundColor; g.beginPath(); g.roundRect(q.left, q.top, q.width, q.height, Math.min(parseFloat(s.borderRadius) || 0, q.height / 2)); g.fill();
      if (e.classList.contains('tail') && b.parentElement === e && !b.closest('.pic')) { const m = e.classList.contains('mine'); g.save(); g.translate(m ? q.right - 21 : q.left - 5.5, q.bottom - 20); g.fill(new Path2D(m ? TAIL : TAIL2)); g.restore() } }
    for (const p of e.querySelectorAll('canvas')) { const q = p.getBoundingClientRect(); g.save(); g.beginPath(); g.roundRect(q.left, q.top, q.width, q.height, 18); g.clip(); try { g.drawImage(p, q.left, q.top, q.width, q.height) } catch {} g.restore() }
    for (const v of e.querySelectorAll('svg')) { const q = v.getBoundingClientRect(); if (!q.width || v.closest('.menu') || s0(v)) continue; const s = getComputedStyle(v); g.save(); g.translate(q.left, q.top); g.scale(q.width / 20, q.height / 20); g.fillStyle = g.strokeStyle = s.color; g.lineWidth = 1.8; g.lineCap = g.lineJoin = 'round'; for (const p of v.querySelectorAll('path')) p.classList.contains('line') || p.getAttribute('fill') === 'none' ? g.stroke(new Path2D(p.getAttribute('d'))) : g.fill(new Path2D(p.getAttribute('d')), 'evenodd'); g.restore() }
    const walk = document.createTreeWalker(e, NodeFilter.SHOW_TEXT), range = document.createRange(); g.textBaseline = 'alphabetic';
    for (let t; t = walk.nextNode();) { const p = t.parentElement, s = getComputedStyle(p); if (p.closest('.menu')) continue; g.font = `${s.fontWeight} ${s.fontSize} ${s.fontFamily}`; g.fillStyle = s.color; const up = g.measureText('x').fontBoundingBoxAscent || parseFloat(s.fontSize) * .95;
      for (const m of t.data.matchAll(/\S+/gu)) { const put = (a, z) => { range.setStart(t, a); range.setEnd(t, z); const q = range.getClientRects(); if (q.length > 1 && z - a > 1) { let i = a; for (const ch of t.data.slice(a, z)) { put(i, i + ch.length); i += ch.length } } else if (q[0]) g.fillText(t.data.slice(a, z), q[0].left, q[0].top + up) }; put(m.index, m.index + m[0].length) } }
    return { px: new Uint32Array(g.getImageData(0, 0, w, h).data.buffer), w, h, x: Math.round((r.left - pad - Q.left) * K), y: Math.round((r.top - pad - Q.top) * K), side: e.classList.contains('mine') ? 1 : -1 };
  }
  /// The same as in Aphelion HQ: it begins at the tail, the grains keep their color, drift up on a soft wind and get smaller.
  function dust(els, gap) {
    const Q = box.getBoundingClientRect(), K = Math.min(2, devicePixelRatio || 1), G = Math.round(2.5 * K), W = Math.round(Q.width * K), H = Math.round(Q.height * K), c = E('canvas', 'dust'), LAST = 820; if (!W || !H) return Promise.resolve();
    c.width = W; c.height = H; Object.assign(c.style, { left: Q.left + 'px', top: Q.top + 'px', width: Q.width + 'px', height: Q.height + 'px' }); document.body.append(c);
    const g = c.getContext('2d'), out = g.createImageData(W, H), to = new Uint32Array(out.data.buffer), jobs = els.map((e, i) => ({ e, at: i * Math.max(18, gap - i * 3), cells: null })), t0 = performance.now(), end = jobs.at(-1).at + LAST;
    const prepare = j => { const s = snap(j.e, K, Q); j.e.style.visibility = 'hidden'; if (!s) { j.cells = []; return } const l = []; j.s = s;
      for (let y = 0; y < s.h; y += G) for (let x = 0; x < s.w; x += G) { const p = s.px[Math.min(s.h - 1, y + (G >> 1)) * s.w + Math.min(s.w - 1, x + (G >> 1))]; if (!(p >>> 24)) { let any = 0; for (let v = 0; v < G && y + v < s.h && !any; v += 2) for (let u = 0; u < G && x + u < s.w; u += 2) any ||= s.px[(y + v) * s.w + x + u]; if (!any) continue }
        const X = x / K, Y = y / K, a = toss(X, Y), b = toss(Y + 9, X), far = clamp((s.side > 0 ? s.w - x : x) / Math.max(s.w, 320 * K), 0, 1); l.push([x, y, p, .32 * far + soft(X / 15, Y / 15) * .2, ((soft(X / 26 + 7, Y / 26 + 7) - .32) * 74 * s.side + (a - .5) * 38) * K, (-(20 + 58 * soft(X / 20 + 3, Y / 20 + 3)) + (b - .5) * 34) * K, a, b]) } j.cells = l };
    const dot = (x, y, s, p, al) => { al = (al * (p >>> 24)) | 0; if (al < 3) return; const v = (al << 24 | p & 0xffffff) >>> 0; x |= 0; y |= 0; for (let j = Math.max(0, y); j < Math.min(H, y + s); j++) for (let i = Math.max(0, x); i < Math.min(W, x + s); i++) to[j * W + i] = v };
    return new Promise(done => { const go = now => {
      const t = now - t0; if (t > end) { c.remove(); return done() } to.fill(0);
      for (const j of jobs) { const q = (t - j.at) / LAST; if (q < 0 || q > 1) continue; if (!j.cells) prepare(j); const s = j.s;
        for (const [x, y, p, wait, dx, dy, a, b] of j.cells) { const k = (q * 1.5 - wait) / .92;
          if (k < .1) { const sh = k > 0 ? 1 - k * 10 : 1; for (let v = 0; v < G && y + v < s.h; v++) { const Y = s.y + y + v; if (Y < 0 || Y >= H) continue; for (let u = 0; u < G && x + u < s.w; u++) { const X = s.x + x + u, z = s.px[(y + v) * s.w + x + u]; if (X >= 0 && X < W && z >>> 24) to[Y * W + X] = sh === 1 ? z : ((sh * (z >>> 24) | 0) << 24 | z & 0xffffff) >>> 0 } } if (k <= 0) continue }
          if (k < 1) { const f = k * k, S = Math.max(1, Math.round(G * mix(.92, .2, step(0, .85, k)) * (.75 + .5 * b))); dot(s.x + x + dx * f + (G - S) / 2, s.y + y + dy * f + (G - S) / 2, S, p, 1 - step(.42 + .4 * a, 1, k)) } } }
      g.putImageData(out, 0, 0); requestAnimationFrame(go) }; go(t0) });
  }

  // ── on a phone: hold a message for everything, tap it twice for a heart, pull it to the right to answer it ──
  if (touch) {
    let t = 0, it = null, x0 = 0, y0 = 0, last = [null, 0], pull = 0, on = false; const sign = E('div', 'pull', null, icon('reply')), stop = () => { clearTimeout(t); t = 0 };
    const end = () => { stop(); if (on && it) { const { el } = it, was = pull; el.style.transform = ''; if (!calm) play(el, [{ transform: `translateX(${was}px)` }, { transform: 'none' }], curve(.4, .24)); sign.remove(); if (was >= 52) reply(it.n) } on = false; pull = 0; it = null };
    box.addEventListener('touchstart', e => { it = e.touches.length === 1 ? under1(e) : null; if (!it) return; x0 = e.touches[0].clientX; y0 = e.touches[0].clientY; const me = it; t = setTimeout(() => { t = 0; navigator.vibrate?.(8); it = null; hold(me) }, 380) }, { passive: true });
    box.addEventListener('touchmove', e => { if (!it) return; const dx = e.touches[0].clientX - x0, dy = e.touches[0].clientY - y0; if (Math.hypot(dx, dy) > 9) stop(); if (!on && reply && it.n.state === 'there' && dx > 12 && dx > 1.8 * Math.abs(dy)) { on = true; it.el.append(sign) } if (!on) { if (Math.abs(dy) > 12) it = null; return } e.preventDefault(); const was = pull; pull = dx < 64 ? Math.max(0, dx) * .92 : 59 + (dx - 64) * .16; it.el.style.transform = `translateX(${pull}px)`; const k = clamp(pull / 52); sign.style.opacity = k; sign.style.transform = `translateY(-50%) scale(${.5 + .5 * k})`; if (was < 52 && pull >= 52) navigator.vibrate?.(6) }, { passive: false });
    box.addEventListener('touchend', () => { if (it && t && !on && react && it.n.state === 'there') { const now = performance.now(); if (last[0] === it && now - last[1] < 300) { react(it.n, faces[0]); last = [null, 0] } else last = [it, now] } end() }); box.addEventListener('touchcancel', end);
  }

  // ── on a phone the bubbles hang a little behind your finger ──
  if (!calm && matchMedia('(pointer:coarse)').matches) {
    let y0 = 0, lag = 0, near = 0, held = false, on = false, last = 0; const list = () => [...flow.children].filter(e => { const y = place(e); return y < box.clientHeight + 60 && y + e.offsetHeight > -60 });
    box.addEventListener('touchstart', e => { held = true; near = e.touches[0].clientY - box.getBoundingClientRect().top; last = box.scrollTop }, { passive: true }); box.addEventListener('touchmove', e => { near = e.touches[0].clientY - box.getBoundingClientRect().top }, { passive: true }); for (const n of ['touchend', 'touchcancel']) box.addEventListener(n, () => { held = false }, { passive: true });
    const go = () => { lag *= .86; const l = list(), H = box.clientHeight; if (Math.abs(lag) < .15) { on = false; for (const e of flow.children) e.style.translate = ''; return } for (const e of l) e.style.translate = `0 ${(lag * clamp(Math.abs(place(e) + e.offsetHeight / 2 - near) / H, 0, 1)).toFixed(2)}px`; requestAnimationFrame(go) };
    box.addEventListener('scroll', () => { y0 = box.scrollTop - last; last = box.scrollTop; if (!held && !on || Math.abs(y0) > 160) return; lag = clamp(lag + y0 * .42, -42, 42); if (!on) { on = true; requestAnimationFrame(go) } }, { passive: true });
  }
  return T;
}
/// The small tail at the last bubble of a group, 26.5 by 20: for yours, and for theirs.
const TAIL = 'M0 20C7.7 20 12.5 18.4 16 15.4C18.8 18.2 22.6 19.9 26.5 20C23 17.6 21 13.6 21 9V0H2Z', TAIL2 = 'M26.5 20C18.8 20 14 18.4 10.5 15.4C7.7 18.2 3.9 19.9 0 20C3.5 17.6 5.5 13.6 5.5 9V0H24.5Z';

// ── pictures ──
/// A picture that was locked is only ever drawn on a canvas. That way it can't be anything but a picture.
async function shot(bytes, most = 1600) { const b = await createImageBitmap(new Blob([bytes])), k = Math.min(1, most / Math.max(b.width, b.height)), c = document.createElement('canvas'); c.width = Math.max(1, Math.round(b.width * k)); c.height = Math.max(1, Math.round(b.height * k)); c.getContext('2d').drawImage(b, 0, 0, c.width, c.height); b.close(); return c }
/// It grows out of its bubble until it fills the window, and goes back into it.
function enlarge(c, calm) {
  const back = E('div', 'large'), big = document.createElement('canvas'); big.width = c.width; big.height = c.height; big.getContext('2d').drawImage(c, 0, 0); back.append(big); back.tabIndex = -1; back.setAttribute('role', 'dialog'); back.setAttribute('aria-label', 'Picture. Press Escape to close'); document.body.append(back);
  const W = innerWidth - 32, H = innerHeight - 32, k = Math.min(W / c.width, H / c.height, 1.6), w = c.width * k, h = c.height * k; Object.assign(big.style, { width: w + 'px', height: h + 'px' }); const from = () => { const r = c.getBoundingClientRect(); return `translate(${r.left + r.width / 2 - innerWidth / 2}px,${r.top + r.height / 2 - innerHeight / 2}px) scale(${r.width / w},${r.height / h})` };
  c.style.visibility = 'hidden'; back.focus({ preventScroll: true }); if (!calm) { play(big, [{ transform: from() }, { transform: 'none' }], curve(.42, .14)); back.animate([{ backgroundColor: 'rgb(8 9 10/0)' }, { backgroundColor: 'rgb(8 9 10/.94)' }], { duration: 260, easing: 'ease-out' }) }
  let shut = false; const close = async () => { if (shut) return; shut = true; removeEventListener('keydown', key, true); if (!calm) { back.animate([{ backgroundColor: 'rgb(8 9 10/.94)' }, { backgroundColor: 'rgb(8 9 10/0)' }], { duration: 240, fill: 'forwards' }); await play(big, [{ transform: 'none' }, { transform: from() }], curve(.36, 0), { fill: 'forwards' }).finished.catch(() => {}) } c.style.visibility = ''; back.remove() };
  const key = e => { if (e.key === 'Escape') { e.stopPropagation(); e.preventDefault(); close() } }; addEventListener('keydown', key, true); back.onclick = close; return close;
}
/// Above where you write: which message you are answering.
const answers = (text, x, off) => { const b = E('button', '', null, x), e = E('div', 're', null, E('span', '', text), b); b.type = 'button'; b.setAttribute('aria-label', 'Don’t answer this one'); b.onclick = ev => { ev.stopPropagation(); off() }; return e };
