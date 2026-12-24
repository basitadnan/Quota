(function () {
  'use strict';
  const TU = window.TU;
  const esc = TU.escapeHtml;
  const $ = TU.$;
  const pkrFmt = new Intl.NumberFormat('en-US', { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  const ANATOMY = [
    { key: 'new_input', label: 'New input', color: 'var(--accent-3)' },
    { key: 'cache_read', label: 'Cache read', color: 'var(--accent-2)' },
    { key: 'output', label: 'Output', color: 'var(--accent)' },
    { key: 'reasoning', label: 'Reasoning', color: 'var(--gold)' }
  ];
  const state = { range: 'all', fx: 278.5 };

  function data() { return window.TOKEN_USAGE; }
  function fx() { return Number(state.fx) || 278.5; }
  function cssVar(name, fallback) {
    try {
      const v = getComputedStyle(document.documentElement).getPropertyValue(name).trim();
      return v || fallback;
    } catch (_) {
      return fallback;
    }
  }

  function ranges() {
    const D = data();
    const today = (D && D.meta && D.meta.today) || (D && D.today) || '';
    const month = today.slice(0, 7);
    const monthName = month ? TU.monthsShort[Number(month.slice(5, 7)) - 1] + ' ' + month.slice(0, 4) : 'This month';
    const todayLabel = today ? TU.dateMedium(today) : 'Today';
    return {
      today: { period: D.periods.today, kicker: 'Total tokens · today, ' + todayLabel, chip: 'Day · ' + today.slice(5), appChip: 'Today' },
      month: { period: D.periods.month, kicker: 'Total tokens · ' + monthName, chip: 'Month · ' + monthName, appChip: monthName },
      all: { period: D.periods.all, kicker: 'Total tokens · all time', chip: 'All time', appChip: 'All time' }
    };
  }

  function approx(n) {
    if (n >= 1e9) return TU.compact(n, 3);
    if (n >= 1e6) return TU.compact(n, 2);
    return TU.compact(n, 1);
  }
  function pkrNumber(usd) { return pkrFmt.format(usd * fx()); }
  function pkrRaw(item, info) {
    const known = Number(item.known_cost || 0);
    if (info.kind === 'free') return 'Free';
    if (info.kind === 'known') return known > 0 ? 'PKR ' + pkrNumber(known) : 'Free';
    if (info.partial && known > 0) return 'PKR ' + pkrNumber(known) + ' + unknown';
    return 'Unknown';
  }
  function pkrLine(item, info) {
    const known = Number(item.known_cost || 0);
    if (info.kind === 'free') return 'Free';
    if (info.kind === 'known') return known > 0 ? 'PKR ' + pkrNumber(known) : 'Free';
    if (info.partial && known > 0) return 'PKR ' + pkrNumber(known) + ' + unknown';
    return 'PKR Unknown';
  }
  function pkrNote(item, info) {
    const cov = Number(item.coverage || 0);
    const tag = 'FX ' + fx().toFixed(1) + ' PKR/USD';
    if (info.kind === 'free') return tag + ' · configured free';
    if (info.kind === 'known') return tag + ' · complete rates';
    if (info.partial) return tag + ' · ' + (100 - cov).toFixed(1) + '% unpriced';
    return tag + ' · no rate configured';
  }
  function usdNote(item, info) {
    const cov = Number(item.coverage || 0);
    if (info.kind === 'free') return '100% rated · configured free';
    if (info.kind === 'known') return 'complete rates configured';
    if (info.partial) return 'partial rates · ' + cov.toFixed(1) + '% rated (free only)';
    return cov.toFixed(1) + '% rated · paid variants unpriced';
  }
  function stateText(info) {
    if (info.kind === 'free') return 'Confirmed free';
    if (info.kind === 'known') return 'Complete rates';
    if (info.partial) return 'Partial rates';
    return 'No rates';
  }
  function pillFor(item, info) {
    if (info.kind === 'free') return { text: 'Free', cls: 'free' };
    if (info.kind === 'known') return { text: info.label, cls: 'known' };
    if (info.partial && Number(item.known_cost || 0) > 0) return { text: 'Partial', cls: 'partial' };
    return { text: 'Unknown', cls: 'unknown' };
  }
  function costText(item, info) {
    if (info.kind === 'free') return 'Free · 100% rated';
    if (info.kind === 'known') return info.label + ' · complete rates';
    if (info.partial) return info.label + ' · partial rates · ' + Number(item.coverage || 0).toFixed(1) + '% rated';
    return 'Unknown · no rates configured';
  }
  function activeDays(key) {
    const D = data();
    if (key === 'today') return 1;
    if (key === 'month') {
      return D.daily.filter(function (d) {
        return d.tokens > 0 && d.date.slice(0, 7) === D.meta.today.slice(0, 7);
      }).length;
    }
    return D.meta.active_days || D.daily.filter(function (d) { return d.tokens > 0; }).length;
  }
  function cacheHit(t) {
    return t.tokens ? (t.cache_read / t.tokens * 100).toFixed(1) + '%' : '0%';
  }

  function renderMeta() {
    const D = data();
    const meta = D.meta || {};
    const tz = meta.tz_abbr || '';
    const label = meta.snapshot_label || (meta.today ? TU.dateMedium(meta.today) : 'Today');
    const snapText = 'Snapshot ' + label + (tz ? ' · ' + tz : '');
    TU.setText('#snap-text', snapText);
    TU.setText('#fx-value', fx().toFixed(1));
    TU.setText('#fx-pop-rate', '1 USD = ' + fx().toFixed(1) + ' PKR');
    TU.setText('#fx-chip', 'FX ' + fx().toFixed(1) + ' PKR/USD');
    TU.setText('#foot-snapshot', 'Snapshot ' + label + (tz ? ' · ' + tz : '') + ' · days grouped in ' + (meta.timezone || 'local time') + ' · ' + (meta.active_days || 0) + ' active days');
    TU.setText('#foot-rates', 'Rates prices.toml only · PKR manual FX ' + fx().toFixed(1) + ' PKR/USD · no guessed cost, no zero placeholder');
  }

  function renderTotal(key) {
    const cfg = ranges()[key], t = cfg.period.total;
    TU.setText('#total-kicker', cfg.kicker);
    TU.setText('#range-chip', cfg.chip);
    TU.setText('#total-exact', TU.num(t.tokens));
    TU.setText('#total-approx', '≈ ' + approx(t.tokens));
    TU.$('#total-facts').innerHTML =
      '<div class="fact"><b>' + TU.num(t.requests) + '</b><span>Requests</span></div>' +
      '<div class="fact"><b>' + activeDays(key) + '</b><span>Active days</span></div>' +
      '<div class="fact"><b>' + cacheHit(t) + '</b><span>Cache hit</span></div>';

    const info = TU.costInfo(t);
    TU.$('#cost-usd').textContent = info.label;
    TU.$('#cost-usd').className = 'cost-value ' + info.kind;
    TU.$('#cost-usd-note').textContent = usdNote(t, info);
    TU.$('#cost-usd-state').textContent = stateText(info);
    TU.$('#cost-usd-state').className = 'state-pill ' + info.kind;
    TU.$('#cost-usd-box').title = info.aria;

    TU.$('#cost-pkr').textContent = pkrRaw(t, info);
    TU.$('#cost-pkr').className = 'cost-value ' + info.kind;
    TU.$('#cost-pkr-note').textContent = pkrNote(t, info);
    TU.$('#cost-pkr-box').title = info.aria;

    const parts = ANATOMY.map(function (p) {
      return { p: p, v: Number(t[p.key] || 0) };
    }).filter(function (x) { return x.v > 0; });
    TU.$('#anatomy-bar').innerHTML = parts.map(function (x) {
      return '<i style="flex:' + x.v + ' 1 0;background:' + x.p.color + '" title="' + x.p.label + ': ' + TU.num(x.v) + ' tokens"></i>';
    }).join('');
    TU.$('#anatomy-legend').innerHTML =
      '<div class="an-items">' + parts.map(function (x) {
        const share = t.tokens ? (x.v / t.tokens * 100).toFixed(1) + '%' : '0%';
        return '<span title="' + TU.num(x.v) + ' tokens · ' + share + '"><i style="background:' + x.p.color + '"></i>' + x.p.label + ' <b>' + approx(x.v) + '</b><em>' + share + '</em></span>';
      }).join('') + '</div><span class="cache-hit">Cache hit <b>' + cacheHit(t) + '</b></span>';
  }

  function renderApps(key) {
    const cfg = ranges()[key], period = cfg.period, total = period.total.tokens;
    TU.setText('#apps-kicker', 'Token per app · ' + cfg.appChip.toLowerCase());
    const apps = [
      { name: 'WorkBuddy', mark: 'W', cls: 'wb', data: period.workbuddy },
      { name: 'OpenCode', mark: 'O', cls: 'oc', data: period.opencode }
    ].sort(function (a, b) { return b.data.tokens - a.data.tokens; });
    TU.$('#app-list').innerHTML = apps.map(function (a, idx) {
      const d = a.data;
      const share = total ? d.tokens / total * 100 : 0;
      const info = TU.costInfo(d);
      return '<div class="app-row ' + a.cls + '">' +
        '<div class="app-top">' +
          '<span class="app-mark ' + a.cls + '" aria-hidden="true">' + a.mark + '</span>' +
          '<div class="app-id"><div class="app-name">' + a.name + ' <span class="rank-dot">#' + (idx + 1) + '</span></div>' +
          '<div class="app-sub">' + TU.num(d.requests) + ' requests · ' + share.toFixed(1) + '% of tokens</div></div>' +
          '<div class="app-num"><b>' + TU.num(d.tokens) + '</b><span>≈ ' + approx(d.tokens) + '</span></div>' +
        '</div>' +
        '<div class="app-track" aria-hidden="true"><span style="width:' + share.toFixed(1) + '%"></span></div>' +
        '<div class="app-foot"><span class="app-cost ' + info.kind + '" title="' + esc(info.aria) + '"><i></i>' + costText(d, info) + '</span>' +
        '<span class="app-pkr">' + pkrLine(d, info) + '</span></div>' +
      '</div>';
    }).join('');
  }

  function renderPeak() {
    const p = data().peak;
    const panel = TU.$('#peak-panel');
    if (!p) {
      if (panel) panel.classList.add('is-empty');
      TU.setText('#peak-day', '—');
      TU.setText('#peak-month', 'No usage yet');
      TU.setText('#peak-weekday', '');
      TU.setText('#peak-req', '0');
      TU.setText('#peak-tokens', '0');
      TU.setText('#peak-compact', '');
      TU.setText('#peak-price-usd', 'Unknown');
      TU.setText('#peak-price-pkr', 'Unknown');
      TU.setText('#peak-coverage', '0.0%');
      TU.setText('#peak-cost-note', '');
      return;
    }
    if (panel) panel.classList.remove('is-empty');
    const parts = p.date.split('-').map(Number);
    const date = new Date(Date.UTC(parts[0], parts[1] - 1, parts[2]));
    const info = TU.costInfo(p);
    TU.setText('#peak-kicker', 'Highest usage day');
    TU.setText('#peak-day', String(parts[2]).padStart(2, '0'));
    TU.setText('#peak-month', TU.monthsShort[parts[1] - 1] + ' ' + parts[0]);
    TU.setText('#peak-weekday', date.toLocaleDateString('en-US', { weekday: 'long', timeZone: 'UTC' }));
    TU.setText('#peak-req', TU.num(p.requests));
    TU.setText('#peak-tokens', TU.num(p.tokens));
    TU.setText('#peak-compact', '≈ ' + approx(p.tokens));
    const usdEl = TU.$('#peak-price-usd');
    if (usdEl) {
      usdEl.textContent = info.kind === 'free' ? 'Free' : info.label;
      usdEl.className = info.kind;
    }
    const pkrEl = TU.$('#peak-price-pkr');
    if (pkrEl) {
      pkrEl.textContent = pkrRaw(p, info);
      pkrEl.className = info.kind;
    }
    TU.setText('#peak-coverage', Number(p.coverage || 0).toFixed(1) + '%');
    const cov = Number(p.coverage || 0);
    const ring = TU.$('#peak-ring');
    if (ring) ring.style.setProperty('--pct', String(Math.max(0, Math.min(100, cov)).toFixed(1)));
    let note;
    if (info.kind === 'free') note = 'All variants are configured at zero — cost is Free in USD and PKR.';
    else if (info.kind === 'known') note = 'Complete rates configured — USD and PKR convert at FX ' + fx().toFixed(1) + '.';
    else if (info.partial) note = cov.toFixed(1) + '% rated (free only) · ' + (100 - cov).toFixed(1) + '% unpriced — USD/PKR cost Unknown.';
    else note = 'No configured rates cover this day — USD/PKR cost Unknown.';
    TU.setText('#peak-cost-note', note);
    const price = TU.$('#peak-price');
    if (price) price.title = info.aria;
    const wbShare = p.tokens ? p.workbuddy / p.tokens * 100 : 0;
    const ocShare = p.tokens ? p.opencode / p.tokens * 100 : 0;
    const wbBar = TU.$('#peak-wb-bar');
    const ocBar = TU.$('#peak-oc-bar');
    if (wbBar) wbBar.style.width = wbShare.toFixed(1) + '%';
    if (ocBar) ocBar.style.width = ocShare.toFixed(1) + '%';
    TU.setText('#peak-wb', TU.num(p.workbuddy) + ' · ' + wbShare.toFixed(1) + '%');
    TU.setText('#peak-oc', TU.num(p.opencode) + ' · ' + ocShare.toFixed(1) + '%');
  }

  function renderTopModel() {
    const D = data();
    const m = D.models[0];
    if (!m) {
      TU.setText('#top-model-name', 'No models yet');
      TU.setText('#top-model-sub', '');
      TU.setText('#top-model-tokens', '0');
      TU.setText('#top-model-compact', '');
      TU.$('#top-model-track').style.width = '0%';
      TU.setText('#top-model-share', '0%');
      TU.setText('#top-model-pill', 'Unknown');
      TU.setText('#top-model-cost-detail', '');
      TU.setText('#top-model-pkr', '');
      TU.setText('#top-model-vs', '');
      return;
    }
    const total = D.periods.all.total.tokens;
    const share = total ? m.tokens / total * 100 : 0;
    const info = TU.costInfo(m);
    const pill = pillFor(m, info);
    const runner = D.models[1];
    TU.setText('#top-model-name', m.model_name);
    TU.setText('#top-model-sub', m.variants.length + ' variant' + (m.variants.length === 1 ? '' : 's') + ' merged · ' + TU.num(m.requests) + ' requests');
    TU.setText('#top-model-tokens', TU.num(m.tokens));
    TU.setText('#top-model-compact', '≈ ' + approx(m.tokens));
    TU.$('#top-model-track').style.width = share.toFixed(1) + '%';
    TU.setText('#top-model-share', share.toFixed(1) + '%');
    TU.setText('#top-model-pill', pill.text);
    TU.$('#top-model-pill').className = 'pill ' + pill.cls;
    TU.$('#top-model-pill').title = info.aria;
    TU.setText('#top-model-cost-detail', info.kind === 'free' ? 'all variants free' : info.partial ? 'partial rates · ' + Number(m.coverage || 0).toFixed(1) + '% rated' : info.kind === 'known' ? 'complete rates' : 'no rate configured');
    TU.setText('#top-model-pkr', pkrLine(m, info));
    TU.setText('#top-model-vs', runner ? 'Runner-up ' + runner.model_name + ' · ' + approx(runner.tokens) + ' tokens' : '');
  }

  function modelRow(m, idx) {
    const D = data();
    const total = D.periods.all.total.tokens;
    const share = total ? m.tokens / total * 100 : 0;
    const info = TU.costInfo(m);
    const pill = pillFor(m, info);
    const cov = Number(m.coverage || 0);
    const note = info.kind === 'free' ? 'all free' : info.kind === 'known' ? 'complete rates' : info.partial ? 'partial · ' + cov.toFixed(1) + '% rated' : 'no rate';
    const vars = m.variants.length;
    return '<div class="model-row" title="' + esc(m.model_name + ' — ' + info.aria) + '">' +
      '<span class="m-rank">' + String(idx + 1).padStart(2, '0') + '</span>' +
      '<div class="m-id"><div class="m-name">' + esc(m.model_name) + '</div>' +
        '<div class="m-sub">' + vars + ' variant' + (vars === 1 ? '' : 's') + ' merged · ' + TU.num(m.requests) + ' requests</div>' +
        '<div class="m-track" aria-hidden="true"><span style="width:' + share.toFixed(1) + '%"></span></div></div>' +
      '<div class="m-val"><b>' + TU.num(m.tokens) + '</b><span>' + share.toFixed(1) + '% of tokens</span></div>' +
      '<div class="m-cost"><span class="pill ' + pill.cls + '"><i></i>' + pill.text + '</span><small>' + note + '</small></div>' +
    '</div>';
  }

  function renderModels() {
    if (TU.renderExplorer) { TU.renderExplorer(); return; }
    const D = data();
    const rows = D.models.map(modelRow);
    TU.$('#model-list').innerHTML = '<div class="model-col">' + rows.slice(0, 8).join('') + '</div>' +
      '<div class="model-col">' + rows.slice(8).join('') + '</div>';
    TU.setText('#models-count', D.models.length + ' families · variants merged · all time');
  }

  function chartDays() {
    const D = data();
    const all = (D && D.daily ? D.daily.slice() : []).sort(function (a, b) {
      return a.date.localeCompare(b.date);
    });
    const today = (D && D.meta && D.meta.today) || (D && D.today) || '';
    if (state.range === 'month' && today) {
      const month = today.slice(0, 7);
      return all.filter(function (d) { return d.date.slice(0, 7) === month; });
    }
    if (state.range === 'today') return all.slice(-14);
    return all;
  }

  function smoothPath(points) {
    if (!points.length) return '';
    if (points.length === 1) return 'M ' + points[0][0].toFixed(1) + ' ' + points[0][1].toFixed(1);
    let d = 'M ' + points[0][0].toFixed(1) + ' ' + points[0][1].toFixed(1);
    for (let i = 0; i < points.length - 1; i++) {
      const p0 = points[Math.max(0, i - 1)];
      const p1 = points[i];
      const p2 = points[i + 1];
      const p3 = points[Math.min(points.length - 1, i + 2)];
      const c1x = p1[0] + (p2[0] - p0[0]) / 6;
      const c1y = p1[1] + (p2[1] - p0[1]) / 6;
      const c2x = p2[0] - (p3[0] - p1[0]) / 6;
      const c2y = p2[1] - (p3[1] - p1[1]) / 6;
      d += ' C ' + c1x.toFixed(1) + ' ' + c1y.toFixed(1) + ', ' +
        c2x.toFixed(1) + ' ' + c2y.toFixed(1) + ', ' +
        p2[0].toFixed(1) + ' ' + p2[1].toFixed(1);
    }
    return d;
  }

  function renderChart() {
    const days = chartDays();
    const svg = $('#chart-svg');
    const tip = $('#chart-tip');
    if (!svg || !days.length) {
      if (svg) svg.innerHTML = '';
      TU.setText('#chart-sub', 'No daily history yet');
      TU.setText('#chart-peak-label', '');
      TU.$('#chart-axis').innerHTML = '';
      return;
    }
    const W = 1000, H = 200, top = 10, bottom = 6;
    const max = Math.max.apply(null, days.map(function (d) { return Number(d.tokens) || 0; }).concat([1]));
    const x = function (i) { return days.length === 1 ? W / 2 : (i / (days.length - 1)) * W; };
    const y = function (v) { return H - bottom - (v / max) * (H - top - bottom); };
    const wb = days.map(function (d, i) { return [x(i), y(Number(d.workbuddy) || 0)]; });
    const total = days.map(function (d, i) { return [x(i), y(Number(d.tokens) || 0)]; });
    const base = H - bottom;
    const wbArea = smoothPath(wb) + ' L ' + x(days.length - 1).toFixed(1) + ' ' + base + ' L ' + x(0).toFixed(1) + ' ' + base + ' Z';
    const totalArea = smoothPath(total) + ' L ' + x(days.length - 1).toFixed(1) + ' ' + base + ' L ' + x(0).toFixed(1) + ' ' + base + ' Z';

    let peakIdx = 0;
    days.forEach(function (d, i) { if (d.tokens > days[peakIdx].tokens) peakIdx = i; });
    const peak = days[peakIdx];
    TU.setText('#chart-sub', days.length + ' days · ' + approx(max) + ' tokens at peak');
    TU.setText('#chart-peak-label', 'Peak ' + approx(peak.tokens) + ' · ' + TU.dateShort(peak.date));

    const cAccent = cssVar('--accent', '#7c9cff');
    const cAccent2 = cssVar('--accent-2', '#5eead4');
    const cInk = cssVar('--ink', '#eef2fb');
    const cBg = cssVar('--bg-0', '#07090f');
    const gridLine = cssVar('--grid-line', 'rgba(255,255,255,0.09)');

    const grid = [0.25, 0.5, 0.75].map(function (f) {
      const gy = (top + (H - top - bottom) * f).toFixed(1);
      return '<line x1="0" y1="' + gy + '" x2="' + W + '" y2="' + gy + '" stroke="' + gridLine + '" stroke-width="1" vector-effect="non-scaling-stroke"/>';
    }).join('');

    const ticks = [0, Math.floor((days.length - 1) / 2), days.length - 1];
    const vgrid = ticks.map(function (i) {
      return '<line x1="' + x(i).toFixed(1) + '" y1="0" x2="' + x(i).toFixed(1) + '" y2="' + H + '" stroke="' + gridLine + '" stroke-width="1" vector-effect="non-scaling-stroke"/>';
    }).join('');

    svg.innerHTML =
      '<defs>' +
        '<linearGradient id="cgTotal" x1="0" y1="0" x2="0" y2="1">' +
          '<stop offset="0%" stop-color="' + cAccent + '" stop-opacity="0.34"/>' +
          '<stop offset="70%" stop-color="' + cAccent + '" stop-opacity="0.06"/>' +
          '<stop offset="100%" stop-color="' + cAccent + '" stop-opacity="0"/>' +
        '</linearGradient>' +
        '<linearGradient id="cgWb" x1="0" y1="0" x2="0" y2="1">' +
          '<stop offset="0%" stop-color="' + cAccent2 + '" stop-opacity="0.3"/>' +
          '<stop offset="100%" stop-color="' + cAccent2 + '" stop-opacity="0.02"/>' +
        '</linearGradient>' +
        '<linearGradient id="cgLine" x1="0" y1="0" x2="1" y2="0">' +
          '<stop offset="0%" stop-color="' + cAccent2 + '"/>' +
          '<stop offset="55%" stop-color="' + cAccent + '"/>' +
          '<stop offset="100%" stop-color="' + cssVar('--accent-3', '#b794ff') + '"/>' +
        '</linearGradient>' +
        '<filter id="cgGlow" x="-20%" y="-40%" width="140%" height="180%">' +
          '<feGaussianBlur stdDeviation="6"/>' +
        '</filter>' +
      '</defs>' +
      grid + vgrid +
      '<path d="' + totalArea + '" fill="url(#cgTotal)"/>' +
      '<path d="' + wbArea + '" fill="url(#cgWb)"/>' +
      '<path d="' + smoothPath(total) + '" fill="none" stroke="url(#cgLine)" stroke-width="7" opacity="0.26" filter="url(#cgGlow)" vector-effect="non-scaling-stroke" stroke-linecap="round"/>' +
      '<path d="' + smoothPath(wb) + '" fill="none" stroke="' + cAccent2 + '" stroke-opacity="0.5" stroke-width="1.1" vector-effect="non-scaling-stroke" stroke-linecap="round"/>' +
      '<path d="' + smoothPath(total) + '" fill="none" stroke="url(#cgLine)" stroke-width="2.3" vector-effect="non-scaling-stroke" stroke-linecap="round"/>' +
      '<circle cx="' + x(peakIdx).toFixed(1) + '" cy="' + y(peak.tokens).toFixed(1) + '" r="10" fill="' + cAccent + '" fill-opacity="0.2"/>' +
      '<circle cx="' + x(peakIdx).toFixed(1) + '" cy="' + y(peak.tokens).toFixed(1) + '" r="3.5" fill="' + cAccent + '" stroke="' + cBg + '" stroke-width="1.5"/>' +
      '<line id="chart-cross" x1="0" y1="0" x2="0" y2="' + H + '" stroke="' + cInk + '" stroke-opacity="0.4" stroke-width="1" stroke-dasharray="3 3" vector-effect="non-scaling-stroke" visibility="hidden"/>' +
      '<circle id="chart-dot" cx="0" cy="0" r="4.5" fill="' + cInk + '" stroke="' + cBg + '" stroke-width="1.5" visibility="hidden"/>' +
      '<rect id="chart-hit" x="0" y="0" width="' + W + '" height="' + H + '" fill="transparent"/>';

    TU.$('#chart-axis').innerHTML = ticks.map(function (i) {
      return '<span>' + esc(TU.dateMedium(days[i].date)) + '</span>';
    }).join('');

    const hit = $('#chart-hit');
    const cross = $('#chart-cross');
    const dot = $('#chart-dot');
    hit.addEventListener('mousemove', function (e) {
      const rect = svg.getBoundingClientRect();
      const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
      const i = days.length === 1 ? 0 : Math.round(ratio * (days.length - 1));
      const d = days[i];
      const cx = x(i);
      cross.setAttribute('x1', cx);
      cross.setAttribute('x2', cx);
      cross.setAttribute('visibility', 'visible');
      dot.setAttribute('cx', cx);
      dot.setAttribute('cy', y(d.tokens));
      dot.setAttribute('visibility', 'visible');
      tip.hidden = false;
      tip.innerHTML =
        '<div class="chart-tip-date">' + esc(TU.dateLong(d.date)) + '</div>' +
        '<div class="chart-tip-total">' + TU.num(d.tokens) + ' <span>tokens</span></div>' +
        '<div class="chart-tip-split"><span><i class="dot wb"></i>' + TU.num(d.workbuddy) + '</span>' +
        '<span><i class="dot oc"></i>' + TU.num(d.opencode) + '</span>' +
        '<span>' + TU.num(d.requests) + ' req</span></div>';
      const left = Math.max(8, Math.min(rect.width - 190, ratio * rect.width - 90));
      tip.style.left = left + 'px';
    });
    hit.addEventListener('mouseleave', function () {
      cross.setAttribute('visibility', 'hidden');
      dot.setAttribute('visibility', 'hidden');
      tip.hidden = true;
    });
  }


  function renderHeatmap() {
    const D = data();
    const host = TU.$('#heatmap');
    const tip = TU.$('#heatmap-tip');
    if (!host) return;
    const daily = (D && D.daily ? D.daily.slice() : []).filter(function (d) { return d.tokens > 0; });
    if (!daily.length) {
      host.innerHTML = '';
      TU.setText('#heatmap-range', 'No activity yet');
      return;
    }
    const byDate = new Map();
    daily.forEach(function (d) { byDate.set(d.date, d); });
    const dates = daily.map(function (d) { return d.date; }).sort();
    const first = Date.parse(dates[0] + 'T00:00:00Z');
    const last = Date.parse(dates[dates.length - 1] + 'T00:00:00Z');
    const max = Math.max.apply(null, daily.map(function (d) { return d.tokens; }).concat([1]));
    const days = Math.round((last - first) / 86400000) + 1;
    let html = '';
    for (let t = first; t <= last; t += 86400000) {
      const iso = new Date(t).toISOString().slice(0, 10);
      const d = byDate.get(iso);
      const ratio = d ? d.tokens / max : 0;
      const level = !d ? 0 : ratio > 0.75 ? 4 : ratio > 0.5 ? 3 : ratio > 0.25 ? 2 : 1;
      const label = d ? TU.dateMedium(iso) + ' · ' + TU.num(d.tokens) + ' tokens' : TU.dateMedium(iso) + ' · no usage';
      html += '<i data-l="' + level + '" data-date="' + iso + '" data-tokens="' + (d ? d.tokens : 0) + '" data-req="' + (d ? d.requests : 0) + '" title="' + esc(label) + '"></i>';
    }
    host.innerHTML = html;
    TU.setText('#heatmap-range', days + ' days · ' + daily.length + ' active');

    if (tip) {
      host.querySelectorAll('i').forEach(function (cell) {
        cell.addEventListener('mouseenter', function () {
          const tokens = Number(cell.dataset.tokens || 0);
          const req = Number(cell.dataset.req || 0);
          const date = TU.dateMedium(cell.dataset.date);
          tip.hidden = false;
          tip.textContent = tokens > 0
            ? date + ' · ' + TU.num(tokens) + ' tokens · ' + TU.num(req) + ' req'
            : date + ' · no usage';
        });
        cell.addEventListener('mouseleave', function () { tip.hidden = true; });
      });
    }
  }

  function renderRange() {
    renderTotal(state.range);
    renderApps(state.range);
    renderChart();
  }

  function selectRange(key) {
    if (!ranges()[key] || state.range === key) return;
    state.range = key;
    TU.$$('.seg button').forEach(function (b) {
      b.setAttribute('aria-pressed', String(b.dataset.range === key));
    });
    renderRange();
  }

  function renderAll() {
    renderMeta();
    renderRange();
    renderPeak();
    renderHeatmap();
    renderTopModel();
    renderModels();
  }

  TU.$$('.seg button').forEach(function (b) {
    b.addEventListener('click', function () { selectRange(b.dataset.range); });
  });

  const fxBtn = $('#fx-btn');
  const fxPop = $('#fx-pop');
  function closeFx() {
    fxPop.hidden = true;
    fxBtn.setAttribute('aria-expanded', 'false');
  }
  fxBtn.addEventListener('click', function (e) {
    e.stopPropagation();
    const open = fxPop.hidden;
    fxPop.hidden = !open;
    fxBtn.setAttribute('aria-expanded', String(open));
  });
  fxPop.addEventListener('click', function (e) { e.stopPropagation(); });
  document.addEventListener('click', closeFx);
  document.addEventListener('keydown', function (e) { if (e.key === 'Escape') closeFx(); });

  TU.render = renderAll;
  TU.selectRange = selectRange;
  TU.setFx = function (value) { state.fx = value; };
})();
