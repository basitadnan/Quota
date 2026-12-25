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
    style: { setProperty(k, v) { this[k] = v; }, removeProperty(k) { delete this[k]; } },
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

// 2. No hardcoded snapshot date or FX in the source.
for (const file of ['ui/index.html', 'ui/dashboard.js', 'ui/bridge.js']) {
  const text = readFileSync(join(root, file), 'utf8');
  assert.ok(!text.includes('24 Dec 2026'), file + ' has a hardcoded snapshot date');
  assert.ok(!text.includes('15:20 PKT'), file + ' has a hardcoded snapshot time');
}

// 3. Load synthetic browser snapshot and shared helpers.
run('tests/fixtures/synthetic-snapshot.js');
run('ui/common.js');
run('ui/dashboard.js');
run('ui/explorer.js');
assert.equal(typeof sandbox.TU.render, 'function');
assert.equal(typeof sandbox.TU.renderExplorer, 'function');
assert.equal(sandbox.TOKEN_USAGE.periods.all.total.tokens, 12345678);

// 4. Render without errors and verify cost integrity.
sandbox.TU.setFx(278.5);
sandbox.TU.render();
assert.equal(getEl('#total-exact').textContent, '12,345,678');
assert.equal(getEl('#fx-value').textContent, '278.5');
assert.ok(!String(getEl('#cost-usd').textContent).includes('$0.0000'), 'never show a fake $0');
assert.ok(getEl('#model-list').innerHTML.includes('DeepSeek V4.1 Flash'));
assert.ok(getEl('#chart-svg').innerHTML.includes('<path'), 'chart must render an area path');
assert.ok(getEl('#chart-svg').innerHTML.includes('url(#cgLine)'), 'chart must render the gradient line');
assert.ok(getEl('#chart-axis').innerHTML.includes('2026'), 'chart axis must show dates');
assert.ok(getEl('#heatmap').innerHTML.includes('data-l="'), 'heatmap must render activity cells');
assert.equal(getEl('#peak-ring').style['--pct'], '14.1', 'coverage ring must receive the percentage');

// 5. Explorer search and sort.
sandbox.TU.explorerState.query = 'deepseek';
sandbox.TU.renderExplorer();
assert.ok(getEl('#models-count').textContent.startsWith('1 of ') || getEl('#models-count').textContent.includes('families'));
sandbox.TU.explorerState.query = '';
sandbox.TU.explorerState.sort = 'name';
sandbox.TU.renderExplorer();
assert.ok(getEl('#model-list').innerHTML.length > 0);

console.log('UI smoke test passed');
