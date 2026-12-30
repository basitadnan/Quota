/* Smoke test for the desktop widget: shared data, cost rules, drag vs open dashboard. */
import assert from 'node:assert/strict';
import { existsSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { runInNewContext } from 'node:vm';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const dist = join(root, 'dist');
const listeners = new Map();

function makeEl(id) {
  const el = {
    id,
    textContent: '',
    innerHTML: '',
    className: '',
    title: '',
    hidden: false,
    value: '',
    style: { width: '', setProperty(k, v) { this[k] = v; }, removeProperty(k) { delete this[k]; } },
    addEventListener(type, fn) {
      const key = id + ':' + type;
      if (!listeners.has(key)) listeners.set(key, []);
      listeners.get(key).push(fn);
    }
  };
  return el;
}

const elements = new Map();
function getEl(sel) {
  if (!elements.has(sel)) elements.set(sel, makeEl(sel));
  return elements.get(sel);
}

const docListeners = {};
const document = {
  querySelector(sel) { return getEl(sel); },
  addEventListener(type, fn) { docListeners[type] = fn; }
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
  Boolean,
  Promise,
  console
};
sandbox.window = sandbox;
sandbox.globalThis = sandbox;

function run(file) {
  const code = readFileSync(join(root, file), 'utf8');
  runInNewContext(code, sandbox, { filename: file });
}

// 1. Built widget assets exist, load scripts, and keep the static glass contract.
const html = readFileSync(join(dist, 'widget.html'), 'utf8');
const css = readFileSync(join(dist, 'widget.css'), 'utf8');
for (const file of ['widget.html', 'widget.css', 'widget.js']) {
  assert.ok(existsSync(join(dist, file)), 'missing dist/' + file);
}
for (const script of ['common.js', 'widget.js']) {
  assert.ok(html.includes('src="' + script + '"'), 'widget.html must load ' + script);
}
assert.match(css, /background:\s*linear-gradient\([^;]*rgba\(/, 'widget must use a translucent glass surface');
assert.match(css, /border-radius:\s*24px/, 'widget corners must match the native rounded window region');
assert.ok(!/@keyframes|animation\s*:/.test(css), 'widget must not animate its backdrop');

// 2. Render the synthetic snapshot.
run('tests/fixtures/synthetic-snapshot.js');
run('ui/common.js');
run('ui/widget.js');
assert.equal(typeof sandbox.TUWidget.applySnapshot, 'function');
const widget = sandbox.TUWidget;
widget.applySnapshot(sandbox.QUOTA);

assert.equal(getEl('#today-tokens').textContent, '447,393');
assert.ok(getEl('#today-date').textContent.includes('24 Dec'));
assert.equal(getEl('#cost-usd').textContent, '$0.1653');
assert.equal(getEl('#cost-pkr').textContent, 'PKR 46.03');
assert.equal(getEl('#cost-note').textContent, 'FX 278.5');
assert.ok(getEl('#cost-usd').className.includes('known'));
assert.equal(getEl('#opencode-tokens').textContent, '129.83K');
assert.equal(getEl('#workbuddy-tokens').textContent, '275.89K');
assert.equal(getEl('#zcode-tokens').textContent, '41.67K');
assert.equal(getEl('#opencode-share').textContent, '29.0%');
assert.equal(getEl('#workbuddy-share').textContent, '61.7%');
assert.equal(getEl('#zcode-share').textContent, '9.3%');
assert.ok(getEl('#split-oc').style.width.startsWith('29.0'));
assert.equal(getEl('#top-model').textContent, 'DeepSeek V4.1 Flash');
assert.match(getEl('#updated').textContent, /^Updated \d{2}:\d{2}$/);

// 3. Cost integrity across free, known, partial, and unknown states (FX 278.5).
function todaySnapshot(total) {
  return {
    periods: {
      today: {
        opencode: { tokens: 10 },
        workbuddy: { tokens: 20 },
        total
      }
    },
    models: [{ tokens: 30, model_name: 'Test Model' }],
    meta: { today: '2026-12-24' }
  };
}

widget.applySnapshot(todaySnapshot({ tokens: 30, cost_state: 'free', known_cost: 0 }));
assert.equal(getEl('#cost-usd').textContent, 'Free');
assert.equal(getEl('#cost-pkr').textContent, 'Free');
assert.equal(getEl('#cost-note').textContent, 'zero model rate');
assert.equal(getEl('#top-model').textContent, 'Test Model');

widget.applySnapshot(todaySnapshot({ tokens: 30, cost_state: 'known', known_cost: 2 }));
assert.equal(getEl('#cost-usd').textContent, '$2.0000');
assert.equal(getEl('#cost-pkr').textContent, 'PKR 557.00');
assert.equal(getEl('#cost-note').textContent, 'FX 278.5');

widget.applySnapshot(todaySnapshot({ tokens: 30, cost_state: 'partial', known_cost: 1.25 }));
assert.equal(getEl('#cost-usd').textContent, '$1.2500 + unknown');
assert.equal(getEl('#cost-pkr').textContent, 'PKR 348.13 + unknown');
assert.equal(getEl('#cost-note').textContent, 'partial · FX 278.5');
assert.ok(!getEl('#cost-usd').textContent.includes('$0'), 'partial known cost must not show $0');

widget.applySnapshot(todaySnapshot({ tokens: 30, cost_state: 'unknown', known_cost: 0 }));
assert.equal(getEl('#cost-usd').textContent, 'Unknown');
assert.equal(getEl('#cost-pkr').textContent, 'Unknown');
assert.equal(getEl('#cost-note').textContent, 'cost unknown');

// 4. Drag only starts dragging; only the explicit button opens the dashboard.
const calls = [];
let drags = 0;
sandbox.__TAURI__ = {
  core: {
    invoke(name) {
      calls.push(name);
      if (name === 'get_app_settings') return Promise.resolve({ fx_pkr_per_usd: 278.5, widget_visible: true });
      if (name === 'load_snapshot') return Promise.resolve(sandbox.QUOTA);
      return Promise.resolve();
    }
  },
  event: { listen() {} },
  window: {
    getCurrentWindow() {
      return { startDragging() { drags += 1; return Promise.resolve(); } };
    }
  }
};

await widget.init();
assert.ok(calls.includes('load_snapshot'), 'widget must load the shared snapshot');
assert.equal(calls.filter((name) => name === 'open_dashboard').length, 0, 'init must not open dashboard');

const surfaceListeners = listeners.get('#widget:pointerdown');
const openListeners = listeners.get('#open-dashboard:click');
assert.ok(surfaceListeners && surfaceListeners.length === 1, 'widget surface must handle drag');
assert.ok(openListeners && openListeners.length === 1, 'open button must handle click');

surfaceListeners[0]({ button: 0, target: { closest() { return null; } }, preventDefault() {} });
assert.equal(drags, 1, 'drag surface must start window dragging');
assert.equal(calls.filter((name) => name === 'open_dashboard').length, 0, 'drag must never open dashboard');

surfaceListeners[0]({ button: 0, target: { closest() { return {}; } }, preventDefault() {} });
assert.equal(drags, 1, 'pointer down on a button must not start dragging');
assert.equal(calls.filter((name) => name === 'open_dashboard').length, 0, 'button press alone must not open dashboard');

openListeners[0]({ preventDefault() {}, stopPropagation() {} });
assert.equal(calls.filter((name) => name === 'open_dashboard').length, 1, 'explicit open button must open dashboard');

console.log('Widget smoke test passed');
