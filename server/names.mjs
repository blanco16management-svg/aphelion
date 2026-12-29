// Which names that people already have would be turned away today. It only lists them, you decide:
// npx wrangler d1 execute aphelion-names --remote --json --command "SELECT name FROM people" | node names.mjs
import { rude } from './words.js';
let all = ''; for await (const c of process.stdin) all += c;
const found = [...all.matchAll(/"name":\s*"([a-z0-9_]+)"/g)].map(m => m[1]).filter(rude);
console.log(found.length ? found.map(n => '@' + n).join('\n') : 'None.');
