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
  function pillFor(item, info) {
    if (info.kind === 'free') return { text: 'Free', cls: 'free' };
    if (info.kind === 'known') return { text: info.label, cls: 'known' };
    if (info.partial && Number(item.known_cost || 0) > 0) return { text: 'Partial', cls: 'partial' };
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
    const rateText = v.free_rule ? 'Configured free' : rates || 'No rates configured';
    return '<div class="variant-row">' +
      '<div class="variant-main">' +
        '<span class="variant-tool ' + esc(v.tool) + '">' + esc(v.tool) + '</span>' +
        '<span class="variant-key" title="' + esc(v.variant_key) + '">' + esc(v.variant_key) + '</span>' +
        '<span class="variant-tokens">' + TU.num(v.tokens) + ' tokens</span>' +
        '<span class="pill ' + info.kind + '">' + esc(info.label) + '</span>' +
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
    const cov = Number(m.coverage || 0);
    const note = info.kind === 'free' ? 'all free' : info.kind === 'known' ? 'complete rates' : info.partial ? 'partial · ' + cov.toFixed(1) + '% rated' : 'no rate';
    const vars = m.variants.length;
    const open = state.expanded.has(m.model_key);
    const details = open
      ? '<div class="variant-list" id="variants-' + esc(m.model_key) + '">' +
          (variantsFor(m).map(variantHtml).join('') || '<div class="variant-empty">No variant details recorded.</div>') +
        '</div>'
      : '';
