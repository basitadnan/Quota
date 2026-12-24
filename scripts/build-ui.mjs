import { copyFileSync, mkdirSync, readdirSync, rmSync, statSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const source = join(root, 'ui');
const target = join(root, 'dist');
const allowed = new Set(['.html', '.css', '.js', '.svg', '.png', '.ico']);

rmSync(target, { recursive: true, force: true });
mkdirSync(target, { recursive: true });

let copied = 0;
for (const name of readdirSync(source)) {
  if (name === 'data.js' || name.startsWith('.')) continue;
  const from = join(source, name);
  if (!statSync(from).isFile()) continue;
  const dot = name.lastIndexOf('.');
  if (dot < 0 || !allowed.has(name.slice(dot))) continue;
  copyFileSync(from, join(target, name));
  copied += 1;
}

console.log(`Built UI into dist/ (${copied} files)`);
