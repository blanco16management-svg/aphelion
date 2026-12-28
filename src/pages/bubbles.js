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
const MOVE = curve(.42, .22), POP = curve(.44, .32), SOFT = curve(.4, 0);
const play = (e, frames, c = MOVE, more = {}) => e.animate(frames, { duration: c.duration, easing: c.easing, ...more });
const mix = (a, b, t) => a + (b - a) * t, clamp = (v, a = 0, b = 1) => v < a ? a : v > b ? b : v, step = (a, b, v) => { v = clamp((v - a) / (b - a)); return v * v * (3 - 2 * v) };
const rgb = s => (s.match(/[\d.]+/g) || [0, 0, 0]).slice(0, 3).map(Number), tone = (a, b, t) => `rgb(${a.map((v, i) => Math.round(mix(v, b[i], t)))})`;
/// One to three emoji on their own are large and need no bubble.
const emoji = s => { s = s.trim(); if (!s || s.length > 40 || !/^(?:\p{Extended_Pictographic}|\p{Emoji_Component}|\s)+$/u.test(s) || !/\p{Extended_Pictographic}|\p{Regional_Indicator}/u.test(s)) return 0; const n = [...new Intl.Segmenter().segment(s.replace(/\s/g, ''))].length; return n <= 3 ? n : 0 };
const clock = d => d.toLocaleTimeString('en-GB', { hour: '2-digit', minute: '2-digit' });
const day = t => { const d = new Date(t * 1000), x = new Date, y = new Date(+x - 864e5); return (d.toDateString() === x.toDateString() ? 'Today' : d.toDateString() === y.toDateString() ? 'Yesterday' : d.toLocaleDateString('en-GB', { weekday: 'long', day: 'numeric', month: 'short' })) + ' ' + clock(d) };

