/* Model explorer: search, sort and expandable variant/rate rows. */
(function () {
  'use strict';
  const TU = window.TU;
  const esc = TU.escapeHtml;
  const $ = TU.$;
  const state = { query: '', sort: 'tokens', expanded: new Set() };

  function approx(n) {
    if (n >= 1e9) return TU.compact(n, 3);
    if (n >= 1e6) return TU.compact(n, 2);
    return TU.compact(n, 1);
  }
  function fx() { return TU.getFx ? TU.getFx() : 278.5; }
  function pkrLabel(item, info) {
    const known = Number(item.known_cost || 0);
    if (info.kind === 'free') return 'Free';
    if (info.kind === 'known') return TU.pkr(known, fx());
    if (info.kind === 'partial') return TU.pkr(known, fx()) + ' + unknown';
    return 'Unknown';
  }
  function pillFor(item, info) {
    if (info.kind === 'free') return { text: 'Free', cls: 'free' };
    if (info.kind === 'known') return { text: info.label, cls: 'known' };
    if (info.kind === 'partial' && Number(item.known_cost || 0) > 0) return { text: 'Partial', cls: 'partial' };
    return { text: 'Unknown', cls: 'unknown' };
  }

  function variantsFor(model) {
    const D = window.TOKEN_USAGE;
    const list = (D && D.variants) || [];
    return list.filter(function (v) {
      return model.variants.indexOf(v.variant_key) >= 0;
    }).sort(function (a, b) { return b.tokens - a.tokens; });
  }

  function variantHtml(v) {
    const info = TU.costInfo(v);
    const rates = Object.keys(v.rates || {}).sort().map(function (k) {
      return '<span class="rate"><b>' + esc(k) + '</b> ' + Number(v.rates[k]).toFixed(4) + '</span>';
    }).join('');
    const rateText = rates || 'No model rate';
    return '<div class="variant-row">' +
      '<div class="variant-main">' +
        '<span class="variant-tool ' + esc(v.tool) + '">' + esc(v.tool) + '</span>' +
        '<span class="variant-key" title="' + esc(v.variant_key) + '">' + esc(v.variant_key) + '</span>' +
        '<span class="variant-tokens">' + TU.num(v.tokens) + ' tokens</span>' +
        '<span class="pill ' + info.kind + '">' + esc(info.label) + '</span>' +
        '<span class="variant-pkr">' + esc(pkrLabel(v, info)) + '</span>' +
      '</div>' +
      '<div class="variant-rates">' + rateText + '</div>' +
    '</div>';
  }

  function modelHtml(m, idx) {
    const D = window.TOKEN_USAGE;
    const total = D.periods.all.total.tokens;
    const share = total ? m.tokens / total * 100 : 0;
    const info = TU.costInfo(m);
    const pill = pillFor(m, info);
    const pkr = pkrLabel(m, info);
    const vars = m.variants.length;
    const open = state.expanded.has(m.model_key);
    const details = open
      ? '<div class="variant-list" id="variants-' + esc(m.model_key) + '">' +
          (variantsFor(m).map(variantHtml).join('') || '<div class="variant-empty">No variant details recorded.</div>') +
        '</div>'
      : '';
    return '<div class="model-entry">' +
      '<button type="button" class="model-row" data-model="' + esc(m.model_key) + '" aria-expanded="' + open + '"' +
        (open ? ' aria-controls="variants-' + esc(m.model_key) + '"' : '') +
        ' title="' + esc(m.model_name + ' — ' + info.aria + ' · ' + pkr) + '">' +
        '<span class="m-rank">' + String(idx + 1).padStart(2, '0') + '</span>' +
        '<div class="m-id"><div class="m-name">' + esc(m.model_name) + '<span class="expand-caret" aria-hidden="true">▸</span></div>' +
          '<div class="m-sub">' + vars + ' variant' + (vars === 1 ? '' : 's') + ' merged · ' + TU.num(m.requests) + ' requests</div>' +
          '<div class="m-track" aria-hidden="true"><span style="width:' + share.toFixed(1) + '%"></span></div></div>' +
        '<div class="m-val"><b>' + TU.num(m.tokens) + '</b><span>' + share.toFixed(1) + '% of tokens · ≈ ' + approx(m.tokens) + '</span></div>' +
        '<div class="m-cost"><span class="pill ' + pill.cls + '"><i></i>' + pill.text + '</span><small>' + esc(pkr) + '</small></div>' +
      '</button>' + details +
    '</div>';
  }

  function filteredModels() {
    const D = window.TOKEN_USAGE;
    const q = state.query.trim().toLowerCase();
    const list = (D && D.models ? D.models.slice() : []).filter(function (m) {
      if (!q) return true;
      return m.model_name.toLowerCase().indexOf(q) >= 0 ||
        m.model_key.toLowerCase().indexOf(q) >= 0 ||
        m.variants.some(function (v) { return v.toLowerCase().indexOf(q) >= 0; });
    });
    list.sort(function (a, b) {
      if (state.sort === 'name') return a.model_name.localeCompare(b.model_name);
      if (state.sort === 'requests') return b.requests - a.requests;
      if (state.sort === 'cost') return Number(b.known_cost || 0) - Number(a.known_cost || 0);
      return b.tokens - a.tokens;
    });
    return list;
  }

  function renderExplorer() {
    const D = window.TOKEN_USAGE;
    const rows = filteredModels().map(modelHtml);
    TU.$('#model-list').innerHTML = '<div class="model-col">' + rows.slice(0, 8).join('') + '</div>' +
      '<div class="model-col">' + rows.slice(8).join('') + '</div>';
    const total = (D && D.models) ? D.models.length : 0;
    TU.setText('#models-count', rows.length === total
      ? total + ' families · variants merged · all time'
      : rows.length + ' of ' + total + ' families');

    TU.$$('#model-list .model-row').forEach(function (row) {
      row.addEventListener('click', function () {
        const key = row.dataset.model;
        if (state.expanded.has(key)) state.expanded.delete(key);
        else state.expanded.add(key);
        renderExplorer();
      });
    });
  }

  TU.$$('#model-search').forEach(function (input) {
    input.addEventListener('input', function () { state.query = input.value; renderExplorer(); });
  });
  TU.$$('#model-sort').forEach(function (select) {
    select.addEventListener('change', function () { state.sort = select.value; renderExplorer(); });
  });

  TU.renderExplorer = renderExplorer;
  TU.explorerState = state;
})();
