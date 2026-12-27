// node test/drag.mjs   Pretend fingers for src/pages/drag.js: what it tells Aphelion, without a browser.
import { readFileSync } from 'node:fs';
const code = readFileSync(new URL('../src/pages/drag.js', import.meta.url), 'utf8').replace('%POST%', '(c,a,v)=>said.push(v)');
function hand({ inside = {}, prevent = false, body = {} } = {}) {
  let now = 1000, jobs = [], id = 0, hear; const said = [], styles = new Map();
  class Element { constructor(s, wide = 1000, room = 0, left = 0) { styles.set(this, { overscrollBehaviorX: 'auto', overflowX: 'visible', direction: 'ltr', ...s }); this.clientWidth = wide; this.scrollWidth = wide + room; this.scrollLeft = left } }
  const root = new Element(body.html || {}, 1000, body.room || 0), page = new Element(body.style || {}), it = new Element(inside.style || {}, 400, inside.room || 0, inside.left || 0);
  const w = { innerWidth: 1000, said, Element, document: { scrollingElement: root, body: page }, getComputedStyle: e => styles.get(e), addEventListener: (n, f) => { hear = f }, setTimeout: (f, ms = 0) => (jobs.push({ at: now + ms, f, id: ++id }), id), clearTimeout: i => { jobs = jobs.filter(j => j.id !== i) } }; w.top = w.window = w;
  new Function(...Object.keys(w), code)(...Object.values(w));
  const until = t => { for (;;) { const j = jobs.filter(j => j.at <= t).sort((a, b) => a.at - b.at)[0]; if (!j) break; jobs.splice(jobs.indexOf(j), 1); now = j.at; j.f() } now = t };
  return { said, wait: ms => until(now + ms), move(dx, dy = 0, more = {}) { hear({ timeStamp: now, deltaX: dx, deltaY: dy, deltaMode: 0, shiftKey: false, ctrlKey: false, defaultPrevented: prevent, composedPath: () => [it, page, root, {}], ...more }); until(now + 16) } };
}
let bad = 0; const check = (name, h, want) => { const s = h.said.map(x => x[0] === 'm' ? 'm' : x[0] === 'b' ? x : x[0]).join('').replace(/m+/g, 'm'); const ok = s === want; if (!ok) bad++; console.log(ok ? 'ok   ' : 'WRONG', name, '|', s, ok ? '' : `instead of ${want}`) };
const roll = (h, d) => { for (let v = d; Math.abs(v) > .6; v *= .93) h.move(Math.round(v)) };
let h = hand(); for (let i = 0; i < 6; i++) h.move(-30); roll(h, -28); h.wait(600); check('a flick to the right goes back', h, 'b1mg');
h = hand(); for (let i = 0; i < 6; i++) h.move(30); roll(h, 28); h.wait(600); check('a flick to the left goes forward', h, 'b-1mg');
h = hand(); for (let i = 0; i < 40; i++) h.move(-7); h.wait(600); check('slow, and let go before half', h, 'b1mc');
h = hand(); for (let i = 0; i < 90; i++) h.move(-7); h.wait(600); check('slow, past half', h, 'b1mg');
h = hand(); for (let i = 0; i < 40; i++) h.move(-7); h.wait(300); for (let i = 0; i < 40; i++) h.move(-7); h.wait(600); check('lies still for a moment and goes on', h, 'b1mg');
h = hand(); for (let i = 0; i < 40; i++) h.move(-8); for (let i = 0; i < 38; i++) h.move(8); h.wait(600); check('there and back again', h, 'b1mc');
h = hand(); for (let i = 0; i < 40; i++) h.move(-3, 20); h.wait(600); check('scrolling down', h, '');
h = hand(); for (let i = 0; i < 10; i++) h.move(0, 20); for (let i = 0; i < 30; i++) h.move(-20, 2); h.wait(600); check('down first, then to the side without a pause', h, '');
h = hand({ inside: { style: { overflowX: 'auto' }, room: 300, left: 200 } }); for (let i = 0; i < 30; i++) h.move(-20); h.wait(600); check('a table that still has room to the left', h, '');
h = hand({ inside: { style: { overflowX: 'auto' }, room: 300, left: 0 } }); for (let i = 0; i < 30; i++) h.move(-20); h.wait(600); check('a table at its left end', h, 'b1mg');
h = hand({ inside: { style: { overscrollBehaviorX: 'contain' } } }); for (let i = 0; i < 30; i++) h.move(-20); h.wait(600); check('a map that wants it for itself', h, '');
h = hand({ prevent: true }); for (let i = 0; i < 30; i++) h.move(-20); h.wait(600); check('a page that handles it itself', h, '');
h = hand({ body: { room: 40, style: { overflowX: 'hidden' } } }); for (let i = 0; i < 30; i++) h.move(20); h.wait(600); check('a page that sticks out but cannot scroll', h, 'b-1mg');
h = hand(); for (let i = 0; i < 4; i++) h.move(-120); h.wait(600); check('a wheel that tilts', h, '');
h = hand(); for (let i = 0; i < 30; i++) h.move(-20, 0, { shiftKey: true }); h.wait(600); check('Shift and the wheel', h, '');
h = hand(); for (let i = 0; i < 30; i++) h.move(-20, 0, { ctrlKey: true }); h.wait(600); check('zooming', h, '');
process.exit(bad ? 1 : 0);
