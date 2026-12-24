/* Smoke test for the built dashboard UI: scripts, DOM render, cost rules, explorer. */
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runInNewContext } from 'node:vm';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(root, 'dist');

function makeEl(id) {
  const el = {
    id,
    textContent: '',
    innerHTML: '',
    className: '',
    title: '',
    hidden: false,
    value: '',
    dataset: {},
    style: {},
    children: [],
    classList: { add() {}, remove() {}, contains() { return false; } },
    setAttribute() {},
    getAttribute() { return null; },
    addEventListener() {},
    appendChild(c) { this.children.push(c); },
    remove() {},
    querySelector() { return makeEl('child'); },
    querySelectorAll() { return []; }
  };
  return el;
}

const elements = new Map();
function getEl(sel) {
  if (!elements.has(sel)) elements.set(sel, makeEl(sel));
  return elements.get(sel);
}

const document = {
  querySelector(sel) { return getEl(sel); },
  querySelectorAll(sel) {
    if (sel === '.seg button') {
      return ['today', 'month', 'all'].map(function (r) {
        const el = makeEl('seg-' + r);
        el.dataset.range = r;
        return el;
      });
    }
    if (sel === '#model-list .model-row') return [];
    if (sel === '#export-pop button') return [];
    if (sel === '#model-search' || sel === '#model-sort') return [];
    if (sel.startsWith('#')) return [getEl(sel)];
    return [];
  },
  createElement(tag) { return makeEl(tag); },
  addEventListener() {}
};

const sandbox = {
  window: {},
  document,
  Intl,
  Date,
  Math,
  Number,
  String,
  Object,
  Array,
  Map,
  Set,
  JSON,
  console
};
sandbox.window = sandbox;
sandbox.globalThis = sandbox;

function run(file) {
  const code = readFileSync(join(root, file), 'utf8');
  runInNewContext(code, sandbox, { filename: file });
}

// 1. Built files exist and index.html references them.
const html = readFileSync(join(dist, 'index.html'), 'utf8');
for (const script of ['common.js', 'dashboard.js', 'explorer.js', 'bridge.js']) {
  assert.ok(existsSync(join(dist, script)), 'missing dist/' + script);
  assert.ok(html.includes('src="' + script + '"'), 'index.html must load ' + script);
}
assert.ok(!existsSync(join(dist, 'data.js')), 'personal data.js must not be bundled');
