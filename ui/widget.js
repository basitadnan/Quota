/* Desktop widget: shared backend snapshot, cost integrity rules, drag-only window. */
(function () {
  'use strict';

  const TU = window.TU;
  const $ = TU.$;
  const DEFAULTS = { fx_pkr_per_usd: 278.5, theme: 'dark', widget_visible: true };
  const pkrFmt = new Intl.NumberFormat('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });

  let settings = Object.assign({}, DEFAULTS);
  let inTauri = false;
  let updatedAt = null;

  function invoke(name, args) {
    if (!inTauri) return Promise.reject(new Error('Not running in Tauri'));
    return window.__TAURI__.core.invoke(name, args || {});
  }

  function fx() { return Number(settings.fx_pkr_per_usd) || DEFAULTS.fx_pkr_per_usd; }
  function pkrNumber(usd) { return pkrFmt.format(usd * fx()); }

  function pkrLabel(item, info) {
    const known = Number(item.known_cost || 0);
    if (info.kind === 'free') return 'Free';
    if (info.kind === 'known') return 'PKR ' + pkrNumber(known);
    if (info.kind === 'partial' && known > 0) return 'PKR ' + pkrNumber(known) + ' + unknown';
    return 'Unknown';
  }

  function showError(message) {
    const el = $('#widget-error');
    if (!el) return;
    if (!message) {
      el.hidden = true;
      el.textContent = '';
      return;
    }
    el.hidden = false;
    el.textContent = message;
  }

  function renderUpdated() {
    const when = updatedAt || new Date();
    const hh = String(when.getHours()).padStart(2, '0');
    const mm = String(when.getMinutes()).padStart(2, '0');
    const el = $('#updated');
    if (el) {
      el.textContent = 'Updated ' + hh + ':' + mm;
      el.title = 'Last shared backend refresh: ' + when.toLocaleString();
    }
  }

  function render() {
    const D = window.QUOTA;
    if (!D || !D.periods) return;
    const today = D.periods.today || {};
    const total = today.total || {};
    const oc = today.opencode || {};
    const wb = today.workbuddy || {};
    const zc = today.zcode || {};
    const totalTokens = Number(total.tokens || 0);
    const ocTokens = Number(oc.tokens || 0);
    const wbTokens = Number(wb.tokens || 0);
    const zcTokens = Number(zc.tokens || 0);
    const iso = (D.meta && D.meta.today) || D.today || '';

    const dateEl = $('#today-date');
    if (dateEl) dateEl.textContent = iso ? '· ' + TU.dateShort(iso) : '';

    const tokensEl = $('#today-tokens');
    if (tokensEl) {
      tokensEl.textContent = TU.num(totalTokens);
      tokensEl.title = TU.num(totalTokens) + ' tokens today';
    }

    const info = TU.costInfo(total);
    const costClass = info.kind;
    const usdEl = $('#cost-usd');
    if (usdEl) {
      usdEl.textContent = info.label;
      usdEl.className = 'cost-usd ' + costClass;
      usdEl.title = info.aria;
    }
    const pkrEl = $('#cost-pkr');
    if (pkrEl) {
      pkrEl.textContent = pkrLabel(total, info);
      pkrEl.className = 'cost-pkr ' + costClass;
      pkrEl.title = info.aria;
    }
    const noteEl = $('#cost-note');
    if (noteEl) {
      const known = Number(total.known_cost || 0);
      if (info.kind === 'free') noteEl.textContent = 'zero model rate';
      else if (info.kind === 'known') noteEl.textContent = 'FX ' + fx().toFixed(1);
      else if (info.kind === 'partial' && known > 0) noteEl.textContent = 'partial · FX ' + fx().toFixed(1);
      else noteEl.textContent = 'cost unknown';
    }

    const ocEl = $('#opencode-tokens');
    if (ocEl) {
      ocEl.textContent = TU.compact(ocTokens, 2);
      ocEl.title = TU.num(ocTokens) + ' OpenCode tokens today';
    }
    const wbEl = $('#workbuddy-tokens');
    if (wbEl) {
      wbEl.textContent = TU.compact(wbTokens, 2);
      wbEl.title = TU.num(wbTokens) + ' WorkBuddy tokens today';
    }
    const zcEl = $('#zcode-tokens');
    if (zcEl) {
      zcEl.textContent = TU.compact(zcTokens, 2);
      zcEl.title = TU.num(zcTokens) + ' ZCode tokens today';
    }
    const ocShare = $('#opencode-share');
    if (ocShare) ocShare.textContent = TU.pct(ocTokens, totalTokens);
    const wbShare = $('#workbuddy-share');
    if (wbShare) wbShare.textContent = TU.pct(wbTokens, totalTokens);
    const zcShare = $('#zcode-share');
    if (zcShare) zcShare.textContent = TU.pct(zcTokens, totalTokens);
    const bar = $('#split-oc');
    if (bar) bar.style.width = (totalTokens > 0 ? (ocTokens / totalTokens) * 100 : 0).toFixed(1) + '%';

    const models = D.models || [];
    let top = null;
    models.forEach(function (model) {
      if (!top || Number(model.tokens || 0) > Number(top.tokens || 0)) top = model;
    });
    const topEl = $('#top-model');
    if (topEl) {
      topEl.textContent = top ? (top.model_name || top.model_key || 'Unknown model') : 'No usage yet';
      topEl.title = top ? TU.num(top.tokens || 0) + ' tokens · ' + TU.costInfo(top).label : '';
    }
    renderUpdated();
  }

  function applySnapshot(raw) {
    const data = TU.flattenMetric(raw);
    window.QUOTA = data;
    updatedAt = new Date();
    showError('');
    render();
    return data;
  }

  function wire() {
    const openBtn = $('#open-dashboard');
    if (openBtn) {
      openBtn.addEventListener('click', function (event) {
        event.preventDefault();
        event.stopPropagation();
        if (inTauri) invoke('open_dashboard').catch(function (error) { showError(String(error && error.message ? error.message : error)); });
      });
    }

    const surface = $('#widget');
    if (surface) {
      surface.addEventListener('pointerdown', function (event) {
        if (event.button !== 0) return;
        if (event.target && event.target.closest && event.target.closest('button, a, input, select, textarea, [data-no-drag]')) return;
        if (!inTauri) return;
        const api = window.__TAURI__.window;
        const win = api && api.getCurrentWindow ? api.getCurrentWindow() : null;
        if (!win || !win.startDragging) return;
        event.preventDefault();
        win.startDragging().catch(function (error) {
          showError('Drag failed: ' + String(error && error.message ? error.message : error));
        });
      });
    }
  }

  function browserData() {
    if (window.QUOTA) return Promise.resolve(window.QUOTA);
    return fetch('data.js')
      .then(function (response) { if (!response.ok) throw new Error('data.js unavailable'); return response.text(); })
      .then(function (text) {
        const sandbox = { window: {} };
        new Function('window', text)(sandbox.window);
        return sandbox.window.QUOTA;
      });
  }

  async function init() {
    inTauri = Boolean(window.__TAURI__ && window.__TAURI__.core && window.__TAURI__.core.invoke);
    wire();
    if (inTauri) {
      try {
        settings = Object.assign({}, DEFAULTS, await invoke('get_app_settings'));
      } catch (_) {
        settings = Object.assign({}, DEFAULTS);
      }
      if (window.__TAURI__.event && window.__TAURI__.event.listen) {
        window.__TAURI__.event.listen('usage-updated', function (event) {
          if (event && event.payload) applySnapshot(event.payload);
        });
        window.__TAURI__.event.listen('settings-updated', function (event) {
          if (event && event.payload) {
            settings = Object.assign({}, settings, event.payload);
            render();
          }
        });
      }
      try {
        applySnapshot(await invoke('load_snapshot', { rescan: false }));
      } catch (error) {
        showError('Could not load usage data: ' + String(error && error.message ? error.message : error));
      }
    } else {
      try {
        applySnapshot(await browserData());
      } catch (error) {
        showError('Could not load data.js for browser preview');
      }
    }
  }

  window.TUWidget = {
    applySnapshot: applySnapshot,
    render: render,
    pkrLabel: pkrLabel,
    init: init
  };

  document.addEventListener('DOMContentLoaded', init);
})();
