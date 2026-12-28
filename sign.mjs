#!/usr/bin/env node
// The signature on every new version of Aphelion. The app only installs what one of the keys in src/update.rs signed, so somebody
// who gets into the website or the GitHub account still can't send anybody a new version.
//
//   node sign.mjs new [spare]                   makes a key, keeps the secret half in this Mac's keychain and prints the public one
//   node sign.mjs sign VERSION FILE SHA256      signs with it
//   node sign.mjs check VERSION FILE SHA256 SIGNATURE     stops when none of the keys in src/update.rs made this signature
//   node sign.mjs test VERSION FILE SHA256      signs with the test key, which only test builds take
import { createPrivateKey, createPublicKey, generateKeyPairSync, sign, verify } from 'node:crypto';
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
const here = new URL('.', import.meta.url), [what, ...a] = process.argv.slice(2);
const NAME = 'Aphelion update key', stop = why => { console.error(why); process.exit(1) };
const text = ([version, file, sha]) => /^\d+\.\d+\.\d+(-beta\.\d+)?$/.test(version) && /^[\w.-]+$/.test(file) && /^[0-9a-f]{64}$/.test(sha) ? Buffer.from(`aphelion update\n${version}\n${file}\n${sha}\n`) : stop('That is not a version, a file and a checksum.');
// Only the 32 bytes that matter, without the wrapping around them.
const open = raw => createPrivateKey({ key: Buffer.concat([Buffer.from('302e020100300506032b657004220420', 'hex'), Buffer.from(raw, 'base64')]), format: 'der', type: 'pkcs8' });
const openly = raw => createPublicKey({ key: Buffer.concat([Buffer.from('302a300506032b6570032100', 'hex'), Buffer.from(raw, 'base64')]), format: 'der', type: 'spki' });
const half = key => createPublicKey(key).export({ format: 'der', type: 'spki' }).subarray(-32).toString('base64');
const kept = name => { try { return execFileSync('security', ['find-generic-password', '-s', name, '-w'], { stdio: ['ignore', 'pipe', 'ignore'] }).toString().trim() } catch { return '' } };
if (what === 'new') {
  const name = a[0] === 'spare' ? NAME + ' (spare)' : NAME;
  if (kept(name)) stop(`There is a key called "${name}" already. A new one would lock everybody out who has the old half in their app.`);
  const { privateKey } = generateKeyPairSync('ed25519'), raw = privateKey.export({ format: 'der', type: 'pkcs8' }).subarray(-32).toString('base64');
  // Through its standard input, so the secret never stands in a list of running programs.
  execFileSync('security', ['-i'], { input: `add-generic-password -a aphelion -s "${name}" -w "${raw}"\n`, stdio: ['pipe', 'ignore', 'inherit'] });
  if (kept(name) !== raw) stop('The keychain did not keep it.');
  console.log(half(privateKey));
} else if (what === 'sign') {
  const raw = kept(NAME) || stop(`There is no "${NAME}" in this Mac's keychain, or the keychain is locked.`);
  console.log(sign(null, text(a), open(raw)).toString('base64'));
} else if (what === 'check') {
  const keys = [...(readFileSync(new URL('src/update.rs', here), 'utf8').match(/^const KEYS: &\[&str\] = &\[(.*)\];$/m)?.[1] ?? '').matchAll(/"([^"]+)"/g)].map(k => k[1]);
  if (!keys.some(k => verify(null, text(a), openly(k), Buffer.from(a[3] ?? '', 'base64')))) stop('The app would not take this signature.');
} else if (what === 'test') {
  console.log(sign(null, text(a), open(JSON.parse(readFileSync(new URL('test/update-key.json', here))).secret)).toString('base64'));
} else stop('new, sign, check or test');
