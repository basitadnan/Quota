/* Shared real-data helpers for the token-usage dashboard. */
(function () {
  const intFmt = new Intl.NumberFormat('en-US');
  const MONTHS_SHORT = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  const MONTHS_LONG = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

  function num(n) {
    return intFmt.format(n || 0);
  }

  function compact(n, digits) {
    if (digits === undefined) digits = 2;
    const abs = Math.abs(n || 0);
    if (abs >= 1e9) return trim((n / 1e9).toFixed(digits)) + 'B';
    if (abs >= 1e6) return trim((n / 1e6).toFixed(digits)) + 'M';
    if (abs >= 1e3) return trim((n / 1e3).toFixed(digits)) + 'K';
    return String(n || 0);
  }

  function trim(text) {
    return text.replace(/\.0+$/, '').replace(/(\.\d*?)0+$/, '$1');
  }

  function pct(part, whole) {
    if (!whole) return '0%';
    return ((part / whole) * 100).toFixed(1) + '%';
  }

  function usd(n) {
    return '$' + Number(n || 0).toFixed(4);
  }

  function dateParts(iso) {
    const p = iso.split('-').map(Number);
    return { year: p[0], month: p[1], day: p[2] };
  }

  function dateLong(iso) {
    const p = dateParts(iso);
    return p.day + ' ' + MONTHS_LONG[p.month - 1] + ' ' + p.year;
  }

  function dateShort(iso) {
    const p = dateParts(iso);
    return p.day + ' ' + MONTHS_SHORT[p.month - 1];
  }

  function dateMedium(iso) {
    const p = dateParts(iso);
    return p.day + ' ' + MONTHS_SHORT[p.month - 1] + ' ' + p.year;
  }

  /**
   * Cost presentation rules used by every mockup:
   * - free: all tokens on variants configured at zero -> "Free" (never "$0")
   * - unknown: no estimate is shown, never "$0"
   * - partial with positive known cost: "$X + unknown"
   * - partial with no positive known cost: "Unknown" + "partial rates" detail
   */
  function costInfo(item) {
    const state = item.cost_state || 'unknown';
    const coverage = Number(item.coverage || 0);
    const known = Number(item.known_cost || 0);
    const coverageText = coverage >= 99.95 ? '100%' : coverage.toFixed(1) + '%';

    if (state === 'free') {
      return {
        kind: 'free',
        badge: 'FREE',
        label: 'Free',
        detail: 'all variants configured at zero',
        coverageText: coverageText + ' of tokens rated',
        partial: false,
        aria: 'Free. Every token in this row belongs to a variant configured at zero.'
      };
    }
    if (state === 'known') {
      return {
        kind: 'known',
        badge: 'KNOWN',
        label: usd(known),
        detail: 'complete rates configured',
        coverageText: coverageText + ' of tokens rated',
        partial: false,
        aria: 'Estimated cost ' + usd(known) + '. Complete rates are configured.'
      };
    }
    if (state === 'partial') {
      const partial = true;
      if (known > 0) {
        return {
          kind: 'partial',
          badge: 'PARTIAL',
          label: usd(known) + ' + unknown',
          detail: 'partial rates · ' + coverageText + ' of tokens rated',
          coverageText: coverageText + ' of tokens rated',
          partial,
          aria: 'Partial estimate: ' + usd(known) + ' known, plus an unpriced amount that is unknown. ' + coverageText + ' of tokens have configured rates.'
        };
      }
      return {
        kind: 'partial',
        badge: 'UNKNOWN',
        label: 'Unknown',
        detail: 'partial rates · ' + coverageText + ' rated (free only); paid tokens unpriced',
        coverageText: coverageText + ' rated',
        partial,
        aria: 'Cost unknown. ' + coverageText + ' of tokens are on free variants; the rest have no configured rate. No dollar estimate is shown.'
      };
    }
    return {
      kind: 'unknown',
      badge: 'UNKNOWN',
      label: 'Unknown',
      detail: 'no rates for paid tokens',
      coverageText: coverageText + ' of tokens rated',
      partial: false,
      aria: 'Cost unknown. Paid tokens have no configured rate. No dollar estimate is shown.'
    };
  }

  function monthlySeries() {
    const D = window.TOKEN_USAGE;
    if (!D || !D.daily) return [];
    const buckets = new Map();
    D.daily.forEach(function (d) {
      const key = d.date.slice(0, 7);
      if (!buckets.has(key)) {
        buckets.set(key, { month: key, tokens: 0, opencode: 0, workbuddy: 0, requests: 0 });
      }
      const b = buckets.get(key);
      b.tokens += d.tokens;
      b.opencode += d.opencode;
      b.workbuddy += d.workbuddy;
      b.requests += d.requests;
    });
    return Array.from(buckets.values()).map(function (b) {
      const parts = b.month.split('-').map(Number);
      b.label = MONTHS_SHORT[parts[1] - 1];
      b.longLabel = MONTHS_LONG[parts[1] - 1] + ' ' + parts[0];
      return b;
    });
  }

  function dailySeries() {
    const D = window.TOKEN_USAGE;
    if (!D || !D.daily || !D.daily.length) return [];
    const map = new Map(D.daily.map(function (d) { return [d.date, d]; }));
    const dates = D.daily.map(function (d) { return d.date; }).sort();
    const start = Date.parse(dates[0] + 'T00:00:00Z');
    const end = Date.parse(dates[dates.length - 1] + 'T00:00:00Z');
    const out = [];
    for (let t = start; t <= end; t += 86400000) {
      const iso = new Date(t).toISOString().slice(0, 10);
      out.push(map.get(iso) || { date: iso, tokens: 0, opencode: 0, workbuddy: 0, requests: 0 });
    }
    return out;
  }

  function escapeHtml(text) {
    return String(text).replace(/[&<>"']/g, function (c) {
      return { '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c];
    });
  }

  function $(sel, root) {
    return (root || document).querySelector(sel);
  }

  function $$(sel, root) {
    return Array.from((root || document).querySelectorAll(sel));
  }

  function setText(sel, value, root) {
    $$(sel, root).forEach(function (el) { el.textContent = value; });
  }

  /** Rust snapshots nest Metric under `metric`; rows are flattened for views. */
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

  window.TU = {
    get data() { return window.TOKEN_USAGE; },
    num: num,
    compact: compact,
    pct: pct,
    usd: usd,
    dateLong: dateLong,
    dateShort: dateShort,
    dateMedium: dateMedium,
    costInfo: costInfo,
    monthlySeries: monthlySeries,
    dailySeries: dailySeries,
    escapeHtml: escapeHtml,
    flattenMetric: flattenMetric,
    $: $,
    $$: $$,
    setText: setText,
    monthsShort: MONTHS_SHORT
  };
})();
