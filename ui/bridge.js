/* Live data bridge: Tauri invoke with browser fallback, plus settings/export wiring. */
(function () {
  'use strict';

  const TU = window.TU;
  const $ = TU.$;
  const DEFAULTS = { fx_pkr_per_usd: 278.5, auto_refresh_minutes: 5, default_range: 'all', theme: 'dark', widget_visible: true };

  let settings = Object.assign({}, DEFAULTS);
  let inTauri = false;

  function invoke(name, args) {
    if (!inTauri) return Promise.reject(new Error('Not running in Tauri'));
    return window.__TAURI__.core.invoke(name, args || {});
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

  function applySnapshot(raw) {
    const data = TU.flattenMetric(raw);
    window.QUOTA = data;
    applySettingsToView();
    const warnings = (data.meta && data.meta.warnings) || [];
    if (!data.models || data.models.length === 0) {
      banner('No usage events yet. Add local OpenCode, WorkBuddy, or ZCode history, then refresh.', 'empty');
    } else if (warnings.length) {
      banner(warnings.join(' · '), 'warn');
    } else {
      banner('');
    }
    return data;
  }

  async function loadData(rescan) {
    banner('Reading local usage data…', 'loading');
    try {
      const raw = inTauri
        ? await invoke(rescan ? 'refresh_data' : 'load_snapshot', { rescan: false })
        : await browserData();
      return applySnapshot(raw);
    } catch (error) {
      banner('Could not load usage data: ' + (error && error.message ? error.message : String(error)), 'error');
      toast('Load failed', 'error');
      return null;
    }
  }

  function browserData() {
    if (window.QUOTA) return Promise.resolve(window.QUOTA);
    return fetch('data.js')
      .then(function (r) { if (!r.ok) throw new Error('data.js unavailable'); return r.text(); })
      .then(function (text) {
        const sandbox = { window: {} };
        new Function('window', text)(sandbox.window);
        return sandbox.window.QUOTA;
      });
  }

  function applyTheme(theme) {
    const next = theme === 'light' ? 'light' : 'dark';
    if (document.documentElement.dataset.theme !== next) {
      document.documentElement.dataset.theme = next;
      if (window.QUOTA && TU.render) TU.render();
    }
    const btn = $('#theme-btn');
    if (btn) btn.setAttribute('aria-label', next === 'dark' ? 'Switch to light theme' : 'Switch to dark theme');
  }

  function applySettingsToView() {
    applyTheme(settings.theme || DEFAULTS.theme);
    TU.setFx(Number(settings.fx_pkr_per_usd) || DEFAULTS.fx_pkr_per_usd);
    const range = settings.default_range;
    if (range === 'today' || range === 'month' || range === 'all') TU.selectRange(range);
    TU.render();
  }

  async function toggleTheme() {
    const next = (document.documentElement.dataset.theme === 'light') ? 'dark' : 'light';
    settings = Object.assign({}, settings, { theme: next });
    applyTheme(next);
    if (inTauri) {
      try {
        settings = await invoke('save_app_settings', { value: settings });
      } catch (_) { /* keep the visual toggle even if persistence fails */ }
    }
    toast(next === 'dark' ? 'Dark theme' : 'Light theme', 'ok');
  }

  function syncWidgetState() {
    const input = $('#widget-input');
    const state = $('#widget-state');
    if (input && state) state.textContent = input.checked ? 'On' : 'Off';
  }

  function syncWidgetControl() {
    const input = $('#widget-input');
    if (input) input.checked = settings.widget_visible !== false;
    syncWidgetState();
  }

  function openSettings() {
    const panel = $('#settings-panel');
    if (!panel) return;
    panel.hidden = !panel.hidden;
    $('#fx-input').value = settings.fx_pkr_per_usd;
    $('#refresh-input').value = settings.auto_refresh_minutes;
    $('#range-input').value = settings.default_range;
    const themeInput = $('#theme-input');
    if (themeInput) themeInput.value = settings.theme || DEFAULTS.theme;
    syncWidgetControl();
    if (!panel.hidden && inTauri) {
      invoke('get_diagnostics').then(fillDiagnostics).catch(function () {});
    }
  }

  function fillDiagnostics(diag) {
    const el = $('#diagnostics-body');
    if (!el) return;
    const lines = [
      'Version ' + diag.version,
      'Database: ' + diag.database_path + (diag.database_exists ? ' (found)' : ' (missing)'),
      'Prices: ' + diag.prices_path + (diag.prices_exists ? ' (found)' : ' (missing)'),
      'Settings: ' + diag.settings_path + (diag.settings_exists ? ' (found)' : ' (missing)'),
      'OpenCode: ' + diag.opencode_path + (diag.opencode_exists ? ' (found)' : ' (missing)'),
      'ZCode: ' + diag.zcode_path + (diag.zcode_exists ? ' (found)' : ' (missing)'),
      'Stored events: ' + diag.scanned.stored,
      'Warnings: ' + (diag.warnings.length ? diag.warnings.join(' | ') : 'none')
    ];
    el.textContent = lines.join('\n');
  }

  async function saveSettings() {
    const themeInput = $('#theme-input');
    const widgetInput = $('#widget-input');
    const next = {
      fx_pkr_per_usd: Number($('#fx-input').value),
      auto_refresh_minutes: Number($('#refresh-input').value),
      default_range: $('#range-input').value,
      theme: themeInput ? themeInput.value : (settings.theme || DEFAULTS.theme),
      widget_visible: widgetInput ? widgetInput.checked : settings.widget_visible !== false
    };
    try {
      settings = inTauri ? await invoke('save_app_settings', { value: next }) : next;
      syncWidgetControl();
      applySettingsToView();
      toast('Settings saved', 'ok');
      $('#settings-panel').hidden = true;
    } catch (error) {
      toast(String(error && error.message ? error.message : error), 'error');
    }
  }

  async function runAction(name, args, okMessage) {
    if (!inTauri) {
      toast('Available in the desktop app', 'info');
      return;
    }
    try {
      const result = await invoke(name, args || {});
      if (okMessage) toast(okMessage, 'ok');
      return result;
    } catch (error) {
      toast(String(error && error.message ? error.message : error), 'error');
    }
  }

  function currentWindow() {
    const api = window.__TAURI__ && window.__TAURI__.window;
    return inTauri && api && api.getCurrentWindow ? api.getCurrentWindow() : null;
  }

  function wireWindowControls() {
    const win = currentWindow();
    const minimize = $('#window-min-btn');
    if (minimize) {
      minimize.addEventListener('click', function () {
        if (win) win.minimize().catch(function (error) { toast('Could not minimize: ' + error, 'error'); });
      });
    }
    const close = $('#window-close-btn');
    if (close) {
      close.addEventListener('click', function () {
        if (win) win.close().catch(function (error) { toast('Could not close to tray: ' + error, 'error'); });
      });
    }
  }

  function wireControls() {
    wireWindowControls();
    const refreshBtn = $('#refresh-btn');
    refreshBtn.addEventListener('click', function () {
      refreshBtn.classList.remove('spin');
      void refreshBtn.offsetWidth;
      refreshBtn.classList.add('spin');
      loadData(true);
    });

    $('#settings-btn').addEventListener('click', openSettings);
    $('#theme-btn').addEventListener('click', toggleTheme);
    const widgetInput = $('#widget-input');
    if (widgetInput) widgetInput.addEventListener('change', syncWidgetState);
    $('#settings-close').addEventListener('click', function () { $('#settings-panel').hidden = true; });
    $('#settings-save').addEventListener('click', saveSettings);
    $('#open-prices').addEventListener('click', function () { runAction('open_prices', {}, 'Opened prices.toml'); });
    $('#reveal-prices').addEventListener('click', function () { runAction('reveal_prices', {}); });
    $('#reveal-database').addEventListener('click', function () { runAction('reveal_database', {}); });
    $('#run-diagnostics').addEventListener('click', function () {
      runAction('get_diagnostics', {}).then(function (d) { if (d) fillDiagnostics(d); });
    });

    const exportBtn = $('#export-btn');
    const exportPop = $('#export-pop');
    exportBtn.addEventListener('click', function (e) {
      e.stopPropagation();
      exportPop.hidden = !exportPop.hidden;
    });
    exportPop.addEventListener('click', function (e) { e.stopPropagation(); });
    TU.$$('#export-pop button').forEach(function (b) {
      b.addEventListener('click', function () {
        exportPop.hidden = true;
        runAction('export_data', { format: b.dataset.format }, 'Exported ' + b.dataset.format.toUpperCase() + ' to Downloads');
      });
    });
    document.addEventListener('click', function () { exportPop.hidden = true; });
  }

  async function init() {
    inTauri = Boolean(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke);
    wireControls();
    if (inTauri) {
      try {
        settings = await invoke('get_app_settings');
      } catch (_) {
        settings = Object.assign({}, DEFAULTS);
      }
      if (window.__TAURI__.event && window.__TAURI__.event.listen) {
        window.__TAURI__.event.listen('usage-updated', function (event) {
          if (event && event.payload) applySnapshot(event.payload);
        });
        window.__TAURI__.event.listen('settings-updated', function (event) {
          if (!event || !event.payload) return;
          settings = Object.assign({}, DEFAULTS, event.payload);
          syncWidgetControl();
        });
      }
    }
    syncWidgetControl();
    applyTheme(settings.theme || DEFAULTS.theme);
    await loadData(false);
  }

  document.addEventListener('DOMContentLoaded', init);
})();
