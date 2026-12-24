/* Live data bridge: Tauri invoke with browser fallback, plus settings/export wiring. */
(function () {
  'use strict';

  const TU = window.TU;
  const $ = TU.$;
  const DEFAULTS = { fx_pkr_per_usd: 278.5, auto_refresh_minutes: 5, default_range: 'all' };

  let settings = Object.assign({}, DEFAULTS);
  let inTauri = false;
  let refreshTimer = null;

  function invoke(name, args) {
    if (!inTauri) return Promise.reject(new Error('Not running in Tauri'));
    return window.__TAURI__.core.invoke(name, args || {});
  }

  /** Rust snapshots nest Metric under `metric`; the dashboard expects flattened rows. */
  function flattenMetric(obj) {
    if (!obj || typeof obj !== 'object') return obj;
    const out = {};
    Object.keys(obj).forEach(function (key) {
      const value = obj[key];
      if (key === 'metric' && value && typeof value === 'object') {
        Object.assign(out, flattenMetric(value));
      } else if (Array.isArray(value)) {
        out[key] = value.map(flattenMetric);
      } else if (value && typeof value === 'object') {
        out[key] = flattenMetric(value);
      } else {
        out[key] = value;
      }
    });
    return out;
  }

  function toast(message, kind) {
    const stack = $('#toast-stack');
    if (!stack) return;
    const el = document.createElement('div');
    el.className = 'toast ' + (kind || 'info');
    el.textContent = message;
    stack.appendChild(el);
    window.setTimeout(function () {
      el.classList.add('leaving');
      window.setTimeout(function () { el.remove(); }, 250);
    }, 3200);
  }

  function banner(message, kind) {
    const el = $('#state-banner');
    if (!el) return;
    if (!message) {
      el.hidden = true;
      return;
    }
    el.hidden = false;
    el.className = 'state-banner ' + (kind || 'info');
    el.textContent = message;
  }

  async function loadData(rescan) {
    banner('Reading local usage data…', 'loading');
    try {
      const raw = inTauri
        ? await invoke(rescan ? 'refresh_data' : 'load_snapshot', { rescan: Boolean(rescan) })
        : await browserData();
      const data = flattenMetric(raw);
      window.TOKEN_USAGE = data;
      applySettingsToView();
      TU.render();
      const warnings = (data.meta && data.meta.warnings) || [];
      if (!data.models || data.models.length === 0) {
        banner('No usage events yet. Add local OpenCode or WorkBuddy history, then refresh.', 'empty');
      } else if (warnings.length) {
        banner(warnings.join(' · '), 'warn');
      } else {
        banner('');
      }
      return data;
    } catch (error) {
      banner('Could not load usage data: ' + (error && error.message ? error.message : String(error)), 'error');
      toast('Load failed', 'error');
      return null;
    }
  }

  function browserData() {
    if (window.TOKEN_USAGE) return Promise.resolve(window.TOKEN_USAGE);
    return fetch('data.js')
      .then(function (r) { if (!r.ok) throw new Error('data.js unavailable'); return r.text(); })
      .then(function (text) {
        const sandbox = { window: {} };
        new Function('window', text)(sandbox.window);
        return sandbox.window.TOKEN_USAGE;
      });
  }

  function applySettingsToView() {
    TU.setFx(Number(settings.fx_pkr_per_usd) || DEFAULTS.fx_pkr_per_usd);
    TU.render();
    const range = settings.default_range;
    if (range === 'today' || range === 'month' || range === 'all') TU.selectRange(range);
  }

  function scheduleAutoRefresh() {
    if (refreshTimer) window.clearInterval(refreshTimer);
    const minutes = Number(settings.auto_refresh_minutes) || 0;
    if (minutes > 0) {
      refreshTimer = window.setInterval(function () { loadData(true); }, minutes * 60 * 1000);
    }
  }

  function openSettings() {
    const panel = $('#settings-panel');
    if (!panel) return;
    panel.hidden = !panel.hidden;
    $('#fx-input').value = settings.fx_pkr_per_usd;
    $('#refresh-input').value = settings.auto_refresh_minutes;
    $('#range-input').value = settings.default_range;
