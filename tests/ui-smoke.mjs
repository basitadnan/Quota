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

// 1b. Native-window transparency contract: transparent page, no CSS blur, custom chrome.
const dashboardCss = readFileSync(join(dist, 'dashboard.css'), 'utf8');
assert.ok(!html.includes('class="ambient"'), 'opaque ambient backdrop must be removed');
assert.match(dashboardCss, /html\s*\{[^}]*background:\s*transparent/, 'html background must be transparent');
assert.match(dashboardCss, /body\s*\{[^}]*background:\s*transparent/, 'body background must be transparent');
assert.ok(!dashboardCss.includes('backdrop-filter'), 'native window blur is the only backdrop blur');
assert.ok(!dashboardCss.includes('color: transparent'), 'text must stay opaque');
assert.ok(html.includes('data-tauri-drag-region'), 'custom titlebar must have a drag region');
for (const id of ['window-min-btn', 'window-close-btn']) {
  assert.ok(html.includes('id="' + id + '"'), 'missing window control ' + id);
  assert.ok(readFileSync(join(root, 'ui/bridge.js'), 'utf8').includes("#" + id), 'window control not wired: ' + id);
}
assert.ok(html.includes('id="widget-input"'), 'settings must include the desktop widget toggle');
assert.ok(html.includes('id="widget-state"'), 'desktop widget toggle must show its current state');
assert.ok(readFileSync(join(root, 'ui/bridge.js'), 'utf8').includes('syncWidgetState'), 'desktop widget toggle state must be wired');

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

// 4. Render without errors and verify model-rate USD/PKR estimates.
sandbox.TU.setFx(278.5);
sandbox.TU.render();
assert.equal(getEl('#total-exact').textContent, '12,345,678');
assert.equal(getEl('#fx-value').textContent, '278.5');
assert.equal(getEl('#cost-usd').textContent, '$4.5720');
assert.equal(getEl('#cost-pkr').textContent, 'PKR 1,273.30');
assert.equal(getEl('#cost-usd-state').textContent, 'Estimated');
assert.ok(!String(getEl('#cost-usd').textContent).includes('$0.0000'), 'never show a fake $0');
assert.ok(getEl('#model-list').innerHTML.includes('DeepSeek V4.1 Flash'));
assert.ok(getEl('#model-list').innerHTML.includes('PKR'), 'model explorer must show PKR estimates');
assert.equal(getEl('#peak-price-usd').textContent, '$0.7407');
assert.equal(getEl('#peak-price-pkr').textContent, 'PKR 206.27');
assert.ok(getEl('#chart-svg').innerHTML.includes('<path'), 'chart must render an area path');
assert.ok(getEl('#chart-svg').innerHTML.includes('url(#cgLine)'), 'chart must render the gradient line');
assert.ok(getEl('#chart-svg').innerHTML.includes('chart-line'), 'chart line must be animated');
assert.ok(getEl('#chart-axis').innerHTML.includes('2026'), 'chart axis must show dates');
assert.ok(getEl('#heatmap').innerHTML.includes('data-l="'), 'heatmap must render activity cells');
assert.ok(html.includes('seg-thumb'), 'range control must include the sliding thumb');

// 4b. Range switching updates estimates synchronously when rAF is unavailable.
sandbox.TU.selectRange('today');
assert.equal(getEl('#total-exact').textContent, '405,726');
assert.equal(getEl('#cost-usd').textContent, '$0.1503');
assert.equal(getEl('#cost-pkr').textContent, 'PKR 41.85');
assert.equal(getEl('#range-chip').textContent, 'Day · 12-24');
sandbox.TU.selectRange('all');
assert.equal(getEl('#total-exact').textContent, '12,345,678');

// 5. Explorer search and sort.
sandbox.TU.explorerState.query = 'deepseek';
sandbox.TU.renderExplorer();
assert.ok(getEl('#models-count').textContent.startsWith('1 of ') || getEl('#models-count').textContent.includes('families'));
sandbox.TU.explorerState.query = '';
sandbox.TU.explorerState.sort = 'name';
sandbox.TU.renderExplorer();
assert.ok(getEl('#model-list').innerHTML.length > 0);
sandbox.TU.explorerState.sort = 'cost';
sandbox.TU.renderExplorer();
const costSorted = getEl('#model-list').innerHTML;
assert.ok(costSorted.indexOf('Qwen3.8 Max') < costSorted.indexOf('DeepSeek V4.1 Flash'), 'cost sort must rank higher estimates first');

console.log('UI smoke test passed');
