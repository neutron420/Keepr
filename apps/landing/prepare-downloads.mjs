import { createHash } from 'node:crypto';
import { mkdirSync, readFileSync, readdirSync, writeFileSync, copyFileSync } from 'node:fs';

// Starlight adds the base to navigation, but authored absolute links also need it.
for (const name of readdirSync('public/docs', { recursive: true })) {
  if (!name.endsWith('.html')) continue;
  const path = 'public/docs/' + name;
  const html = readFileSync(path, 'utf8');
  const fixed = html.replace(/href="\/(?=guides\/|overview\/|reference\/|security\/)/g, 'href="/docs/');
  if (fixed !== html) writeFileSync(path, fixed);
}

const setup = 'Keepr_0.1.0_x64-setup.exe';
const dir = 'public/downloads/';
mkdirSync(dir, { recursive: true });
const guide = readFileSync('../../README.md', 'utf8')
  .replace(/\]\((?:\.\/)?docs\//g, '](https://github.com/neutron420/Keepr/blob/main/docs/');
writeFileSync(dir + 'Keepr.md', guide);
copyFileSync('../../target/release/bundle/nsis/' + setup, dir + setup);
const sums = [setup, 'Keepr.md'].map(file =>
  createHash('sha256').update(readFileSync(dir + file)).digest('hex') + '  ' + file
);
writeFileSync(dir + 'SHA256SUMS.txt', sums.join('\n') + '\n');