// ── the list ──
/// box: what scrolls. fill(n): what stands in a message, as { is: 'bubble' | 'card' | 'pic' | 'bare' | 'line', cls, nodes, info }. under(n): the small line below it. menu(n): the buttons next to it.
/// A message is { mid, mine, at, state, v }: v is anything that changes when it has to be drawn again.
function talk(box, { fill, under = () => null, menu = () => [], calm = false, head }) {
  const flow = E('div', 'flow'), all = new Map(); box.append(flow); if (head) flow.append(head);
  const dots = E('div', 'msg turn'); dots.append(E('div', 'bub dots', null, E('i'), E('i'), E('i'))); dots.setAttribute('aria-label', 'Writing');
  const low = () => box.scrollHeight - box.scrollTop - box.clientHeight < 80, place = e => e.offsetTop - box.scrollTop;
  /// Whatever fn changes, everything on the screen slides to its new place instead of jumping there. Several at once add up.
  function change(fn, down) {
    const stick = down || low(), H = box.clientHeight, Y = box.getBoundingClientRect().top, was = calm ? [] : [...flow.children].map(e => [e, place(e)]).filter(([e, y]) => y < H + 40 && y + e.offsetHeight > -40), r = fn(); if (stick) box.scrollTop = box.scrollHeight; const up = Y - box.getBoundingClientRect().top;
    for (const [e, y] of was) if (e.isConnected) { const d = clamp(y + up - place(e), -H, H); if (Math.abs(d) > .5) play(e, [{ transform: `translateY(${d}px)` }, { transform: 'translateY(0)' }], MOVE, { composite: 'add' }) }
    return r;
  }
  /// A bubble is as wide as its longest line, not as wide as it could have been.
  function snug() {
    const w = box.clientWidth, l = []; if (!w) return;
    for (const it of all.values()) if (it.wide !== w && it.el.isConnected) { it.wide = w; const e = it.is === 'bubble' ? it.bub : it.is === 'pic' ? it.bub.querySelector('.txt') : null; if (e) { e.style.width = ''; l.push(e) } }
    const r = document.createRange(), to = l.map(e => { r.selectNodeContents(e.firstChild); const q = [...r.getClientRects()], z = e.offsetWidth / (e.getBoundingClientRect().width || 1); return new Set(q.map(x => Math.round(x.top))).size > 1 ? Math.ceil((Math.max(...q.map(x => x.right)) - Math.min(...q.map(x => x.left))) * z + 1) + 30 : 0 }), tall = l.map(e => e.offsetHeight);
    l.forEach((e, i) => { if (to[i]) e.style.width = to[i] + 'px' }); const now = l.map(e => e.offsetHeight); l.forEach((e, i) => { if (now[i] !== tall[i]) e.style.width = '' });
  }
  let near = true; box.addEventListener('scroll', () => { near = low() }, { passive: true }); const again = () => { snug(); if (near) box.scrollTop = box.scrollHeight }; new ResizeObserver(again).observe(box); document.fonts?.load(`430 15px ${getComputedStyle(box).fontFamily}`).then(() => { all.forEach(i => { i.wide = 0 }); again() }).catch(() => {});
  function make(n) {
    const it = { n, el: E('div', 'msg' + (n.mine ? ' mine' : '')), day: E('div', 'day'), bub: E('div', 'bub'), info: E('div', 'info'), under: E('div', 'under') };
    it.el.append(it.day, it.bub, it.info, it.under); all.set(n.mid, it); draw(it); return it;
  }
  function draw(it) {
    const { n } = it, f = fill(n); it.wide = 0; it.is = f.is; it.v = n.v; it.el.classList.toggle('line', f.is === 'line'); it.bub.className = ['bub', f.is, f.cls || '', it.bub.classList.contains('flies') ? 'flies' : ''].filter(Boolean).join(' '); it.bub.replaceChildren(...f.nodes); it.info.textContent = f.info || '';
    const m = menu(n); it.menu?.remove(); it.menu = null; if (m.length) { it.menu = E('div', 'menu', null, ...m); it.bub.append(it.menu) } it.bub.title = clock(new Date(n.at * 1000));
  }
  /// Who stands next to whom: the time above, the tail at the last one, the space between two sides.
  function group() {
    const l = [...flow.children].map(e => [...all.values()].find(i => i.el === e)).filter(Boolean);
    l.forEach((it, i) => {
      const b = l[i - 1], a = l[i + 1], fresh = !b || it.n.at - b.n.at > 3600, last = !a || a.n.mine !== it.n.mine || a.is === 'line' || a.n.at - it.n.at > 3600; it.el.classList.toggle('tail', last); it.el.classList.toggle('turn', !fresh && (b.n.mine !== it.n.mine || b.is === 'line'));
      it.day.textContent = fresh ? day(it.n.at) : ''; const u = under(it.n, last); it.under.replaceChildren(...u ? [u] : []);
    }); snug();
  }
  /// It grows out of its tail.
  const pop = it => { if (calm) return; const s = it.is === 'line' ? .8 : .28; it.bub.animate([{ opacity: 0 }, { opacity: 1 }], { duration: 130, easing: 'ease-out' }); play(it.bub, [{ transform: `scale(${s})` }, { transform: 'scale(1)' }], POP) };
  const T = {
    box, low, change, get size() { return all.size }, has: mid => all.has(mid),
    /// The list as it is now. first: it was not there a moment ago, so nothing in it is new.
    set(list, { typing = false, first = false } = {}) {
      const keep = new Set(list.map(n => n.mid)), gone = [...all.values()].filter(i => !keep.has(i.n.mid) && !i.going), fresh = [];
      change(() => {
        for (const n of list) { let it = all.get(n.mid); if (!it) { it = make(n); fresh.push(it) } else { it.n = n; if (it.v !== n.v) draw(it) } }
        // What was already here keeps its place; the rest goes where it belongs.
        let at = head || null; for (const n of list) { const e = all.get(n.mid).el, want = at ? at.nextSibling : flow.firstChild; let w = want; while (w && [...all.values()].some(i => i.el === w && !keep.has(i.n.mid))) w = w.nextSibling; if (w !== e) flow.insertBefore(e, w); at = e }
        if (typing) flow.append(dots); else dots.remove(); group();
      }, first);
      if (typing && !dots.on && !calm) play(dots.firstChild, [{ transform: 'scale(.28)' }, { transform: 'scale(1)' }], POP); dots.on = typing;
      if (!first) fresh.forEach(pop); if (gone.length) T.away(gone.map(i => i.n.mid)); return first ? 0 : fresh.filter(i => !i.n.mine).length;
    },
    /// What you wrote flies out of from (a rectangle with its colors) and becomes its bubble on the way.
    send(n, from, before = () => {}) { const it = change(() => { before(); const it = make(n); flow.insertBefore(it.el, dots.isConnected ? dots : null); group(); return it }, true); if (it.is === 'bare' || !from || calm) pop(it); else if (it.is === 'pic') lift(it, from); else fly(it, from) },
    again() { change(() => { for (const it of all.values()) if (it.v !== it.n.v) draw(it); group() }) },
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
  /// Everything in e, drawn again on a canvas: bubbles, words, icons and pictures.
  function snap(e, K, Q) {
    const r = e.getBoundingClientRect(), pad = 8, w = Math.ceil((r.width + 2 * pad) * K), h = Math.ceil((r.height + 2 * pad) * K), c = document.createElement('canvas'); if (!r.height) return null; c.width = w; c.height = h; const g = c.getContext('2d', { willReadFrequently: true }); g.setTransform(K, 0, 0, K, (pad - r.left) * K, (pad - r.top) * K);
    for (const b of e.querySelectorAll('.bub,.pic>.txt,.do button')) { const s = getComputedStyle(b), q = b.getBoundingClientRect(); if (s.backgroundColor === 'rgba(0, 0, 0, 0)' || !q.width) continue; g.fillStyle = s.backgroundColor; g.beginPath(); g.roundRect(q.left, q.top, q.width, q.height, Math.min(parseFloat(s.borderRadius) || 0, q.height / 2)); g.fill();
      if (e.classList.contains('tail') && b.parentElement === e && !b.closest('.pic')) { const m = e.classList.contains('mine'); g.save(); g.translate(m ? q.right - 21 : q.left - 5.5, q.bottom - 20); g.fill(new Path2D(m ? TAIL : TAIL2)); g.restore() } }
    for (const p of e.querySelectorAll('canvas')) { const q = p.getBoundingClientRect(); g.save(); g.beginPath(); g.roundRect(q.left, q.top, q.width, q.height, 18); g.clip(); try { g.drawImage(p, q.left, q.top, q.width, q.height) } catch {} g.restore() }
    for (const v of e.querySelectorAll('svg')) { const q = v.getBoundingClientRect(); if (!q.width || v.closest('.menu')) continue; const s = getComputedStyle(v); g.save(); g.translate(q.left, q.top); g.scale(q.width / 20, q.height / 20); g.fillStyle = g.strokeStyle = s.color; g.lineWidth = 1.8; g.lineCap = g.lineJoin = 'round'; for (const p of v.querySelectorAll('path')) p.classList.contains('line') || p.getAttribute('fill') === 'none' ? g.stroke(new Path2D(p.getAttribute('d'))) : g.fill(new Path2D(p.getAttribute('d')), 'evenodd'); g.restore() }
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
