(function () {
  "use strict";

  function setHtml(el, html) {
    const isTable = html.startsWith("<thead");
    const doc = new DOMParser().parseFromString(isTable ? "<table>" + html + "</table>" : html, "text/html");
    el.replaceChildren(...(isTable ? doc.querySelector("table") : doc.body).childNodes);
  }


  const state = {
    scenarios: [],
    scenarioByName: {},
    titleByLabel: {},
    charts: {},
    chartData: {},
    lastKpis: null,
    lastRequests: {},
    hiddenSeries: {},
    ledgerCsv: "",
    ledgerRows: [],
    ledgerHighlights: [],
    activeChartKey: "balances",
    version: "0.2.0",
    taxYear: 2026,
    taxState: null,
    taxStateSource: null,
    statePresets: [],
    historicalCrises: [],
    libraryScenarios: [],
    realDollars: false,
    currencySymbol: "$",
    numberLocale: "en-US",
    activeJobId: null,
    mode: "app-window",
    studioDirty: false,
    studioSaveTimer: null,
    lastRemoved: null,
    undoTimer: null,
    studioBase: null,
    studio: {
      start: "2026-01-01",
      days: 365,
      seed: 42,
      taxEnabled: false,
      taxYear: 2026,
      filingStatus: "single",
      stateCode: "",
      ssEnabled: false,
      ssStartDate: "2050-01-01",
      ssMonthlyBenefit: 2500,
      rmdEnabled: false,
      birthDate: "1960-01-01",
      accounts: [
        { name: "checking", kind: "checking", balance: 4000, ratePct: "0", rateUneditable: false, _raw: null, _shown: null },
        { name: "hysa", kind: "hysa", balance: 15000, ratePct: "4.5", rateUneditable: false, _raw: null, _shown: null }
      ],
      paychecks: [
        { name: "Salary", annualSalary: 95000, frequency: "biweekly", contribPct: "4", schedEditable: true, _raw: null, _shown: null }
      ],
      flows: [
        { name: "Rent", type: "expense", scheduleType: "monthly", amount: 1800, amountEditable: true, schedEditable: true, from: "checking", to: "", _raw: null, _shown: null }
      ],
      events: [],
      policies: [],
      goals: [{ name: "Emergency Buffer", kind: "net_worth", target_amount: 25000 }],
      rawConfig: null,
      _shownMeta: null
    }
  };

  function setStatus(message, isError) {
    const el = document.getElementById("statusBanner");
    if (!el) return;
    el.textContent = message;
    el.classList.toggle("is-error", Boolean(isError));
  }

  function formatDurationLabel(baseMessage, elapsedSec) {
    if (!baseMessage) return "Done in " + elapsedSec + " s.";
    if (baseMessage.includes("Done in")) return baseMessage;
    return baseMessage + " Done in " + elapsedSec + " s.";
  }

  async function withBusy(label, task, jobId) {
    const buttons = Array.from(document.querySelectorAll("button[data-busy-lock]"));
    const cancelBtn = document.querySelector('[data-testid="sim.cancel_btn"]');
    const started = Date.now();
    state.activeJobId = jobId || null;
    buttons.forEach(function (btn) { btn.disabled = true; });
    if (cancelBtn) {
      cancelBtn.hidden = !jobId;
      cancelBtn.disabled = false;
    }
    document.body.setAttribute("aria-busy", "true");
    setStatus(label + " 0 s", false);
    const tick = window.setInterval(function () {
      const secs = Math.round((Date.now() - started) / 1000);
      setStatus(label + " " + secs + " s", false);
    }, 1000);
    try {
      const result = await task();
      return { value: result, elapsedSec: Math.round((Date.now() - started) / 1000) };
    } finally {
      window.clearInterval(tick);
      state.activeJobId = null;
      if (cancelBtn) cancelBtn.hidden = true;
      buttons.forEach(function (btn) { btn.disabled = false; });
      document.body.removeAttribute("aria-busy");
    }
  }

  function updateFooter() {
    const footerEl = document.getElementById("footerSummary");
    if (!footerEl) return;
    const statePart = state.taxState ? (" | State: " + state.taxState + " (" + state.taxYear + ")") : "";
    footerEl.textContent =
      "TimeIsMoneySim v" + state.version +
      " | US federal tax tables: " + state.taxYear +
      statePart +
      " | Estimates for learning and planning. Not financial, tax or investment advice." +
      " | Your scenarios stay on this computer.";
  }

  window.addEventListener("error", function (event) {
    setStatus("Unexpected interface error: " + (event.message || "Unknown failure"), true);
  });

  window.addEventListener("unhandledrejection", function (event) {
    setStatus("Request did not finish cleanly: " + (event.reason ? String(event.reason) : "Unknown error"), true);
  });

  function formatUsd(value) {
    const n = Number(value) || 0;
    const sym = state.currencySymbol || "$";
    const loc = state.numberLocale || "en-US";
    let body;
    try {
      body = Math.abs(n).toLocaleString(loc, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    } catch (_err) {
      body = Math.abs(n).toLocaleString("en-US", { minimumFractionDigits: 2, maximumFractionDigits: 2 });
    }
    return (n < 0 ? "-" + sym : sym) + body;
  }

  function formatCompactUsd(value) {
    const num = Number(value || 0);
    const abs = Math.abs(num);
    const sign = num < 0 ? "-" : "";
    const sym = state.currencySymbol || "$";
    if (abs >= 1000000) return sign + sym + (abs / 1000000).toFixed(2) + "M";
    if (abs >= 1000) return sign + sym + (abs / 1000).toFixed(1) + "k";
    return sign + sym + Math.round(abs);
  }

  function yAxisUnitLabel(isReal) {
    const sym = state.currencySymbol || "$";
    return sym + (isReal ? " (Today's Dollars)" : " (Nominal)");
  }

  function getThemeTokens() {
    const cs = getComputedStyle(document.documentElement);
    function token(name, fallback) {
      const tokenValue = cs.getPropertyValue(name).trim();
      return tokenValue || fallback;
    }
    return {
      bgCard: token("--bg-card", "Canvas"),
      bgSurface: token("--bg-surface", "Canvas"),
      textPrimary: token("--text-primary", "CanvasText"),
      textSecondary: token("--text-secondary", "CanvasText"),
      textMuted: token("--text-muted", "GrayText"),
      border: token("--border", "GrayText"),
      accent: token("--accent", "Highlight"),
      chartGrid: token("--chart-grid", "GrayText"),
      danger: token("--chart-danger", "Crimson"),
      series: [
        token("--chart-series-1", "LimeGreen"),
        token("--chart-series-2", "DeepSkyBlue"),
        token("--chart-series-3", "Orange"),
        token("--chart-series-4", "MediumOrchid"),
        token("--chart-series-5", "HotPink"),
        token("--chart-series-6", "Turquoise")
      ]
    };
  }

  const SVG_NAMESPACE = ["http:", "", "www.w3.org", "2000", "svg"].join("/");

  function scaleY(value, axis, padT, plotH) {
    const span = Math.max(axis.max - axis.min, 1e-6);
    const fraction = (value - axis.min) / span;
    return padT + plotH - fraction * plotH;
  }

  function scaleXIndex(index, count, padL, plotW) {
    if (count <= 1) {
      return padL + plotW * 0.5;
    }
    const fraction = index / (count - 1);
    return padL + fraction * plotW;
  }

  function scaleXValue(value, axis, padL, plotW) {
    const span = Math.max(axis.max - axis.min, 1e-6);
    const fraction = (value - axis.min) / span;
    return padL + fraction * plotW;
  }

  function createSvgNode(tag, attrs) {
    const el = document.createElementNS(SVG_NAMESPACE, tag);
    Object.keys(attrs || {}).forEach(function (key) {
      el.setAttribute(key, String(attrs[key]));
    });
    return el;
  }

  function appendSafeSvgText(svg, x, y, rawText, opts, placedBoxes) {
    const maxChars = (opts && opts.maxChars) ? opts.maxChars : 24;
    const label = String(rawText || "").slice(0, maxChars);
    if (!label) return false;
    const fontSize = Math.max(12, Number((opts && opts.fontSize) || 12));
    const anchor = (opts && opts.textAnchor) || "start";
    const baseline = (opts && opts.dominantBaseline) || "middle";
    const width = Math.max(12, label.length * fontSize * 0.62);
    const height = fontSize * 1.25;
    let left = x;
    if (anchor === "middle") left = x - width * 0.5;
    else if (anchor === "end") left = x - width;
    let top = y - height * 0.5;
    if (baseline === "hanging") top = y;
    else if (baseline === "auto") top = y - height;
    const box = { left: left - 2, right: left + width + 2, top: top - 2, bottom: top + height + 2 };
    if (box.left < 0 || box.right > 920) return false;
    const hasOverlap = (placedBoxes || []).some(function (other) {
      return !(box.right <= other.left || box.left >= other.right || box.bottom <= other.top || box.top >= other.bottom);
    });
    if (hasOverlap) return false;
    if (placedBoxes) placedBoxes.push(box);
    const textEl = createSvgNode("text", {
      x: x.toFixed(1),
      y: y.toFixed(1),
      fill: (opts && opts.fill) || "currentColor",
      "font-size": String(fontSize),
      "font-weight": (opts && opts.fontWeight) || "500",
      "text-anchor": anchor,
      "dominant-baseline": baseline
    });
    textEl.textContent = label;
    svg.appendChild(textEl);
    return true;
  }

  function computeAxisTicks(values, includeZero) {
    let minVal = includeZero ? 0 : Infinity;
    let maxVal = includeZero ? 0 : -Infinity;
    values.forEach(function (val) {
      if (val === null || val === undefined || !isFinite(val)) return;
      if (val < minVal) minVal = val;
      if (val > maxVal) maxVal = val;
    });
    if (!isFinite(minVal) || !isFinite(maxVal)) {
      minVal = 0;
      maxVal = 100;
    }
    if (Math.abs(maxVal - minVal) < 1e-6) {
      const pad = Math.max(100, Math.abs(minVal) * 0.1);
      minVal -= pad;
      maxVal += pad;
    } else {
      const pad = (maxVal - minVal) * 0.08;
      if (!includeZero || minVal < 0) minVal -= pad;
      if (!includeZero || maxVal > 0) maxVal += pad;
    }
    const ticks = [];
    const steps = 4;
    for (let i = 0; i <= steps; i += 1) {
      ticks.push(minVal + ((maxVal - minVal) * i) / steps);
    }
    return { min: minVal, max: maxVal, ticks: ticks };
  }

  function isSeriesHidden(chartKey, seriesName) {
    return Boolean(state.hiddenSeries[chartKey] && state.hiddenSeries[chartKey][seriesName]);
  }

  function toggleSeriesVisibility(chartKey, seriesName, rerenderFn) {
    if (!state.hiddenSeries[chartKey]) state.hiddenSeries[chartKey] = {};
    state.hiddenSeries[chartKey][seriesName] = !state.hiddenSeries[chartKey][seriesName];
    rerenderFn();
  }

  function buildSvgChartShell(host, title, badges, chartKey, legendItems, rerenderFn) {
    host.textContent = "";
    const header = document.createElement("div");
    header.className = "svg-chart-header";
    const h3 = document.createElement("h3");
    h3.className = "svg-chart-title";
    h3.textContent = title;
    header.appendChild(h3);
    if (badges && badges.length > 0) {
      const metaRow = document.createElement("div");
      metaRow.className = "svg-meta-row";
      badges.forEach(function (text) {
        const badge = document.createElement("span");
        badge.className = "svg-badge";
        badge.textContent = text;
        metaRow.appendChild(badge);
      });
      header.appendChild(metaRow);
    }
    host.appendChild(header);

    if (legendItems && legendItems.length > 0) {
      const legend = document.createElement("div");
      legend.className = "svg-legend";
      for (let idx = 0; idx < legendItems.length; idx += 1) {
        const item = legendItems[idx];
        const hidden = isSeriesHidden(chartKey, item.name);
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = hidden ? "svg-legend-btn is-muted" : "svg-legend-btn";
        btn.setAttribute("aria-pressed", hidden ? "false" : "true");
        const swatch = document.createElement("span");
        swatch.className = "svg-legend-swatch";
        swatch.style.backgroundColor = item.color;
        const labelSpan = document.createElement("span");
        labelSpan.textContent = item.name;
        btn.appendChild(swatch);
        btn.appendChild(labelSpan);
        btn.addEventListener("click", function () {
          toggleSeriesVisibility(chartKey, item.name, rerenderFn);
        });
        legend.appendChild(btn);
      }
      host.appendChild(legend);
    }

    const wrap = document.createElement("div");
    wrap.className = "svg-chart-wrap";
    const svg = createSvgNode("svg", {
      viewBox: "0 0 920 380",
      class: "svg-chart-svg",
      role: "img",
      "aria-label": title
    });
    const tooltip = document.createElement("div");
    tooltip.className = "svg-tooltip";
    tooltip.hidden = true;
    wrap.appendChild(svg);
    wrap.appendChild(tooltip);
    host.appendChild(wrap);
    return { svg: svg, tooltip: tooltip };
  }

  function showTooltip(tooltip, heading, rows) {
    tooltip.textContent = "";
    const titleEl = document.createElement("div");
    titleEl.className = "svg-tooltip-title";
    titleEl.textContent = heading;
    tooltip.appendChild(titleEl);
    rows.forEach(function (row) {
      const rowEl = document.createElement("div");
      rowEl.className = "svg-tooltip-row";
      const keySpan = document.createElement("span");
      keySpan.textContent = row.label;
      if (row.color) keySpan.style.color = row.color;
      const valSpan = document.createElement("strong");
      valSpan.textContent = row.value;
      rowEl.appendChild(keySpan);
      rowEl.appendChild(valSpan);
      tooltip.appendChild(rowEl);
    });
    tooltip.hidden = false;
  }

  function renderTimeSeriesSvg(host, chartKey, title, dates, seriesDefs, rerenderFn, isReal) {
    if (!dates || dates.length === 0) return false;
    const tokens = getThemeTokens();
    const legendItems = seriesDefs.map(function (s, idx) {
      return { name: s.name, color: s.color || tokens.series[idx % tokens.series.length] };
    });
    const fullTitle = title + (isReal ? " (Today's Dollars)" : "");
    const shell = buildSvgChartShell(host, fullTitle, [], chartKey, legendItems, rerenderFn);
    const svg = shell.svg;
    const tooltip = shell.tooltip;

    const visibleSeries = [];
    const allVals = [];
    seriesDefs.forEach(function (s, idx) {
      if (isSeriesHidden(chartKey, s.name)) return;
      const color = s.color || tokens.series[idx % tokens.series.length];
      visibleSeries.push({ name: s.name, values: s.values || [], color: color, fillArea: Boolean(s.fillArea), dashed: Boolean(s.dashed) });
      (s.values || []).forEach(function (v) { if (v !== null && v !== undefined) allVals.push(v); });
    });

    const axis = computeAxisTicks(allVals, false);
    const padL = 88;
    const padR = 24;
    const padT = 20;
    const padB = 46;
    const plotW = 920 - padL - padR;
    const plotH = 380 - padT - padB;
    const nPts = dates.length;
    function xFor(idx) {
      return scaleXIndex(idx, nPts, padL, plotW);
    }
    function yFor(value) {
      return scaleY(value, axis, padT, plotH);
    }

    const placedBoxes = [];
    appendSafeSvgText(svg, padL + 4, 10, yAxisUnitLabel(isReal), {
      fill: tokens.textMuted, fontSize: 12, textAnchor: "start", maxChars: 24
    }, placedBoxes);
    axis.ticks.forEach(function (tick) {
      const yPos = yFor(tick);
      svg.appendChild(createSvgNode("line", {
        x1: padL, y1: yPos.toFixed(1), x2: padL + plotW, y2: yPos.toFixed(1),
        stroke: tokens.chartGrid, "stroke-width": "1"
      }));
      appendSafeSvgText(svg, padL - 10, yPos, formatCompactUsd(tick), {
        fill: tokens.textMuted, fontSize: 12, textAnchor: "end", maxChars: 14
      }, placedBoxes);
    });

    if (axis.min < 0 && axis.max > 0) {
      const yZero = yFor(0);
      svg.appendChild(createSvgNode("line", {
        x1: padL, y1: yZero.toFixed(1), x2: padL + plotW, y2: yZero.toFixed(1),
        stroke: tokens.border, "stroke-width": "1.5", "stroke-dasharray": "5 4"
      }));
    }

    const tickCount = Math.min(6, nPts);
    for (let t = 0; t < tickCount; t += 1) {
      const idx = tickCount <= 1 ? 0 : Math.round((t * (nPts - 1)) / (tickCount - 1));
      appendSafeSvgText(svg, xFor(idx), 380 - 18, dates[idx], {
        fill: tokens.textMuted, fontSize: 12, textAnchor: "middle", maxChars: 12
      }, placedBoxes);
    }

    visibleSeries.forEach(function (s) {
      let pathD = "";
      let firstX = null;
      let lastX = null;
      let segStarted = false;
      for (let i = 0; i < nPts; i += 1) {
        const pointValue = s.values[i];
        if (pointValue === null || pointValue === undefined || !isFinite(pointValue)) {
          segStarted = false;
          continue;
        }
        const px = xFor(i).toFixed(1);
        const py = yFor(pointValue).toFixed(1);
        if (!segStarted) {
          pathD += "M" + px + "," + py;
          if (firstX === null) firstX = px;
          segStarted = true;
        } else {
          pathD += " L" + px + "," + py;
        }
        lastX = px;
      }
      if (!pathD) return;
      if (s.fillArea && firstX !== null && lastX !== null) {
        const yBase = yFor(Math.max(axis.min, 0)).toFixed(1);
        svg.appendChild(createSvgNode("path", {
          d: pathD + " L" + lastX + "," + yBase + " L" + firstX + "," + yBase + " Z",
          fill: s.color, "fill-opacity": "0.14"
        }));
      }
      const lineAttrs = { d: pathD, fill: "none", stroke: s.color, "stroke-width": "2.4" };
      if (s.dashed) lineAttrs["stroke-dasharray"] = "6 4";
      svg.appendChild(createSvgNode("path", lineAttrs));
    });

    const crosshair = createSvgNode("line", {
      x1: padL, y1: padT, x2: padL, y2: padT + plotH,
      stroke: tokens.textMuted, "stroke-width": "1.2", "stroke-dasharray": "4 3", display: "none"
    });
    svg.appendChild(crosshair);

    const dots = visibleSeries.map(function (s) {
      const dot = createSvgNode("circle", { r: "4.5", fill: s.color, stroke: tokens.bgCard, "stroke-width": "1.5", display: "none" });
      svg.appendChild(dot);
      return { series: s, dot: dot };
    });

    const overlay = createSvgNode("rect", {
      x: padL, y: padT, width: plotW, height: plotH, fill: "transparent", style: "cursor: crosshair;"
    });
    overlay.addEventListener("mousemove", function (ev) {
      const rect = svg.getBoundingClientRect();
      if (!rect.width) return;
      const svgX = ((ev.clientX - rect.left) / rect.width) * 920;
      const ratio = Math.max(0, Math.min(1, (svgX - padL) / Math.max(plotW, 1)));
      const idx = Math.round(ratio * Math.max(nPts - 1, 0));
      const cx = xFor(idx);
      crosshair.setAttribute("x1", cx.toFixed(1));
      crosshair.setAttribute("x2", cx.toFixed(1));
      crosshair.setAttribute("display", "inline");
      const rows = [];
      dots.forEach(function (pair) {
        const pointValue = pair.series.values[idx];
        if (pointValue !== null && pointValue !== undefined && isFinite(pointValue)) {
          pair.dot.setAttribute("cx", cx.toFixed(1));
          pair.dot.setAttribute("cy", yFor(pointValue).toFixed(1));
          pair.dot.setAttribute("display", "inline");
          rows.push({ label: pair.series.name, value: formatUsd(pointValue), color: pair.series.color });
        } else {
          pair.dot.setAttribute("display", "none");
        }
      });
      showTooltip(tooltip, dates[idx], rows);
    });
    overlay.addEventListener("mouseleave", function () {
      crosshair.setAttribute("display", "none");
      dots.forEach(function (pair) { pair.dot.setAttribute("display", "none"); });
      tooltip.hidden = true;
    });
    svg.appendChild(overlay);
    return true;
  }

  function renderCashflowSvg(host, chartKey, data, rerenderFn) {
    const months = data.months || [];
    if (months.length === 0) return false;
    const tokens = getThemeTokens();
    const legendItems = [
      { name: "Income", color: tokens.series[0] },
      { name: "Expenses", color: tokens.danger },
      { name: "Net Cashflow", color: tokens.series[1] }
    ];
    const isReal = Boolean(data.realDollars);
    const fullTitle = "Monthly Cashflow" + (isReal ? " (Today's Dollars)" : "");
    const shell = buildSvgChartShell(host, fullTitle, [], chartKey, legendItems, rerenderFn);
    const svg = shell.svg;
    const tooltip = shell.tooltip;

    const showInc = !isSeriesHidden(chartKey, "Income");
    const showExp = !isSeriesHidden(chartKey, "Expenses");
    const showNet = !isSeriesHidden(chartKey, "Net Cashflow");
    const vals = [];
    if (showInc) (data.income || []).forEach(function (v) { vals.push(v); });
    if (showExp) (data.expenses || []).forEach(function (v) { vals.push(v); });
    if (showNet) (data.net_cashflow || []).forEach(function (v) { vals.push(v); });

    const axis = computeAxisTicks(vals, true);
    const padL = 88;
    const padR = 24;
    const padT = 20;
    const padB = 46;
    const plotW = 920 - padL - padR;
    const plotH = 380 - padT - padB;
    const nMonths = months.length;
    const bandW = plotW / Math.max(nMonths, 1);
    const barW = Math.max(4, Math.min(22, bandW * 0.34));
    function xCenter(idx) { return padL + (idx + 0.5) * bandW; }
    function yFor(value) { return scaleY(value, axis, padT, plotH); }

    const placedBoxes = [];
    appendSafeSvgText(svg, padL + 4, 10, yAxisUnitLabel(Boolean(data.realDollars)), {
      fill: tokens.textMuted, fontSize: 12, textAnchor: "start", maxChars: 24
    }, placedBoxes);
    axis.ticks.forEach(function (tick) {
      const yPos = yFor(tick);
      svg.appendChild(createSvgNode("line", {
        x1: padL, y1: yPos.toFixed(1), x2: padL + plotW, y2: yPos.toFixed(1),
        stroke: tokens.chartGrid, "stroke-width": "1"
      }));
      appendSafeSvgText(svg, padL - 10, yPos, formatCompactUsd(tick), {
        fill: tokens.textMuted, fontSize: 12, textAnchor: "end", maxChars: 14
      }, placedBoxes);
    });

    const yZero = yFor(0);
    svg.appendChild(createSvgNode("line", {
      x1: padL, y1: yZero.toFixed(1), x2: padL + plotW, y2: yZero.toFixed(1),
      stroke: tokens.border, "stroke-width": "1.5"
    }));

    const tickCount = Math.min(8, nMonths);
    for (let t = 0; t < tickCount; t += 1) {
      const idx = tickCount <= 1 ? 0 : Math.round((t * (nMonths - 1)) / (tickCount - 1));
      appendSafeSvgText(svg, xCenter(idx), 380 - 18, months[idx], {
        fill: tokens.textMuted, fontSize: 12, textAnchor: "middle", maxChars: 10
      }, placedBoxes);
    }

    for (let i = 0; i < nMonths; i += 1) {
      const cx = xCenter(i);
      if (showInc) {
        const yInc = yFor(data.income[i] || 0);
        svg.appendChild(createSvgNode("rect", {
          x: (cx - barW - 1).toFixed(1), y: Math.min(yInc, yZero).toFixed(1),
          width: barW.toFixed(1), height: Math.max(1, Math.abs(yZero - yInc)).toFixed(1),
          fill: tokens.series[0], opacity: "0.82", rx: "2"
        }));
      }
      if (showExp) {
        const yExp = yFor(data.expenses[i] || 0);
        svg.appendChild(createSvgNode("rect", {
          x: (cx + 1).toFixed(1), y: Math.min(yExp, yZero).toFixed(1),
          width: barW.toFixed(1), height: Math.max(1, Math.abs(yZero - yExp)).toFixed(1),
          fill: tokens.danger, opacity: "0.82", rx: "2"
        }));
      }
    }

    if (showNet) {
      let dStr = "";
      for (let i = 0; i < nMonths; i += 1) {
        dStr += (i === 0 ? "M" : " L") + xCenter(i).toFixed(1) + "," + yFor(data.net_cashflow[i] || 0).toFixed(1);
      }
      svg.appendChild(createSvgNode("path", { d: dStr, fill: "none", stroke: tokens.series[1], "stroke-width": "2.5" }));
      if (nMonths <= 48) {
        for (let i = 0; i < nMonths; i += 1) {
          svg.appendChild(createSvgNode("circle", {
            cx: xCenter(i).toFixed(1), cy: yFor(data.net_cashflow[i] || 0).toFixed(1),
            r: "3.5", fill: tokens.series[1]
          }));
        }
      }
    }

    const crosshair = createSvgNode("line", {
      x1: padL, y1: padT, x2: padL, y2: padT + plotH,
      stroke: tokens.textMuted, "stroke-width": "1.2", "stroke-dasharray": "4 3", display: "none"
    });
    svg.appendChild(crosshair);

    const overlay = createSvgNode("rect", {
      x: padL, y: padT, width: plotW, height: plotH, fill: "transparent", style: "cursor: crosshair;"
    });
    overlay.addEventListener("mousemove", function (ev) {
      const rect = svg.getBoundingClientRect();
      if (!rect.width) return;
      const svgX = ((ev.clientX - rect.left) / rect.width) * 920;
      const idx = Math.max(0, Math.min(nMonths - 1, Math.floor((svgX - padL) / Math.max(bandW, 1))));
      const cx = xCenter(idx);
      crosshair.setAttribute("x1", cx.toFixed(1));
      crosshair.setAttribute("x2", cx.toFixed(1));
      crosshair.setAttribute("display", "inline");
      showTooltip(tooltip, months[idx], [
        { label: "Income", value: formatUsd(data.income[idx]), color: tokens.series[0] },
        { label: "Expenses", value: formatUsd(data.expenses[idx]), color: tokens.danger },
        { label: "Net Cashflow", value: formatUsd(data.net_cashflow[idx]), color: tokens.series[1] }
      ]);
    });
    overlay.addEventListener("mouseleave", function () {
      crosshair.setAttribute("display", "none");
      tooltip.hidden = true;
    });
    svg.appendChild(overlay);
    return true;
  }

  function renderMonteCarloSvg(host, chartKey, data, rerenderFn) {
    const dates = data.dates || [];
    if (dates.length === 0) return false;
    const tokens = getThemeTokens();
    const badges = [
      String(data.numRuns || 100) + " Trials",
      "Overdrawn: " + (Number(data.probOverdrawn || 0) * 100).toFixed(1) + "%",
      "Negative Ending: " + (Number(data.probNegativeEnding || 0) * 100).toFixed(1) + "%"
    ];
    const legendItems = [
      { name: "10th-90th Band", color: tokens.series[2] },
      { name: "25th-75th Band", color: tokens.series[1] },
      { name: "Median (P50)", color: tokens.series[0] }
    ];
    const isReal = Boolean(data.realDollars);
    const shell = buildSvgChartShell(host, "Monte Carlo Net Worth Projection" + (isReal ? " (Today's Dollars)" : ""), badges, chartKey, legendItems, rerenderFn);
    const svg = shell.svg;
    const tooltip = shell.tooltip;

    const showOuter = !isSeriesHidden(chartKey, "10th-90th Band");
    const showInner = !isSeriesHidden(chartKey, "25th-75th Band");
    const showMedian = !isSeriesHidden(chartKey, "Median (P50)");
    const allVals = [];
    if (showOuter) (data.p10 || []).concat(data.p90 || []).forEach(function (v) { allVals.push(v); });
    if (showInner) (data.p25 || []).concat(data.p75 || []).forEach(function (v) { allVals.push(v); });
    if (showMedian) (data.p50 || []).forEach(function (v) { allVals.push(v); });

    const axis = computeAxisTicks(allVals, false);
    const padL = 88;
    const padR = 24;
    const padT = 20;
    const padB = 46;
    const plotW = 920 - padL - padR;
    const plotH = 380 - padT - padB;
    const nPts = dates.length;
    function xFor(idx) { return scaleXIndex(idx, nPts, padL, plotW); }
    function yFor(value) { return scaleY(value, axis, padT, plotH); }

    const placedBoxes = [];
    appendSafeSvgText(svg, padL + 4, 10, yAxisUnitLabel(Boolean(data.realDollars)), {
      fill: tokens.textMuted, fontSize: 12, textAnchor: "start", maxChars: 24
    }, placedBoxes);
    axis.ticks.forEach(function (tick) {
      const yPos = yFor(tick);
      svg.appendChild(createSvgNode("line", {
        x1: padL, y1: yPos.toFixed(1), x2: padL + plotW, y2: yPos.toFixed(1),
        stroke: tokens.chartGrid, "stroke-width": "1"
      }));
      appendSafeSvgText(svg, padL - 10, yPos, formatCompactUsd(tick), {
        fill: tokens.textMuted, fontSize: 12, textAnchor: "end", maxChars: 14
      }, placedBoxes);
    });
    const tickCount = Math.min(6, nPts);
    for (let t = 0; t < tickCount; t += 1) {
      const idx = tickCount <= 1 ? 0 : Math.round((t * (nPts - 1)) / (tickCount - 1));
      appendSafeSvgText(svg, xFor(idx), 380 - 18, dates[idx], {
        fill: tokens.textMuted, fontSize: 12, textAnchor: "middle", maxChars: 12
      }, placedBoxes);
    }

    function appendBand(lowArr, highArr, color, opacity) {
      const pts = [];
      for (let i = 0; i < nPts; i += 1) pts.push(xFor(i).toFixed(1) + "," + yFor(highArr[i]).toFixed(1));
      for (let i = nPts - 1; i >= 0; i -= 1) pts.push(xFor(i).toFixed(1) + "," + yFor(lowArr[i]).toFixed(1));
      svg.appendChild(createSvgNode("polygon", { points: pts.join(" "), fill: color, "fill-opacity": String(opacity) }));
    }

    if (showOuter) appendBand(data.p10, data.p90, tokens.series[2], 0.22);
    if (showInner) appendBand(data.p25, data.p75, tokens.series[1], 0.34);
    if (showMedian) {
      let medPath = "";
      for (let i = 0; i < nPts; i += 1) {
        medPath += (i === 0 ? "M" : " L") + xFor(i).toFixed(1) + "," + yFor(data.p50[i]).toFixed(1);
      }
      svg.appendChild(createSvgNode("path", { d: medPath, fill: "none", stroke: tokens.series[0], "stroke-width": "2.8" }));
    }

    const crosshair = createSvgNode("line", {
      x1: padL, y1: padT, x2: padL, y2: padT + plotH,
      stroke: tokens.textMuted, "stroke-width": "1.2", "stroke-dasharray": "4 3", display: "none"
    });
    const dot = createSvgNode("circle", { r: "5", fill: tokens.series[0], stroke: tokens.bgCard, "stroke-width": "1.5", display: "none" });
    svg.appendChild(crosshair);
    svg.appendChild(dot);

    const overlay = createSvgNode("rect", {
      x: padL, y: padT, width: plotW, height: plotH, fill: "transparent", style: "cursor: crosshair;"
    });
    overlay.addEventListener("mousemove", function (ev) {
      const rect = svg.getBoundingClientRect();
      if (!rect.width) return;
      const svgX = ((ev.clientX - rect.left) / rect.width) * 920;
      const ratio = Math.max(0, Math.min(1, (svgX - padL) / Math.max(plotW, 1)));
      const idx = Math.round(ratio * Math.max(nPts - 1, 0));
      const cx = xFor(idx);
      crosshair.setAttribute("x1", cx.toFixed(1));
      crosshair.setAttribute("x2", cx.toFixed(1));
      crosshair.setAttribute("display", "inline");
      dot.setAttribute("cx", cx.toFixed(1));
      dot.setAttribute("cy", yFor(data.p50[idx]).toFixed(1));
      dot.setAttribute("display", "inline");
      showTooltip(tooltip, dates[idx], [
        { label: "90th Pct", value: formatUsd(data.p90[idx]), color: tokens.series[2] },
        { label: "75th Pct", value: formatUsd(data.p75[idx]), color: tokens.series[1] },
        { label: "Median (P50)", value: formatUsd(data.p50[idx]), color: tokens.series[0] },
        { label: "25th Pct", value: formatUsd(data.p25[idx]), color: tokens.series[1] },
        { label: "10th Pct", value: formatUsd(data.p10[idx]), color: tokens.series[2] }
      ]);
    });
    overlay.addEventListener("mouseleave", function () {
      crosshair.setAttribute("display", "none");
      dot.setAttribute("display", "none");
      tooltip.hidden = true;
    });
    svg.appendChild(overlay);
    return true;
  }

  function renderTornadoSvg(host, chartKey, data, rerenderFn) {
    const bars = data.bars || [];
    if (bars.length === 0) return false;
    const tokens = getThemeTokens();
    const baseline = Number(data.baseline || 0);
    const legendItems = [
      { name: "Downside Impact", color: tokens.danger },
      { name: "Upside Impact", color: tokens.series[0] }
    ];
    const shell = buildSvgChartShell(
      host,
      "Sensitivity Tornado (Delta vs. Baseline)",
      ["Baseline Net Worth: " + formatUsd(baseline)],
      chartKey,
      legendItems,
      rerenderFn
    );
    const svg = shell.svg;
    const tooltip = shell.tooltip;

    const showLow = !isSeriesHidden(chartKey, "Downside Impact");
    const showHigh = !isSeriesHidden(chartKey, "Upside Impact");
    const deltas = [0];
    bars.forEach(function (bar) {
      if (showLow) deltas.push(Number(bar.low) - baseline);
      if (showHigh) deltas.push(Number(bar.high) - baseline);
    });

    const axis = computeAxisTicks(deltas, true);
    const padL = 210;
    const padR = 28;
    const padT = 20;
    const padB = 46;
    const plotW = 920 - padL - padR;
    const plotH = 380 - padT - padB;
    const nBars = bars.length;
    const rowH = plotH / Math.max(nBars, 1);
    const barH = Math.max(12, Math.min(34, rowH * 0.62));
    function xFor(value) { return scaleXValue(value, axis, padL, plotW); }

    const placedBoxes = [];
    appendSafeSvgText(svg, padL + 4, 10, yAxisUnitLabel(Boolean(data.realDollars)), {
      fill: tokens.textMuted, fontSize: 12, textAnchor: "start", maxChars: 24
    }, placedBoxes);
    axis.ticks.forEach(function (tick) {
      const xPos = xFor(tick);
      svg.appendChild(createSvgNode("line", {
        x1: xPos.toFixed(1), y1: padT, x2: xPos.toFixed(1), y2: padT + plotH,
        stroke: tokens.chartGrid, "stroke-width": "1"
      }));
      appendSafeSvgText(svg, xPos, 380 - 18, formatCompactUsd(tick), {
        fill: tokens.textMuted, fontSize: 12, textAnchor: "middle", maxChars: 14
      }, placedBoxes);
    });

    const xZero = xFor(0);
    svg.appendChild(createSvgNode("line", {
      x1: xZero.toFixed(1), y1: padT, x2: xZero.toFixed(1), y2: padT + plotH,
      stroke: tokens.textPrimary, "stroke-width": "1.6"
    }));

    bars.forEach(function (bar, idx) {
      const cy = padT + (idx + 0.5) * rowH;
      const yTop = cy - barH * 0.5;
      appendSafeSvgText(svg, padL - 12, cy, bar.lever, {
        fill: tokens.textPrimary, fontSize: 12, textAnchor: "end", maxChars: 24
      }, placedBoxes);

      const lowDelta = Number(bar.low) - baseline;
      const highDelta = Number(bar.high) - baseline;
      if (showLow) {
        const xLow = xFor(lowDelta);
        svg.appendChild(createSvgNode("rect", {
          x: Math.min(xLow, xZero).toFixed(1), y: yTop.toFixed(1),
          width: Math.max(2, Math.abs(xZero - xLow)).toFixed(1), height: barH.toFixed(1),
          fill: tokens.danger, opacity: "0.82", rx: "3"
        }));
      }
      if (showHigh) {
        const xHigh = xFor(highDelta);
        svg.appendChild(createSvgNode("rect", {
          x: Math.min(xHigh, xZero).toFixed(1), y: yTop.toFixed(1),
          width: Math.max(2, Math.abs(xZero - xHigh)).toFixed(1), height: barH.toFixed(1),
          fill: tokens.series[0], opacity: "0.82", rx: "3"
        }));
      }

      const hit = createSvgNode("rect", {
        x: padL, y: (padT + idx * rowH).toFixed(1), width: plotW, height: rowH.toFixed(1),
        fill: "transparent", style: "cursor: pointer;"
      });
      hit.addEventListener("mouseenter", function () {
        showTooltip(tooltip, bar.lever, [
          { label: "Downside", value: formatUsd(lowDelta) + " (" + formatUsd(bar.low) + ")", color: tokens.danger },
          { label: "Upside", value: formatUsd(highDelta) + " (" + formatUsd(bar.high) + ")", color: tokens.series[0] },
          { label: "Spread", value: formatUsd(bar.spread), color: tokens.textPrimary }
        ]);
      });
      hit.addEventListener("mouseleave", function () { tooltip.hidden = true; });
      svg.appendChild(hit);
    });
    return true;
  }

  function renderBacktestSvg(host, chartKey, data, rerenderFn) {
    const cohorts = data.cohorts || [];
    if (cohorts.length === 0) return false;
    const tokens = getThemeTokens();
    const badges = [
      String(data.successfulCohorts || 0) + "/" + String(data.totalCohorts || cohorts.length) + " Succeeded (" + (Number(data.successRate || 0) * 100).toFixed(1) + "%)",
      "Median: " + formatCompactUsd(data.medianEndingNw || 0),
      "Worst: " + String(data.worstYear || "--") + " (" + formatCompactUsd(data.worstEndingNw || 0) + ")",
      String(data.dataSource || "NYU Stern 1928-2025")
    ];
    const legendItems = [
      { name: "Succeeded Cohort", color: tokens.series[0] },
      { name: "Shortfall Cohort", color: tokens.danger }
    ];
    const shell = buildSvgChartShell(
      host,
      "Historical Market Backtest (" + String(data.horizonYears || 1) + "-Year Rolling Windows)",
      badges,
      chartKey,
      legendItems,
      rerenderFn
    );
    const svg = shell.svg;
    const tooltip = shell.tooltip;

    const vals = cohorts.map(function (c) { return Number(c.endingNetWorth || 0); });
    const axis = computeAxisTicks(vals, true);
    const padL = 88;
    const padR = 24;
    const padT = 20;
    const padB = 46;
    const plotW = 920 - padL - padR;
    const plotH = 380 - padT - padB;
    const bandW = plotW / Math.max(cohorts.length, 1);
    const barW = Math.max(2, bandW * 0.72);
    function yFor(v) { return scaleY(v, axis, padT, plotH); }

    const placedBoxes = [];
    appendSafeSvgText(svg, padL + 4, 10, yAxisUnitLabel(Boolean(data.realDollars)), {
      fill: tokens.textMuted, fontSize: 12, textAnchor: "start", maxChars: 24
    }, placedBoxes);
    axis.ticks.forEach(function (tick) {
      const yPos = yFor(tick);
      svg.appendChild(createSvgNode("line", {
        x1: padL, y1: yPos.toFixed(1), x2: padL + plotW, y2: yPos.toFixed(1),
        stroke: tokens.chartGrid, "stroke-width": "1"
      }));
      appendSafeSvgText(svg, padL - 10, yPos, formatCompactUsd(tick), {
        fill: tokens.textMuted, fontSize: 12, textAnchor: "end", maxChars: 14
      }, placedBoxes);
    });

    const yZero = yFor(0);
    const step = Math.max(1, Math.floor(cohorts.length / 8));
    cohorts.forEach(function (c, idx) {
      const cx = padL + (idx + 0.5) * bandW;
      const yVal = yFor(Number(c.endingNetWorth || 0));
      const rect = createSvgNode("rect", {
        x: (cx - barW * 0.5).toFixed(1),
        y: Math.min(yVal, yZero).toFixed(1),
        width: barW.toFixed(1),
        height: Math.max(1, Math.abs(yZero - yVal)).toFixed(1),
        fill: c.succeeded ? tokens.series[0] : tokens.danger,
        opacity: "0.86"
      });
      rect.addEventListener("mouseenter", function () {
        showTooltip(tooltip, "Cohort " + c.startYear, [
          { label: "Ending Net Worth", value: formatUsd(c.endingNetWorth), color: c.succeeded ? tokens.series[0] : tokens.danger },
          { label: "Min Net Worth", value: formatUsd(c.minNetWorth), color: tokens.textSecondary },
          { label: "Status", value: c.succeeded ? "Succeeded" : "Shortfall", color: c.succeeded ? tokens.series[0] : tokens.danger }
        ]);
      });
      rect.addEventListener("mouseleave", function () { tooltip.hidden = true; });
      svg.appendChild(rect);
      if (idx % step === 0 || idx === cohorts.length - 1) {
        appendSafeSvgText(svg, cx, 380 - 18, String(c.startYear), {
          fill: tokens.textMuted, fontSize: 12, textAnchor: "middle", maxChars: 6
        }, placedBoxes);
      }
    });
    return true;
  }

  function renderChartIntoHost(host, chartKey, rerenderFn) {
    const data = state.chartData[chartKey];
    if (!data) return false;
    const isReal = Boolean(data.realDollars);
    if (chartKey === "balances") {
      return renderTimeSeriesSvg(host, chartKey, "Account Balances", data.dates, data.series || [], rerenderFn, isReal);
    }
    if (chartKey === "networth") {
      const series = [
        { name: "Total Net Worth", values: data.total_net_worth || [], fillArea: true },
        { name: "Liquid Net Worth", values: data.liquid_net_worth || [], dashed: true },
        { name: "Total Assets", values: data.total_assets || [] },
        { name: "Total Debt", values: data.total_debt || [] }
      ];
      return renderTimeSeriesSvg(host, chartKey, "Net Worth Trajectory", data.dates, series, rerenderFn, isReal);
    }
    if (chartKey === "cashflow") {
      return renderCashflowSvg(host, chartKey, data, rerenderFn);
    }
    if (chartKey === "analytics") {
      if (data.kind === "montecarlo") return renderMonteCarloSvg(host, chartKey, data, rerenderFn);
      if (data.kind === "tornado") return renderTornadoSvg(host, chartKey, data, rerenderFn);
      if (data.kind === "backtest") return renderBacktestSvg(host, chartKey, data, rerenderFn);
    }
    if (chartKey === "comparison") {
      return renderTimeSeriesSvg(host, chartKey, "Scenario Net Worth Comparison", data.dates, data.series || [], rerenderFn, isReal);
    }
    return false;
  }

  function setPending(isPending) {
    document.documentElement.dataset.pending = isPending ? "true" : "false";
  }

  async function apiGet(url) {
    setPending(true);
    try {
      const resp = await fetch(url, { cache: "no-store" });
      if (!resp.ok) {
        if (window.TimOfflineEngine && resp.status === 404) {
          return await window.TimOfflineEngine.handleGet(url);
        }
        throw new Error("HTTP " + resp.status);
      }
      return await resp.json();
    } catch (err) {
      if (window.TimOfflineEngine && (!window.location.port || window.location.protocol === "https:")) {
        return await window.TimOfflineEngine.handleGet(url);
      }
      throw err;
    } finally {
      setPending(false);
    }
  }

  async function apiPost(url, payload) {
    setPending(true);
    try {
      const resp = await fetch(url, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: JSON.stringify(payload || {})
      });
      if (!resp.ok) {
        if (window.TimOfflineEngine && resp.status === 404) {
          return await window.TimOfflineEngine.handlePost(url, payload);
        }
        throw new Error("HTTP " + resp.status);
      }
      return await resp.json();
    } catch (err) {
      if (window.TimOfflineEngine && (!window.location.port || window.location.protocol === "https:")) {
        return await window.TimOfflineEngine.handlePost(url, payload);
      }
      throw err;
    } finally {
      setPending(false);
    }
  }

  function switchWorkspace(targetTab) {
    const map = {
      dashboard: { btn: "workspace.dashboard_tab", panel: "panelDashboard" },
      studio: { btn: "workspace.studio_tab", panel: "panelStudio" },
      compare: { btn: "workspace.compare_tab", panel: "panelCompare" }
    };
    Object.keys(map).forEach(function (key) {
      const btn = document.querySelector('[data-testid="' + map[key].btn + '"]');
      const panel = document.getElementById(map[key].panel);
      const isSelected = key === targetTab;
      if (btn) {
        btn.classList.toggle("active", isSelected);
        btn.setAttribute("aria-selected", isSelected ? "true" : "false");
        btn.setAttribute("tabindex", isSelected ? "0" : "-1");
      }
      if (panel) panel.hidden = !isSelected;
    });
  }

  function showChart(chartKey) {
    state.activeChartKey = chartKey;
    const map = {
      balances: "charts.balances_tab",
      networth: "charts.networth_tab",
      cashflow: "charts.cashflow_tab",
      analytics: "charts.analytics_tab",
      comparison: "charts.comparison_tab"
    };
    Object.keys(map).forEach(function (key) {
      const btn = document.querySelector('[data-testid="' + map[key] + '"]');
      const isSelected = key === chartKey;
      if (btn) {
        btn.classList.toggle("active", isSelected);
        btn.setAttribute("aria-selected", isSelected ? "true" : "false");
        btn.setAttribute("tabindex", isSelected ? "0" : "-1");
      }
    });

    const svgHost = document.getElementById("chartSvgHost");
    const img = document.getElementById("chartImage");
    const empty = document.getElementById("chartEmptyState");
    const src = state.charts[chartKey] || "";
    if (img) img.src = src;

    const renderedSvg = svgHost ? renderChartIntoHost(svgHost, chartKey, function () { showChart(chartKey); }) : false;
    if (svgHost && img && empty) {
      if (renderedSvg) {
        svgHost.hidden = false;
        img.hidden = true;
        empty.hidden = true;
      } else if (src) {
        svgHost.hidden = true;
        img.hidden = false;
        empty.hidden = true;
      } else {
        svgHost.hidden = true;
        img.hidden = true;
        empty.hidden = false;
      }
    }
  }

  function renderCompareChart() {
    const compHost = document.getElementById("compareSvgHost");
    const compImg = document.getElementById("compareChartImage");
    const compEmpty = document.getElementById("compareEmptyState");
    const src = state.charts.comparison || "";
    if (compImg) compImg.src = src;
    const renderedSvg = compHost ? renderChartIntoHost(compHost, "comparison", renderCompareChart) : false;
    if (compHost && compImg && compEmpty) {
      if (renderedSvg) {
        compHost.hidden = false;
        compImg.hidden = true;
        compEmpty.hidden = true;
      } else if (src) {
        compHost.hidden = true;
        compImg.hidden = false;
        compEmpty.hidden = true;
      } else {
        compHost.hidden = true;
        compImg.hidden = true;
        compEmpty.hidden = false;
      }
    }
  }

  function renderActiveLedger() {
    const hideCheck = document.getElementById("ledger.hide_daily");
    const hideDaily = hideCheck ? hideCheck.checked : true;
    const rows = hideDaily && state.ledgerHighlights.length > 0 ? state.ledgerHighlights : state.ledgerRows;
    renderLedger(rows);
  }

  function renderLedger(rows) {
    const host = document.getElementById("ledgerHost");
    if (!host) return;
    host.textContent = "";
    if (!rows || rows.length === 0) {
      const p = document.createElement("p");
      p.className = "muted";
      p.textContent = "No transactions recorded in this scenario.";
      host.appendChild(p);
      return;
    }
    const table = document.createElement("table");
    setHtml(
      table,
      "<thead><tr><th scope='col'>Date</th><th scope='col'>Flow</th><th scope='col'>Account</th><th scope='col'>Amount</th><th scope='col'>Balance</th></tr></thead><tbody></tbody>"
    );
    const tbody = table.querySelector("tbody");
    rows.slice(0, 50).forEach(function (row) {
      const tr = document.createElement("tr");
      [row.date, row.flow, row.account, formatUsd(row.amount), formatUsd(row.balance)].forEach(function (cellVal) {
        const td = document.createElement("td");
        td.textContent = String(cellVal);
        tr.appendChild(td);
      });
      tbody.appendChild(tr);
    });
    host.appendChild(table);
  }

  function renderKpis(kpi) {
    if (!kpi) return;
    document.getElementById("kpiNetWorth").textContent = formatUsd(kpi.endingNetWorth);
    document.getElementById("kpiLiquid").textContent = formatUsd(kpi.liquidNetWorth);
    document.getElementById("kpiDebt").textContent = formatUsd(kpi.totalDebt);
    document.getElementById("kpiGoals").textContent = String(kpi.goalsMet || "0 / 0");
  }

  function applyResult(res, elapsedSec) {
    if (!res.ok) {
      setStatus(res.error || "Simulation returned an error.", !res.cancelled);
      return;
    }
    if (res.taxYear !== undefined) {
      state.taxYear = Number(res.taxYear);
    }
    if (Object.prototype.hasOwnProperty.call(res, "taxState")) {
      state.taxState = res.taxState || null;
      state.taxStateSource = res.taxStateSource || null;
    }
    updateFooter();
    if (res.kpis) {
      state.lastKpis = res.kpis;
      renderKpis(res.kpis);
    }
    if (res.charts) {
      Object.keys(res.charts).forEach(function (key) {
        state.charts[key] = res.charts[key];
      });
    }
    if (res.chartData) {
      Object.keys(res.chartData).forEach(function (key) {
        state.chartData[key] = res.chartData[key];
      });
    }
    if (res.csv !== undefined) {
      state.ledgerCsv = res.csv;
    }
    if (res.ledger) {
      state.ledgerRows = res.ledger;
      state.ledgerHighlights = res.ledgerHighlights || res.ledger;
      renderActiveLedger();
    }
    showChart(res.defaultChart || state.activeChartKey);
    const baseMsg = res.message || "Completed simulation.";
    setStatus(elapsedSec !== undefined ? formatDurationLabel(baseMsg, elapsedSec) : baseMsg, false);
  }

  function markStudioDirty() {
    state.studioDirty = true;
    scheduleStudioPrefsSave();
  }

  function ignoreBackgroundError(err) {
    if (err) console.debug("Background request ignored:", err);
  }

  function scheduleStudioPrefsSave() {
    if (state.studioSaveTimer !== null) {
      window.clearTimeout(state.studioSaveTimer);
    }
    state.studioSaveTimer = window.setTimeout(function () {
      state.studioSaveTimer = null;
      apiPost("/api/prefs", { studio: buildStudioConfigDict() }).catch(ignoreBackgroundError);
    }, 800);
  }

  function formatRatePct(rawRate) {
    const pctValue = Number(rawRate || 0) * 100;
    const fixed = pctValue.toFixed(4).replace(/\.?0+$/, "");
    return fixed || "0";
  }

  function hideUndoToast() {
    const toast = document.getElementById("studioUndoToast");
    if (toast) toast.hidden = true;
    if (state.undoTimer !== null) {
      window.clearTimeout(state.undoTimer);
      state.undoTimer = null;
    }
  }

  function showUndoToast(sectionSingular, itemName) {
    hideUndoToast();
    const toast = document.getElementById("studioUndoToast");
    const textEl = document.getElementById("studioUndoText");
    if (!toast || !textEl) return;
    textEl.textContent = 'Removed ' + sectionSingular + ' "' + itemName + '".';
    toast.hidden = false;
    state.undoTimer = window.setTimeout(function () {
      toast.hidden = true;
      state.undoTimer = null;
    }, 8000);
  }

  function removeStudioRow(sectionKey, singularLabel, idx, rowName) {
    const list = state.studio[sectionKey];
    if (!Array.isArray(list) || idx < 0 || idx >= list.length) return;
    const removed = list.splice(idx, 1)[0];
    state.lastRemoved = { section: sectionKey, index: idx, item: removed };
    renderStudioEditors();
    markStudioDirty();
    showUndoToast(singularLabel, rowName || singularLabel);
  }

  function renameAccountReferences(oldName, newName) {
    if (!oldName || !newName || oldName === newName) return;
    state.studio.flows.forEach(function (fl) {
      if (fl.from === oldName) fl.from = newName;
      if (fl.to === oldName) fl.to = newName;
    });
    state.studio.policies.forEach(function (pol) {
      if (pol.fromAccount === oldName) pol.fromAccount = newName;
      if (pol.toAccount === oldName) pol.toAccount = newName;
      if (pol._raw) {
        if (pol._raw.from_account === oldName) pol._raw.from_account = newName;
        if (pol._raw.to_account === oldName) pol._raw.to_account = newName;
        if (Array.isArray(pol._raw.from_accounts)) {
          pol._raw.from_accounts = pol._raw.from_accounts.map(function (a) { return a === oldName ? newName : a; });
        }
        if (Array.isArray(pol._raw.target_accounts)) {
          pol._raw.target_accounts = pol._raw.target_accounts.map(function (a) { return a === oldName ? newName : a; });
        }
        if (Array.isArray(pol._raw.allocations)) {
          pol._raw.allocations.forEach(function (al) {
            if (al && al.to_account === oldName) al.to_account = newName;
          });
        }
      }
    });
  }

  function makeCellInput(type, val, onChange, step, onCommit, disabled, labelText) {
    const inp = document.createElement("input");
    inp.className = "studio-input";
    if (disabled) {
      inp.type = "text";
      inp.value = "set in YAML";
      inp.disabled = true;
      if (labelText) inp.setAttribute("aria-label", labelText);
      return inp;
    }
    inp.type = type;
    inp.value = val !== undefined && val !== null ? String(val) : "";
    if (step) inp.step = step;
    if (labelText) inp.setAttribute("aria-label", labelText);
    inp.addEventListener("input", function () {
      onChange(inp.value);
      markStudioDirty();
    });
    if (onCommit) {
      inp.addEventListener("change", function () { onCommit(inp.value); });
    }
    return inp;
  }

  function makeCellSelect(options, selected, onChange, disabled, labelText) {
    const sel = document.createElement("select");
    sel.className = "studio-input";
    if (labelText) sel.setAttribute("aria-label", labelText);
    if (disabled) {
      const opt = document.createElement("option");
      opt.value = "";
      opt.textContent = "set in YAML";
      sel.appendChild(opt);
      sel.disabled = true;
      return sel;
    }
    options.forEach(function (optEntry) {
      const optVal = typeof optEntry === "string" ? optEntry : optEntry.value;
      const optText = typeof optEntry === "string" ? optEntry : optEntry.label;
      const opt = document.createElement("option");
      opt.value = optVal;
      opt.textContent = optText;
      sel.appendChild(opt);
    });
    sel.value = selected;
    sel.addEventListener("change", function () {
      onChange(sel.value);
      markStudioDirty();
    });
    return sel;
  }

  function makeAccountPicker(selectedVal, onChange, labelText) {
    const options = [{ value: "", label: "(outside the scenario)" }];
    const seen = { "": true };
    state.studio.accounts.forEach(function (acc) {
      const name = String(acc.name || "").trim();
      if (name && !seen[name]) {
        seen[name] = true;
        options.push({ value: name, label: name });
      }
    });
    if (selectedVal && !seen[selectedVal]) {
      options.push({ value: selectedVal, label: selectedVal });
    }
    return makeCellSelect(options, selectedVal || "", onChange, false, labelText);
  }

  function makeRemoveBtn(onClick) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn-secondary";
    btn.textContent = "Remove";
    btn.addEventListener("click", onClick);
    return btn;
  }

  function appendRowCells(tbody, items, headers) {
    const tr = document.createElement("tr");
    items.forEach(function (el, colIdx) {
      const td = document.createElement("td");
      td.setAttribute("data-label", headers[colIdx] || "");
      td.appendChild(el);
      tr.appendChild(td);
    });
    tbody.appendChild(tr);
  }

  function renderStudioEditors() {
    document.getElementById("studio.start_input").value = state.studio.start;
    document.getElementById("studio.days_input").value = String(state.studio.days);
    document.getElementById("studio.seed_input").value = String(state.studio.seed);

    const accHost = document.getElementById("studioAccountsHost");
    accHost.textContent = "";
    const accTable = document.createElement("table");
    accTable.className = "studio-grid-table";
    const accHeaders = ["Account Name", "Kind", "Balance / Principal ($)", "Annual rate (%)", "Action"];
    setHtml(accTable, "<thead><tr><th scope='col'>Account Name</th><th scope='col'>Kind</th><th scope='col'>Balance / Principal ($)</th><th scope='col'>Annual rate (%)</th><th scope='col'>Action</th></tr></thead><tbody></tbody>");
    const accBody = accTable.querySelector("tbody");
    const accKinds = [
      "checking", "hysa", "savings", "cd", "investment",
      "traditional_401k", "roth_401k", "traditional_ira", "roth_ira",
      "hsa", "fsa", "529", "college_529",
      "credit_card", "loan", "mortgage", "student_loan", "auto_loan"
    ];
    state.studio.accounts.forEach(function (acc, idx) {
      let prevName = acc.name;
      appendRowCells(accBody, [
        makeCellInput("text", acc.name, function (v) {
          renameAccountReferences(prevName, v);
          acc.name = v;
          prevName = v;
        }, null, function () { renderStudioEditors(); }, false, "Account Name"),
        makeCellSelect(accKinds, acc.kind, function (v) { acc.kind = v; }, false, "Kind"),
        makeCellInput("number", acc.balance, function (v) { acc.balance = v; }, "100", null, false, "Balance / Principal"),
        makeCellInput("number", acc.ratePct, function (v) { acc.ratePct = v; }, "0.1", null, Boolean(acc.rateUneditable), "Annual rate (%)"),
        makeRemoveBtn(function () { removeStudioRow("accounts", "account", idx, acc.name); })
      ], accHeaders);
    });
    accHost.appendChild(accTable);

    const payHost = document.getElementById("studioPaychecksHost");
    payHost.textContent = "";
    const payTable = document.createElement("table");
    payTable.className = "studio-grid-table";
    const payHeaders = ["Paycheck Name", "Annual Salary ($)", "Frequency", "401(k) contribution (% of pay)", "Action"];
    setHtml(payTable, "<thead><tr><th scope='col'>Paycheck Name</th><th scope='col'>Annual Salary ($)</th><th scope='col'>Frequency</th><th scope='col'>401(k) contribution (% of pay)</th><th scope='col'>Action</th></tr></thead><tbody></tbody>");
    const payBody = payTable.querySelector("tbody");
    state.studio.paychecks.forEach(function (pay, idx) {
      appendRowCells(payBody, [
        makeCellInput("text", pay.name, function (v) { pay.name = v; }, null, null, false, "Paycheck Name"),
        makeCellInput("number", pay.annualSalary, function (v) { pay.annualSalary = v; }, "1000", null, false, "Annual Salary"),
        makeCellSelect(["biweekly", "semimonthly", "monthly", "weekly"], pay.frequency, function (v) { pay.frequency = v; }, pay.schedEditable === false, "Frequency"),
        makeCellInput("number", pay.contribPct, function (v) { pay.contribPct = v; }, "0.5", null, false, "401(k) contribution (% of pay)"),
        makeRemoveBtn(function () { removeStudioRow("paychecks", "paycheck", idx, pay.name); })
      ], payHeaders);
    });
    payHost.appendChild(payTable);

    const flowHost = document.getElementById("studioFlowsHost");
    flowHost.textContent = "";
    const flowTable = document.createElement("table");
    flowTable.className = "studio-grid-table";
    const flowHeaders = ["Flow Name", "Type", "Cadence", "Amount ($)", "From Account", "To Account", "Action"];
    setHtml(flowTable, "<thead><tr><th scope='col'>Flow Name</th><th scope='col'>Type</th><th scope='col'>Cadence</th><th scope='col'>Amount ($)</th><th scope='col'>From Account</th><th scope='col'>To Account</th><th scope='col'>Action</th></tr></thead><tbody></tbody>");
    const flowBody = flowTable.querySelector("tbody");
    state.studio.flows.forEach(function (flow, idx) {
      appendRowCells(flowBody, [
        makeCellInput("text", flow.name, function (v) { flow.name = v; }, null, null, false, "Flow Name"),
        makeCellSelect(["expense", "income", "transfer"], flow.type, function (v) { flow.type = v; }, false, "Type"),
        makeCellSelect(["monthly", "biweekly", "weekly", "yearly"], flow.scheduleType, function (v) { flow.scheduleType = v; }, flow.schedEditable === false, "Cadence"),
        makeCellInput("number", flow.amount, function (v) { flow.amount = v; }, "50", null, flow.amountEditable === false, "Amount ($)"),
        makeAccountPicker(flow.from, function (v) { flow.from = v; }, "From Account"),
        makeAccountPicker(flow.to, function (v) { flow.to = v; }, "To Account"),
        makeRemoveBtn(function () { removeStudioRow("flows", "flow", idx, flow.name); })
      ], flowHeaders);
    });
    flowHost.appendChild(flowTable);

    const evHost = document.getElementById("studioEventsHost");
    evHost.textContent = "";
    const evTable = document.createElement("table");
    evTable.className = "studio-grid-table";
    const evHeaders = ["Event Name", "Date", "Disable Flows (comma list)", "Enable Flows (comma list)", "Action"];
    setHtml(evTable, "<thead><tr><th scope='col'>Event Name</th><th scope='col'>Date</th><th scope='col'>Disable Flows (comma list)</th><th scope='col'>Enable Flows (comma list)</th><th scope='col'>Action</th></tr></thead><tbody></tbody>");
    const evBody = evTable.querySelector("tbody");
    state.studio.events.forEach(function (ev, idx) {
      appendRowCells(evBody, [
        makeCellInput("text", ev.name, function (v) { ev.name = v; }, null, null, false, "Event Name"),
        makeCellInput("date", ev.date, function (v) { ev.date = v; }, null, null, false, "Date"),
        makeCellInput("text", ev.disableFlows, function (v) { ev.disableFlows = v; }, null, null, false, "Disable Flows"),
        makeCellInput("text", ev.enableFlows, function (v) { ev.enableFlows = v; }, null, null, false, "Enable Flows"),
        makeRemoveBtn(function () { removeStudioRow("events", "event", idx, ev.name); })
      ], evHeaders);
    });
    evHost.appendChild(evTable);

    const polHost = document.getElementById("studioPoliciesHost");
    polHost.textContent = "";
    const polTable = document.createElement("table");
    polTable.className = "studio-grid-table";
    const polHeaders = ["Policy Name", "Kind", "Priority", "From Account", "To / Targets", "Action"];
    setHtml(polTable, "<thead><tr><th scope='col'>Policy Name</th><th scope='col'>Kind</th><th scope='col'>Priority</th><th scope='col'>From Account</th><th scope='col'>To / Targets</th><th scope='col'>Action</th></tr></thead><tbody></tbody>");
    const polBody = polTable.querySelector("tbody");
    const polKinds = [
      "excess_sweep", "debt_payoff", "shortfall_cover", "payday_skim",
      "emergency_fund_target", "portfolio_rebalance", "retirement_drawdown",
      "sinking_fund", "roth_conversion_ladder", "mega_backdoor_roth"
    ];
    state.studio.policies.forEach(function (pol, idx) {
      appendRowCells(polBody, [
        makeCellInput("text", pol.name, function (v) { pol.name = v; }, null, null, false, "Policy Name"),
        makeCellSelect(polKinds, pol.kind, function (v) { pol.kind = v; }, false, "Kind"),
        makeCellInput("number", pol.priority, function (v) { pol.priority = v; }, "1", null, false, "Priority"),
        makeCellInput("text", pol.fromAccount, function (v) { pol.fromAccount = v; }, null, null, false, "From Account"),
        makeCellInput("text", pol.toAccount, function (v) { pol.toAccount = v; }, null, null, false, "To / Targets"),
        makeRemoveBtn(function () { removeStudioRow("policies", "policy", idx, pol.name); })
      ], polHeaders);
    });
    polHost.appendChild(polTable);
  }

  function populateStudioFromConfig(cfg) {
    state.studioBase = cfg ? structuredClone(cfg) : null;
    state.studioDirty = false;
    hideUndoToast();
    state.studio.rawConfig = cfg;
    const todayStr = new Date().toISOString().slice(0, 10);
    state.studio.start = String(cfg.start || todayStr);
    state.studio.days = Number(cfg.days || 365);
    state.studio.seed = Number(cfg.seed !== undefined && cfg.seed !== null ? cfg.seed : 42);
    state.studio._shownMeta = {
      start: String(state.studio.start),
      days: String(state.studio.days),
      seed: String(state.studio.seed)
    };

    const accounts = [];
    const rawAccs = cfg.accounts || {};
    Object.keys(rawAccs).forEach(function (accName) {
      const acc = rawAccs[accName] || {};
      const kind = String(acc.kind || "checking");
      const bal = acc.principal !== undefined && acc.principal !== null ? Number(acc.principal) : Number(acc.balance || 0);
      const rawRate = acc.expected_return !== undefined && acc.expected_return !== null
        ? acc.expected_return
        : (acc.apr !== undefined && acc.apr !== null ? acc.apr : (acc.annual_growth_rate ?? 0));
      const ratePct = formatRatePct(rawRate);
      const shown = { name: accName, kind: kind, balance: String(bal), ratePct: ratePct };
      accounts.push({
        name: accName,
        kind: kind,
        balance: String(bal),
        ratePct: ratePct,
        rateUneditable: typeof rawRate !== "number",
        _raw: structuredClone(acc),
        _shown: shown
      });
    });
    state.studio.accounts = accounts;

    state.studio.paychecks = (cfg.paychecks || []).map(function (p) {
      const sch = p.schedule || {};
      const schedEditable = Boolean(
        sch.monthly !== undefined || sch.semimonthly !== undefined || sch.weekly !== undefined || sch.biweekly !== undefined
      );
      let freq = "biweekly";
      if (sch.monthly !== undefined) freq = "monthly";
      else if (sch.semimonthly !== undefined) freq = "semimonthly";
      else if (sch.weekly !== undefined) freq = "weekly";
      const contribRaw = p.retirement_401k ? (p.retirement_401k.traditional_pct || 0) : 0;
      const contribPct = formatRatePct(contribRaw);
      const salaryNum = Number(p.annual_salary || 0);
      const shown = {
        name: String(p.name || ""),
        annualSalary: String(salaryNum),
        frequency: freq,
        contribPct: contribPct
      };
      return {
        name: shown.name,
        annualSalary: shown.annualSalary,
        frequency: freq,
        contribPct: contribPct,
        schedEditable: schedEditable,
        _raw: structuredClone(p),
        _shown: shown
      };
    });

    state.studio.flows = (cfg.flows || []).map(function (fl) {
      const sch = fl.schedule || {};
      const schedEditable = Boolean(
        sch.biweekly !== undefined || sch.weekly !== undefined || sch.yearly !== undefined || sch.monthly !== undefined
      );
      let scheduleType = "monthly";
      if (sch.biweekly !== undefined) scheduleType = "biweekly";
      else if (sch.weekly !== undefined) scheduleType = "weekly";
      else if (sch.yearly !== undefined) scheduleType = "yearly";
      const amountEditable = Boolean(fl.amount && typeof fl.amount === "object" && fl.amount.fixed !== undefined);
      const amtStr = amountEditable ? String(Number(fl.amount.fixed)) : "set in YAML";
      const fromVal = String(fl.from !== undefined ? fl.from : (fl.from_account || ""));
      const toVal = String(fl.to !== undefined ? fl.to : (fl.to_account || ""));
      const shown = {
        name: String(fl.name || ""),
        type: String(fl.type || "expense"),
        scheduleType: scheduleType,
        amount: amtStr,
        from: fromVal,
        to: toVal
      };
      return {
        name: shown.name,
        type: shown.type,
        scheduleType: scheduleType,
        amount: amtStr,
        amountEditable: amountEditable,
        schedEditable: schedEditable,
        from: fromVal,
        to: toVal,
        _raw: structuredClone(fl),
        _shown: shown
      };
    });

    state.studio.events = (cfg.events || []).map(function (ev) {
      const shown = {
        name: String(ev.name || ""),
        date: String(ev.date || state.studio.start),
        disableFlows: (ev.disable_flows || []).join(", "),
        enableFlows: (ev.enable_flows || []).join(", ")
      };
      return {
        name: shown.name,
        date: shown.date,
        disableFlows: shown.disableFlows,
        enableFlows: shown.enableFlows,
        _raw: structuredClone(ev),
        _shown: shown
      };
    });

    state.studio.policies = (cfg.policies || []).map(function (pol) {
      const kind = String(pol.kind || "excess_sweep");
      let fromAcc = String(pol.from_account || (pol.from_accounts || []).join(", "));
      let toAcc = String(pol.to_account || (pol.target_accounts || []).join(", "));
      if (kind === "mega_backdoor_roth") {
        fromAcc = String(pol.after_tax_source_account || "");
        toAcc = String(pol.roth_target_account || "");
      } else if (kind === "excess_sweep" && !toAcc && Array.isArray(pol.allocations) && pol.allocations.length > 0) {
        toAcc = pol.allocations.map(function (a) { return a.to_account; }).filter(Boolean).join(", ");
      }
      const priStr = String(Number(pol.priority !== undefined ? pol.priority : 10));
      const shown = {
        name: String(pol.name || ""),
        kind: kind,
        priority: priStr,
        fromAccount: fromAcc,
        toAccount: toAcc
      };
      return {
        name: shown.name,
        kind: kind,
        priority: priStr,
        fromAccount: fromAcc,
        toAccount: toAcc,
        _raw: structuredClone(pol),
        _shown: shown
      };
    });

    state.studio.goals = Array.isArray(cfg.goals) ? structuredClone(cfg.goals) : [];

    const tx = cfg.taxes || null;
    const ss = cfg.social_security || null;
    const startYear = Number(String(state.studio.start).slice(0, 4)) || 2026;
    const defYear = (Array.isArray(state.taxYears) && state.taxYears.indexOf(startYear) >= 0) ? startYear : (Array.isArray(state.taxYears) && state.taxYears.length > 0 ? state.taxYears[state.taxYears.length - 1] : 2026);
    state.studio.taxEnabled = Boolean(tx && tx.enabled);
    state.studio.taxYear = Number((tx && tx.tax_year) || defYear);
    state.studio.filingStatus = String((tx && tx.filing_status) || "single");
    state.studio.stateCode = String((tx && tx.state) || "");
    state.studio.ssEnabled = Boolean(ss && ss.enabled);
    state.studio.ssStartDate = String((ss && ss.start_date) || "2050-01-01");
    state.studio.ssMonthlyBenefit = String(Number((ss && ss.monthly_benefit !== undefined) ? ss.monthly_benefit : 2500));
    state.studio.rmdEnabled = Boolean(cfg.rmd_enabled);
    state.studio.birthDate = String(cfg.birth_date || "1960-01-01");
    state.studio._shownTaxMeta = {
      taxEnabled: state.studio.taxEnabled,
      taxYear: state.studio.taxYear,
      filingStatus: state.studio.filingStatus,
      stateCode: state.studio.stateCode,
      ssEnabled: state.studio.ssEnabled,
      ssStartDate: state.studio.ssStartDate,
      ssMonthlyBenefit: state.studio.ssMonthlyBenefit,
      rmdEnabled: state.studio.rmdEnabled,
      birthDate: state.studio.birthDate
    };
    renderStudioEditors();
    renderStudioTaxAndRetirementControls();
  }

  function renderStatePresetOptions() {
    const sel = document.getElementById("studio.state_tax_select");
    if (!sel) return;
    const current = sel.value || state.studio.stateCode || "";
    sel.textContent = "";
    const noneOpt = document.createElement("option");
    noneOpt.value = "";
    noneOpt.textContent = "None / Custom";
    sel.appendChild(noneOpt);
    (state.statePresets || []).forEach(function (preset) {
      const opt = document.createElement("option");
      opt.value = preset.code;
      opt.textContent = preset.code + " - " + preset.name;
      sel.appendChild(opt);
    });
    sel.value = current;
  }

  function renderStudioTaxAndRetirementControls() {
    const taxEn = document.getElementById("studio.tax_enabled_toggle");
    const taxYr = document.getElementById("studio.tax_year_select");
    const filing = document.getElementById("studio.filing_status_select");
    const stateSel = document.getElementById("studio.state_tax_select");
    const sourceEl = document.getElementById("studioStateSource");
    const ssEn = document.getElementById("studio.ss_enabled_toggle");
    const ssStart = document.getElementById("studio.ss_start_input");
    const ssBen = document.getElementById("studio.ss_benefit_input");
    const rmdEn = document.getElementById("studio.rmd_enabled_toggle");
    const birthIn = document.getElementById("studio.birth_date_input");

    if (taxEn) taxEn.checked = Boolean(state.studio.taxEnabled);
    if (taxYr) taxYr.value = String(state.studio.taxYear || 2026);
    if (filing) filing.value = String(state.studio.filingStatus || "single");
    if (stateSel) stateSel.value = String(state.studio.stateCode || "");
    if (ssEn) ssEn.checked = Boolean(state.studio.ssEnabled);
    if (ssStart) ssStart.value = String(state.studio.ssStartDate || "2050-01-01");
    if (ssBen) ssBen.value = String(state.studio.ssMonthlyBenefit !== undefined ? state.studio.ssMonthlyBenefit : 2500);
    if (rmdEn) rmdEn.checked = Boolean(state.studio.rmdEnabled);
    if (birthIn) birthIn.value = String(state.studio.birthDate || "1960-01-01");

    const code = String(state.studio.stateCode || "").toUpperCase();
    const match = (state.statePresets || []).find(function (p) { return p.code === code; });
    if (sourceEl) {
      sourceEl.textContent = match ? (match.code + " (" + match.taxYear + "): " + match.source) : "";
    }
  }

  function renderStudioLibrary(items) {
    state.libraryScenarios = Array.isArray(items) ? items : [];
    const host = document.getElementById("studioLibraryHost");
    if (!host) return;
    host.textContent = "";
    if (state.libraryScenarios.length === 0) {
      setHtml(host, "<p class='muted'>No saved scenarios yet. Save your edited scenario to store it on this computer.</p>");
      return;
    }
    const table = document.createElement("table");
    table.className = "studio-grid-table";
    setHtml(table, "<thead><tr><th scope='col'>Name</th><th scope='col'>Days</th><th scope='col'>Actions</th></tr></thead><tbody></tbody>");
    const tbody = table.querySelector("tbody");
    state.libraryScenarios.forEach(function (item) {
      const tr = document.createElement("tr");
      const nameTd = document.createElement("td");
      nameTd.setAttribute("data-label", "Name");
      nameTd.textContent = String(item.name || item.id);
      const daysTd = document.createElement("td");
      daysTd.setAttribute("data-label", "Days");
      daysTd.textContent = String(item.days || 365);
      const actTd = document.createElement("td");
      actTd.setAttribute("data-label", "Actions");
      const btnBar = document.createElement("div");
      btnBar.className = "controls-bar";

      const loadBtn = document.createElement("button");
      loadBtn.type = "button";
      loadBtn.className = "btn-secondary";
      loadBtn.textContent = "Load";
      loadBtn.setAttribute("data-testid", "studio.library_load_" + item.id);
      loadBtn.addEventListener("click", function () {
        function doLoadSaved() {
          if (item.config) {
            populateStudioFromConfig(item.config);
            const nameInput = document.getElementById("studio.library_name_input");
            if (nameInput) nameInput.value = String(item.name || "");
            setStatus("Loaded saved scenario '" + item.name + "'.", false);
          }
        }
        if (state.studioDirty) {
          openConfirmDialog("Replace the current Studio scenario? Your edits will be lost.", "Replace", doLoadSaved);
        } else {
          doLoadSaved();
        }
      });

      const dupBtn = document.createElement("button");
      dupBtn.type = "button";
      dupBtn.className = "btn-secondary";
      dupBtn.textContent = "Duplicate";
      dupBtn.setAttribute("data-testid", "studio.library_dup_" + item.id);
      dupBtn.addEventListener("click", async function () {
        const res = await apiPost("/api/library/duplicate", { id: item.id });
        if (res.ok) {
          renderStudioLibrary(res.scenarios || []);
          setStatus("Duplicated '" + item.name + "'.", false);
        } else {
          setStatus(res.error || "Unable to duplicate scenario.", true);
        }
      });

      const delBtn = document.createElement("button");
      delBtn.type = "button";
      delBtn.className = "btn-secondary";
      delBtn.textContent = "Delete";
      delBtn.setAttribute("data-testid", "studio.library_del_" + item.id);
      delBtn.addEventListener("click", function () {
        openConfirmDialog("Delete saved scenario '" + item.name + "'?", "Delete", async function () {
          const res = await apiPost("/api/library/delete", { id: item.id });
          if (res.ok) {
            renderStudioLibrary(res.scenarios || []);
            setStatus("Deleted saved scenario '" + item.name + "'.", false);
          } else {
            setStatus(res.error || "Unable to delete scenario.", true);
          }
        });
      });

      btnBar.appendChild(loadBtn);
      btnBar.appendChild(dupBtn);
      btnBar.appendChild(delBtn);
      actTd.appendChild(btnBar);
      tr.appendChild(nameTd);
      tr.appendChild(daysTd);
      tr.appendChild(actTd);
      tbody.appendChild(tr);
    });
    host.appendChild(table);
  }

  function newRowDefaults(section, startVal, row) {
    const debtKinds = { credit_card: true, loan: true, mortgage: true, student_loan: true, auto_loan: true };
    if (section === "accounts") {
      const bal = Number(row.balance || 0);
      const rateDec = Number(row.ratePct || 0) / 100;
      if (debtKinds[row.kind]) return { kind: row.kind, principal: bal, apr: rateDec, term_months: 120 };
      if (row.kind === "investment") return { kind: row.kind, balance: bal, expected_return: rateDec };
      return { kind: row.kind, balance: bal, annual_growth_rate: rateDec };
    }
    if (section === "paychecks") {
      const sch = row.frequency === "monthly" ? { monthly: 1 }
        : (row.frequency === "semimonthly" ? { semimonthly: [1, 15] }
        : (row.frequency === "weekly" ? { weekly: "fri" } : { biweekly: "fri", anchor: startVal }));
      return { name: row.name || "Salary", enabled: true, schedule: sch, annual_salary: Number(row.annualSalary || 0) };
    }
    if (section === "flows") {
      const sch = row.scheduleType === "biweekly" ? { biweekly: "fri", anchor: startVal }
        : (row.scheduleType === "weekly" ? { weekly: "fri" }
        : (row.scheduleType === "yearly" ? { yearly: { month: 1, day: 15 } } : { monthly: 1 }));
      return { name: row.name || "Flow", type: row.type, schedule: sch, amount: { fixed: Number(row.amount || 0) }, enabled: true };
    }
    if (section === "events") {
      return { name: row.name || "Event", enabled: true, date: row.date || startVal, disable_flows: [], enable_flows: [] };
    }
    return { name: row.name || "Policy", kind: row.kind, enabled: true, priority: Number(row.priority || 10) };
  }

  function writeField(target, section, field, val, startVal, accountsObj) {
    const debtKinds = { credit_card: true, loan: true, mortgage: true, student_loan: true, auto_loan: true };
    if (section === "accounts") {
      if (field === "kind") {
        target.kind = val;
      } else if (field === "balance") {
        if (debtKinds[target.kind || val.kind]) target.principal = Number(val || 0);
        else target.balance = Number(val || 0);
      } else if (field === "ratePct") {
        const rateDec = Number(val || 0) / 100;
        if (debtKinds[target.kind]) target.apr = rateDec;
        else if (target.kind === "investment") target.expected_return = rateDec;
        else target.annual_growth_rate = rateDec;
      }
      return;
    }
    if (section === "paychecks") {
      if (field === "name") target.name = val || "Salary";
      else if (field === "annualSalary") target.annual_salary = Number(val || 0);
      else if (field === "frequency") {
        target.schedule = val === "monthly" ? { monthly: 1 }
          : (val === "semimonthly" ? { semimonthly: [1, 15] }
          : (val === "weekly" ? { weekly: "fri" } : { biweekly: "fri", anchor: startVal }));
      } else if (field === "contribPct") {
        const pctDec = Number(val || 0) / 100;
        if (pctDec > 0) {
          target.retirement_401k = Object.assign(target.retirement_401k || { enabled: true, traditional_account: "traditional_401k" }, {
            enabled: true,
            traditional_pct: pctDec
          });
        } else if (target.retirement_401k) {
          target.retirement_401k.traditional_pct = 0.0;
        }
      }
      return;
    }
    if (section === "flows") {
      if (field === "name") target.name = val || "Flow";
      else if (field === "type") target.type = val;
      else if (field === "scheduleType") {
        target.schedule = val === "biweekly" ? { biweekly: "fri", anchor: startVal }
          : (val === "weekly" ? { weekly: "fri" }
          : (val === "yearly" ? { yearly: { month: 1, day: 15 } } : { monthly: 1 }));
      } else if (field === "amount") {
        target.amount = { fixed: Number(val || 0) };
      } else if (field === "from") {
        delete target.from_account;
        if (val && String(val).trim()) target.from = String(val).trim();
        else delete target.from;
      } else if (field === "to") {
        delete target.to_account;
        if (val && String(val).trim()) target.to = String(val).trim();
        else delete target.to;
      }
      return;
    }
    if (section === "events") {
      if (field === "name") target.name = val || "Event";
      else if (field === "date") target.date = val || startVal;
      else if (field === "disableFlows") {
        target.disable_flows = val ? String(val).split(",").map(function (s) { return s.trim(); }).filter(Boolean) : [];
      } else if (field === "enableFlows") {
        target.enable_flows = val ? String(val).split(",").map(function (s) { return s.trim(); }).filter(Boolean) : [];
      }
      return;
    }
    if (section === "policies") {
      if (field === "name") target.name = val || "Policy";
      else if (field === "kind") target.kind = val;
      else if (field === "priority") target.priority = Number(val || 10);
      else if (field === "fromAccount") {
        const fromList = val ? String(val).split(",").map(function (s) { return s.trim(); }).filter(Boolean) : [];
        if (target.kind === "shortfall_cover") target.from_accounts = fromList;
        else if (target.kind === "mega_backdoor_roth") target.after_tax_source_account = fromList[0] || "checking";
        else if (fromList[0]) target.from_account = fromList[0];
      } else if (field === "toAccount") {
        const toList = val ? String(val).split(",").map(function (s) { return s.trim(); }).filter(Boolean) : [];
        if (target.kind === "debt_payoff") target.target_accounts = toList;
        else if (target.kind === "mega_backdoor_roth") target.roth_target_account = toList[0] || "roth_ira";
        else if (target.kind === "excess_sweep" && toList.length > 0) {
          target.allocations = toList.map(function (t) { return { to_account: t, weight: 1.0 / toList.length }; });
        } else if (toList[0]) target.to_account = toList[0];
      }
    }
  }

  function mergeRow(section, row, startVal, accountsObj) {
    const out = row._raw ? structuredClone(row._raw) : newRowDefaults(section, startVal, row);
    const fieldMap = {
      accounts: ["kind", "balance", "ratePct"],
      paychecks: ["name", "annualSalary", "frequency", "contribPct"],
      flows: ["name", "type", "scheduleType", "amount", "from", "to"],
      events: ["name", "date", "disableFlows", "enableFlows"],
      policies: ["name", "kind", "priority", "fromAccount", "toAccount"]
    };
    const fields = fieldMap[section] || [];
    fields.forEach(function (field) {
      if (section === "accounts" && field === "ratePct" && row.rateUneditable) return;
      if (section === "paychecks" && field === "frequency" && row.schedEditable === false) return;
      if (section === "flows" && field === "scheduleType" && row.schedEditable === false) return;
      if (section === "flows" && field === "amount" && row.amountEditable === false) return;
      const now = row[field];
      if (!row._raw || !row._shown || String(now) !== String(row._shown[field])) {
        writeField(out, section, field, now, startVal, accountsObj);
      }
    });
    if (section === "policies" && !row._raw) {
      if (row.kind === "debt_payoff") out.schedule = out.schedule || { monthly: 26 };
      else if (row.kind === "roth_conversion_ladder") {
        out.conversion_amount = Number(out.conversion_amount || 40000);
        out.schedule = out.schedule || { yearly: { month: 1, day: 15 } };
      } else if (row.kind === "retirement_drawdown") {
        out.schedule = out.schedule || { monthly: 25 };
        if (out.target_checking_balance === undefined && out.fixed_withdrawal === undefined) {
          out.target_checking_balance = 5000;
        }
      } else if (row.kind === "excess_sweep") {
        out.schedule = out.schedule || { monthly: 28 };
      } else if (row.kind !== "payday_skim") {
        out.schedule = out.schedule || { monthly: 28 };
      }
    }
    return out;
  }

  function blankScenario() {
    const todayStr = new Date().toISOString().slice(0, 10);
    const maxYear = Array.isArray(state.taxYears) && state.taxYears.length > 0 ? state.taxYears[state.taxYears.length - 1] : 2026;
    return {
      start: todayStr,
      days: 365,
      accounts: {},
      flows: [],
      paychecks: [],
      events: [],
      policies: [],
      taxes: { enabled: false, tax_year: maxYear }
    };
  }

  function buildStudioConfigDict() {
    const startVal = document.getElementById("studio.start_input").value || "2026-01-01";
    const daysVal = Number(document.getElementById("studio.days_input").value || 365);
    const seedVal = Number(document.getElementById("studio.seed_input").value || 42);
    const out = state.studioBase ? structuredClone(state.studioBase) : blankScenario();
    const meta = state.studio._shownMeta;
    if (!state.studioBase || !meta || String(startVal) !== String(meta.start)) out.start = startVal;
    if (!state.studioBase || !meta || String(daysVal) !== String(meta.days)) out.days = daysVal;
    if (!state.studioBase || !meta || String(seedVal) !== String(meta.seed)) out.seed = seedVal;

    const accountsObj = {};
    state.studio.accounts.forEach(function (acc) {
      const cleanName = (acc.name || "account").trim();
      if (!cleanName) return;
      accountsObj[cleanName] = mergeRow("accounts", acc, startVal, accountsObj);
    });
    out.accounts = accountsObj;

    out.paychecks = state.studio.paychecks.map(function (p) { return mergeRow("paychecks", p, startVal, accountsObj); });
    out.flows = state.studio.flows.map(function (fl) { return mergeRow("flows", fl, startVal, accountsObj); });
    out.events = state.studio.events.map(function (ev) { return mergeRow("events", ev, startVal, accountsObj); });
    out.policies = state.studio.policies.map(function (pol) { return mergeRow("policies", pol, startVal, accountsObj); });
    if (!state.studioBase) out.goals = state.studio.goals || [];

    const tMeta = state.studio._shownTaxMeta;
    const taxChanged = !state.studioBase || !tMeta || (
      Boolean(state.studio.taxEnabled) !== Boolean(tMeta.taxEnabled) ||
      Number(state.studio.taxYear) !== Number(tMeta.taxYear) ||
      String(state.studio.filingStatus) !== String(tMeta.filingStatus) ||
      String(state.studio.stateCode || "") !== String(tMeta.stateCode || "")
    );
    if (taxChanged) {
      const nextTax = out.taxes ? structuredClone(out.taxes) : {};
      nextTax.enabled = Boolean(state.studio.taxEnabled);
      nextTax.tax_year = Number(state.studio.taxYear || 2026);
      nextTax.filing_status = String(state.studio.filingStatus || "single");
      if (!state.studioBase || !tMeta || String(state.studio.filingStatus) !== String(tMeta.filingStatus) || Number(state.studio.taxYear) !== Number(tMeta.taxYear)) {
        delete nextTax.federal_brackets;
        delete nextTax.ltcg_brackets;
        delete nextTax.ss_wage_base;
      }
      if (!state.studioBase || !tMeta || String(state.studio.stateCode || "") !== String(tMeta.stateCode || "") || String(state.studio.filingStatus) !== String(tMeta.filingStatus)) {
        delete nextTax.state_brackets;
      }
      if (state.studio.stateCode) {
        nextTax.state = String(state.studio.stateCode);
      } else {
        delete nextTax.state;
      }
      out.taxes = nextTax;
    }

    const ssChanged = !state.studioBase || !tMeta || (
      Boolean(state.studio.ssEnabled) !== Boolean(tMeta.ssEnabled) ||
      String(state.studio.ssStartDate) !== String(tMeta.ssStartDate) ||
      String(state.studio.ssMonthlyBenefit) !== String(tMeta.ssMonthlyBenefit)
    );
    if (ssChanged && (state.studio.ssEnabled || out.social_security)) {
      const nextSs = out.social_security ? structuredClone(out.social_security) : {};
      nextSs.enabled = Boolean(state.studio.ssEnabled);
      nextSs.start_date = String(state.studio.ssStartDate || "2050-01-01");
      nextSs.monthly_benefit = Number(state.studio.ssMonthlyBenefit || 0);
      out.social_security = nextSs;
    }

    const rmdChanged = !state.studioBase || !tMeta || (
      Boolean(state.studio.rmdEnabled) !== Boolean(tMeta.rmdEnabled) ||
      String(state.studio.birthDate) !== String(tMeta.birthDate)
    );
    if (rmdChanged && (state.studio.rmdEnabled || out.rmd_enabled || out.birth_date)) {
      out.rmd_enabled = Boolean(state.studio.rmdEnabled);
      if (state.studio.birthDate) out.birth_date = String(state.studio.birthDate);
    }
    return out;
  }

  function resetStudioBlank() {
    const cfg = blankScenario();
    state.studioBase = null;
    state.studio.rawConfig = null;
    state.studio.start = cfg.start;
    state.studio.days = cfg.days;
    state.studio.seed = 42;
    state.studio.taxEnabled = false;
    state.studio.taxYear = 2026;
    state.studio.filingStatus = "single";
    state.studio.stateCode = "";
    state.studio.ssEnabled = false;
    state.studio.ssStartDate = "2050-01-01";
    state.studio.ssMonthlyBenefit = "2500";
    state.studio.rmdEnabled = false;
    state.studio.birthDate = "1960-01-01";
    state.studio._shownMeta = null;
    state.studio._shownTaxMeta = null;
    state.studio.accounts = [];
    state.studio.paychecks = [];
    state.studio.flows = [];
    state.studio.events = [];
    state.studio.policies = [];
    state.studio.goals = [];
    state.studioDirty = false;
    hideUndoToast();
    const restoreBanner = document.getElementById("studioRestoreBar");
    if (restoreBanner) restoreBanner.hidden = true;
    renderStudioEditors();
    renderStudioTaxAndRetirementControls();
    apiPost("/api/prefs", { studio: null }).catch(ignoreBackgroundError);
  }

  function scenarioDisplayTitle(item) {
    return item.title || item.label || item.name;
  }

  function visibleScenarios(scenarios) {
    return (scenarios || []).filter(function (item) { return !item.fixture; });
  }

  function renderCompareChecklist(scenarios) {
    const host = document.getElementById("compareScenariosHost");
    if (!host) return;
    host.textContent = "";
    const choices = visibleScenarios(scenarios);
    const templates = choices.filter(function (i) { return i.group === "Templates"; });
    const examples = choices.filter(function (i) { return i.group !== "Templates"; });
    const ordered = templates.concat(examples);
    ordered.forEach(function (item, idx) {
      const label = document.createElement("label");
      label.className = "check-row";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.className = "compare-scenario-check";
      box.value = item.name;
      box.checked = idx < 2;
      const span = document.createElement("span");
      span.textContent = scenarioDisplayTitle(item);
      label.appendChild(box);
      label.appendChild(span);
      host.appendChild(label);
    });
  }

  function mapDisplayLabel(serverLabel) {
    return state.titleByLabel[serverLabel] || serverLabel;
  }

  function renderComparisonTable(rows) {
    const host = document.getElementById("compareTableHost");
    if (!host) return;
    host.textContent = "";
    if (!rows || rows.length === 0) {
      setHtml(host, "<p class='muted'>No comparison results returned.</p>");
      return;
    }
    const table = document.createElement("table");
    setHtml(
      table,
      "<thead><tr><th scope='col'>Scenario</th><th scope='col'>Ending Net Worth</th><th scope='col'>Delta vs Baseline</th><th scope='col'>Lowest Checking</th><th scope='col'>FI Target</th></tr></thead><tbody></tbody>"
    );
    const tbody = table.querySelector("tbody");
    rows.forEach(function (row) {
      const tr = document.createElement("tr");
      [
        mapDisplayLabel(row.scenario),
        formatUsd(row.endingNetWorth),
        formatUsd(row.deltaVsBaseline),
        formatUsd(row.lowestChecking),
        row.fiDate
      ].forEach(function (val) {
        const td = document.createElement("td");
        td.textContent = String(val);
        tr.appendChild(td);
      });
      tbody.appendChild(tr);
    });
    host.appendChild(table);
  }

  function readValidatedDays(inputId) {
    const inp = document.getElementById(inputId);
    const raw = inp ? String(inp.value).trim() : "";
    const n = Number(raw);
    if (!raw || !Number.isInteger(n) || n < 1 || n > 36500) {
      setStatus("Days must be between 1 and 36,500.", true);
      return null;
    }
    return n;
  }

  function currentPayload() {
    const days = readValidatedDays("scenario.days_input");
    if (days === null) return null;
    return {
      scenario: document.getElementById("scenario.select").value,
      days: days,
      realDollars: Boolean(state.realDollars),
      png: false
    };
  }

  function openConfirmDialog(message, okLabel, onConfirm) {
    const dlg = document.getElementById("confirmDialog");
    const msgEl = document.getElementById("confirmMessage");
    const cancelBtn = document.getElementById("studio.confirm_cancel");
    const okBtn = document.getElementById("studio.confirm_ok");
    if (!dlg || !msgEl || !cancelBtn || !okBtn) {
      onConfirm();
      return;
    }
    msgEl.textContent = message;
    okBtn.textContent = okLabel || "Replace";
    function cleanup() {
      okBtn.removeEventListener("click", handleOk);
      cancelBtn.removeEventListener("click", handleCancel);
      dlg.removeEventListener("cancel", handleCancel);
    }
    function handleOk() {
      cleanup();
      dlg.close();
      onConfirm();
    }
    function handleCancel() {
      cleanup();
      if (dlg.open) dlg.close();
    }
    okBtn.addEventListener("click", handleOk);
    cancelBtn.addEventListener("click", handleCancel);
    dlg.addEventListener("cancel", handleCancel);
    dlg.showModal();
    cancelBtn.focus();
  }

  function setupTablistKeyboard(containerSelector, onActivate) {
    const container = document.querySelector(containerSelector);
    if (!container) return;
    container.addEventListener("keydown", function (ev) {
      const tabs = Array.from(container.querySelectorAll('[role="tab"]'));
      const curIdx = tabs.indexOf(document.activeElement);
      if (curIdx < 0) return;
      let nextIdx = -1;
      if (ev.key === "ArrowRight") nextIdx = (curIdx + 1) % tabs.length;
      else if (ev.key === "ArrowLeft") nextIdx = (curIdx - 1 + tabs.length) % tabs.length;
      else if (ev.key === "Home") nextIdx = 0;
      else if (ev.key === "End") nextIdx = tabs.length - 1;
      if (nextIdx >= 0) {
        ev.preventDefault();
        tabs[nextIdx].focus();
        onActivate(tabs[nextIdx]);
      }
    });
  }

  function applyTheme(theme) {
    const root = document.documentElement;
    const toggleBtn = document.querySelector('[data-testid="header.theme_toggle"]');
    if (theme === "light") {
      root.setAttribute("data-theme", "light");
      if (toggleBtn) toggleBtn.textContent = "Dark Theme";
    } else {
      root.removeAttribute("data-theme");
      if (toggleBtn) toggleBtn.textContent = "Light Theme";
    }
  }

  async function initApp() {
    let prefs = {};
    try {
      const [health, prefsResp, scenData, libData] = await Promise.all([
        apiGet("/api/health").catch(function () { return {}; }),
        apiGet("/api/prefs").catch(function () { return {}; }),
        apiGet("/api/scenarios"),
        apiGet("/api/library").catch(function () { return { scenarios: [] }; })
      ]);
      if (health && health.version) state.version = String(health.version);
      if (health && Array.isArray(health.taxYears)) state.taxYears = health.taxYears;
      if (health && Array.isArray(health.statePresets)) state.statePresets = health.statePresets;
      if (health && Array.isArray(health.historicalCrises)) state.historicalCrises = health.historicalCrises;
      if (health && health.mode) state.mode = String(health.mode);
      prefs = (prefsResp && prefsResp.prefs) ? prefsResp.prefs : {};
      state.scenarios = scenData.scenarios || [];
      renderStatePresetOptions();
      renderStudioLibrary(libData.scenarios || []);
    } catch (err) {
      throw err;
    }

    state.realDollars = Boolean(prefs.realDollars);
    state.currencySymbol = String(prefs.currencySymbol || "$");
    state.numberLocale = String(prefs.numberLocale || "en-US");
    const realToggle = document.getElementById("sim.real_dollars_toggle");
    if (realToggle) realToggle.checked = state.realDollars;
    const symInp = document.getElementById("display.symbol_input");
    if (symInp) symInp.value = state.currencySymbol;
    const locSel = document.getElementById("display.locale_select");
    if (locSel) locSel.value = state.numberLocale;

    const prefersLight = window.matchMedia && window.matchMedia("(prefers-color-scheme: light)").matches;
    const initialTheme = prefs.theme || (prefersLight ? "light" : "dark");
    applyTheme(initialTheme);
    updateFooter();

    if (state.mode === "browser-tab") {
      const quitBtn = document.querySelector('[data-testid="app.quit"]');
      if (quitBtn) quitBtn.hidden = false;
      window.setInterval(function () { apiGet("/api/health").catch(ignoreBackgroundError); }, 15000);
    }

    state.scenarioByName = {};
    state.titleByLabel = {};
    state.scenarios.forEach(function (item) {
      state.scenarioByName[item.name] = item;
      state.titleByLabel[item.label] = scenarioDisplayTitle(item);
    });

    const select = document.getElementById("scenario.select");
    select.textContent = "";
    const choices = visibleScenarios(state.scenarios);
    const tplGroup = document.createElement("optgroup");
    tplGroup.label = "Templates";
    const exGroup = document.createElement("optgroup");
    exGroup.label = "Examples";
    choices.forEach(function (item) {
      const opt = document.createElement("option");
      opt.value = item.name;
      opt.textContent = scenarioDisplayTitle(item);
      if (item.group === "Templates") tplGroup.appendChild(opt);
      else exGroup.appendChild(opt);
    });
    if (tplGroup.children.length > 0) select.appendChild(tplGroup);
    if (exGroup.children.length > 0) select.appendChild(exGroup);

    const defaultChoice = (prefs.lastScenario && state.scenarioByName[prefs.lastScenario] && !state.scenarioByName[prefs.lastScenario].fixture)
      ? prefs.lastScenario
      : (state.scenarioByName["template_coast_fire.yaml"] ? "template_coast_fire.yaml" : (choices[0] ? choices[0].name : ""));
    if (defaultChoice) select.value = defaultChoice;

    renderCompareChecklist(state.scenarios);
    const selectedItem = state.scenarioByName[select.value];
    const initialDays = prefs.days || (selectedItem ? selectedItem.days : 365);
    document.getElementById("scenario.days_input").value = String(initialDays);

    if (prefs.studio && typeof prefs.studio === "object") {
      populateStudioFromConfig(prefs.studio);
      const restoreBar = document.getElementById("studioRestoreBar");
      if (restoreBar) restoreBar.hidden = false;
    } else if (select.value) {
      const detail = await apiGet("/api/scenario-detail?name=" + encodeURIComponent(select.value));
      if (detail.ok && detail.config) populateStudioFromConfig(detail.config);
    }

    if (select.value) {
      const initBody = currentPayload();
      if (initBody) {
        const res = await apiPost("/api/simulate", initBody);
        if (res.ok) state.lastRequests.dashboard = { url: "/api/simulate", body: initBody };
        applyResult(res, 0);
      }
    }
  }

  document.addEventListener("DOMContentLoaded", function () {
    document.querySelector('[data-testid="workspace.dashboard_tab"]').addEventListener("click", function () { switchWorkspace("dashboard"); });
    document.querySelector('[data-testid="workspace.studio_tab"]').addEventListener("click", function () { switchWorkspace("studio"); });
    document.querySelector('[data-testid="workspace.compare_tab"]').addEventListener("click", function () { switchWorkspace("compare"); });

    setupTablistKeyboard(".workspace-tabs", function (tabEl) {
      const tid = tabEl.getAttribute("data-testid");
      if (tid === "workspace.dashboard_tab") switchWorkspace("dashboard");
      else if (tid === "workspace.studio_tab") switchWorkspace("studio");
      else if (tid === "workspace.compare_tab") switchWorkspace("compare");
    });

    document.querySelector('[data-testid="charts.balances_tab"]').addEventListener("click", function () { showChart("balances"); });
    document.querySelector('[data-testid="charts.networth_tab"]').addEventListener("click", function () { showChart("networth"); });
    document.querySelector('[data-testid="charts.cashflow_tab"]').addEventListener("click", function () { showChart("cashflow"); });
    document.querySelector('[data-testid="charts.analytics_tab"]').addEventListener("click", function () { showChart("analytics"); });
    document.querySelector('[data-testid="charts.comparison_tab"]').addEventListener("click", function () { showChart("comparison"); });

    setupTablistKeyboard(".chart-tabs", function (tabEl) {
      const tid = tabEl.getAttribute("data-testid");
      if (tid === "charts.balances_tab") showChart("balances");
      else if (tid === "charts.networth_tab") showChart("networth");
      else if (tid === "charts.cashflow_tab") showChart("cashflow");
      else if (tid === "charts.analytics_tab") showChart("analytics");
      else if (tid === "charts.comparison_tab") showChart("comparison");
    });

    document.querySelector('[data-testid="header.theme_toggle"]').addEventListener("click", function () {
      const nextTheme = document.documentElement.getAttribute("data-theme") === "light" ? "dark" : "light";
      applyTheme(nextTheme);
      showChart(state.activeChartKey);
      renderCompareChart();
      apiPost("/api/prefs", { theme: nextTheme }).catch(ignoreBackgroundError);
    });

    const hideDailyBox = document.getElementById("ledger.hide_daily");
    if (hideDailyBox) {
      hideDailyBox.addEventListener("change", renderActiveLedger);
    }

    document.querySelector('[data-testid="scenario.select"]').addEventListener("change", function (ev) {
      const match = state.scenarios.find(function (item) { return item.name === ev.target.value; });
      if (match && match.days) {
        document.getElementById("scenario.days_input").value = String(match.days);
      }
    });

    document.querySelector('[data-testid="sim.run_btn"]').addEventListener("click", async function () {
      const body = currentPayload();
      if (!body) return;
      const jobId = (window.crypto && window.crypto.randomUUID) ? window.crypto.randomUUID() : ("sim_" + Date.now());
      const simBody = Object.assign({}, body, { jobId: jobId });
      const runOut = await withBusy("Running simulation...", function () { return apiPost("/api/simulate", simBody); }, jobId);
      if (runOut.value.ok) {
        state.lastRequests.dashboard = { url: "/api/simulate", body: body };
        apiPost("/api/prefs", { lastScenario: body.scenario, days: body.days }).catch(ignoreBackgroundError);
      }
      applyResult(runOut.value, runOut.elapsedSec);
    });

    const cancelBtn = document.querySelector('[data-testid="sim.cancel_btn"]');
    if (cancelBtn) {
      cancelBtn.addEventListener("click", function () {
        if (!state.activeJobId) return;
        cancelBtn.disabled = true;
        apiPost("/api/cancel", { jobId: state.activeJobId }).catch(ignoreBackgroundError);
      });
    }

    const realDollarsToggle = document.getElementById("sim.real_dollars_toggle");
    if (realDollarsToggle) {
      realDollarsToggle.addEventListener("change", async function () {
        state.realDollars = Boolean(realDollarsToggle.checked);
        apiPost("/api/prefs", { realDollars: state.realDollars }).catch(ignoreBackgroundError);
        const lastDash = state.lastRequests.dashboard;
        const reqUrl = lastDash ? lastDash.url : "/api/simulate";
        const baseBody = lastDash ? Object.assign({}, lastDash.body, { realDollars: state.realDollars }) : currentPayload();
        if (!baseBody) return;
        const runOut = await withBusy("Updating inflation basis...", function () { return apiPost(reqUrl, baseBody); });
        if (runOut.value.ok) state.lastRequests.dashboard = { url: reqUrl, body: baseBody };
        applyResult(runOut.value, runOut.elapsedSec);
      });
    }

    document.querySelector('[data-testid="sim.montecarlo_btn"]').addEventListener("click", async function () {
      const body = currentPayload();
      if (!body) return;
      const jobId = (window.crypto && window.crypto.randomUUID) ? window.crypto.randomUUID() : ("mc_" + Date.now());
      const mcBody = Object.assign({}, body, { jobId: jobId });
      const progEl = document.getElementById("mcProgress");
      if (progEl) {
        progEl.value = 0;
        progEl.hidden = false;
      }
      let pollId = null;
      const runOut = await withBusy("Running 100 Monte Carlo trials...", async function () {
        pollId = window.setInterval(async function () {
          try {
            const prog = await apiGet("/api/progress?job=" + encodeURIComponent(jobId));
            if (prog.ok && prog.total > 0 && progEl) {
              progEl.max = prog.total;
              progEl.value = prog.done;
              setStatus("Trial " + prog.done + " of " + prog.total, false);
            }
          } catch (pollErr) {
            ignoreBackgroundError(pollErr);
          }
        }, 500);
        try {
          return await apiPost("/api/montecarlo", mcBody);
        } finally {
          if (pollId !== null) window.clearInterval(pollId);
          if (progEl) progEl.hidden = true;
        }
      }, jobId);
      if (runOut.value.ok) state.lastRequests.analytics = { url: "/api/montecarlo", body: body };
      applyResult(runOut.value, runOut.elapsedSec);
    });

    const btBtn = document.querySelector('[data-testid="sim.backtest_btn"]');
    if (btBtn) {
      btBtn.addEventListener("click", async function () {
        const body = currentPayload();
        if (!body) return;
        const jobId = (window.crypto && window.crypto.randomUUID) ? window.crypto.randomUUID() : ("bt_" + Date.now());
        const btBody = Object.assign({}, body, { jobId: jobId, stockWeight: 1.0 });
        const runOut = await withBusy("Running historical backtest...", function () {
          return apiPost("/api/backtest", btBody);
        }, jobId);
        if (runOut.value.ok) state.lastRequests.analytics = { url: "/api/backtest", body: btBody };
        applyResult(runOut.value, runOut.elapsedSec);
      });
    }

    const crisisBtn = document.querySelector('[data-testid="sim.crisis_btn"]');
    if (crisisBtn) {
      crisisBtn.addEventListener("click", async function () {
        const body = currentPayload();
        if (!body) return;
        const crisisSel = document.getElementById("sim.crisis_select");
        const crisisBody = Object.assign({}, body, { crisisType: crisisSel ? crisisSel.value : "2008_gfc" });
        const runOut = await withBusy("Running historical crisis test...", function () {
          return apiPost("/api/crisis", crisisBody);
        });
        if (!runOut.value.ok) {
          setStatus(runOut.value.error || "Crisis test failed.", true);
          return;
        }
        setStatus(formatDurationLabel(runOut.value.message, runOut.elapsedSec), false);
      });
    }

    const exportHtmlBtn = document.querySelector('[data-testid="sim.export_html_btn"]');
    if (exportHtmlBtn) {
      exportHtmlBtn.addEventListener("click", async function () {
        const lastDash = state.lastRequests.dashboard;
        const body = lastDash ? Object.assign({}, lastDash.body) : currentPayload();
        if (!body) return;
        const runOut = await withBusy("Generating HTML report...", function () { return apiPost("/api/export-html", body); });
        if (!runOut.value.ok) {
          setStatus(runOut.value.error || "Unable to export HTML report.", true);
          return;
        }
        const blob = new Blob([runOut.value.html || ""], { type: "text/html;charset=utf-8" });
        const url = URL.createObjectURL(blob);
        const link = document.createElement("a");
        link.href = url;
        link.download = runOut.value.filename || "lifesim_report.html";
        link.click();
        URL.revokeObjectURL(url);
        setStatus("Downloaded " + link.download, false);
      });
    }

    const exportSqliteBtn = document.querySelector('[data-testid="sim.export_sqlite_btn"]');
    if (exportSqliteBtn) {
      exportSqliteBtn.addEventListener("click", async function () {
        const lastDash = state.lastRequests.dashboard;
        const body = lastDash ? Object.assign({}, lastDash.body) : currentPayload();
        if (!body) return;
        const runOut = await withBusy("Exporting SQLite database...", function () { return apiPost("/api/export-sqlite", body); });
        if (!runOut.value.ok || !runOut.value.sqliteBase64) {
          setStatus(runOut.value.error || "Unable to export SQLite.", true);
          return;
        }
        const binary = window.atob(runOut.value.sqliteBase64);
        const bytes = new Uint8Array(binary.length);
        for (let idx = 0; idx < binary.length; idx += 1) bytes[idx] = binary.charCodeAt(idx);
        const blob = new Blob([bytes], { type: "application/x-sqlite3" });
        const url = URL.createObjectURL(blob);
        const link = document.createElement("a");
        link.href = url;
        link.download = runOut.value.filename || "lifesim_ledger.sqlite";
        link.click();
        URL.revokeObjectURL(url);
        setStatus("Downloaded " + link.download, false);
      });
    }

    document.querySelector('[data-testid="sim.sensitivity_btn"]').addEventListener("click", async function () {
      const body = currentPayload();
      if (!body) return;
      const runOut = await withBusy("Running sensitivity...", function () { return apiPost("/api/sensitivity", body); });
      if (runOut.value.ok) state.lastRequests.analytics = { url: "/api/sensitivity", body: body };
      applyResult(runOut.value, runOut.elapsedSec);
    });

    document.querySelector('[data-testid="sim.export_btn"]').addEventListener("click", function () {
      if (!state.ledgerCsv) {
        setStatus("Run a simulation before exporting CSV.", true);
        return;
      }
      const blob = new Blob([state.ledgerCsv], { type: "text/csv;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = "lifesim_ledger.csv";
      link.click();
      URL.revokeObjectURL(url);
      setStatus("Downloaded lifesim_ledger.csv", false);
    });

    document.querySelector('[data-testid="sim.export_png_btn"]').addEventListener("click", async function () {
      const key = state.activeChartKey;
      let src = state.charts[key];
      if (!src) {
        const reqMeta = (key === "analytics" || key === "comparison") ? state.lastRequests[key] : state.lastRequests.dashboard;
        if (!reqMeta) {
          setStatus("No active chart available to export as PNG.", true);
          return;
        }
        const pngBody = Object.assign({}, reqMeta.body, { png: true });
        const runOut = await withBusy("Preparing image (the first export can take a minute)...", function () {
          return apiPost(reqMeta.url, pngBody);
        });
        if (!runOut.value.ok) {
          setStatus(runOut.value.error || "Unable to render PNG.", true);
          return;
        }
        if (runOut.value.charts) {
          Object.keys(runOut.value.charts).forEach(function (ck) {
            state.charts[ck] = runOut.value.charts[ck];
          });
        }
        src = state.charts[key];
      }
      if (!src) {
        setStatus("No active chart available to export as PNG.", true);
        return;
      }
      const link = document.createElement("a");
      link.href = src;
      link.download = "lifesim_" + key + ".png";
      link.click();
      setStatus("Downloaded lifesim_" + key + ".png", false);
    });

    document.getElementById("studio.start_input").addEventListener("input", function (ev) {
      state.studio.start = ev.target.value;
      markStudioDirty();
    });
    document.getElementById("studio.days_input").addEventListener("input", function (ev) {
      state.studio.days = ev.target.value;
      markStudioDirty();
    });
    document.getElementById("studio.seed_input").addEventListener("input", function (ev) {
      state.studio.seed = ev.target.value;
      markStudioDirty();
    });

    const taxToggle = document.getElementById("studio.tax_enabled_toggle");
    if (taxToggle) {
      taxToggle.addEventListener("change", function () {
        state.studio.taxEnabled = Boolean(taxToggle.checked);
        markStudioDirty();
      });
    }
    const taxYearSel = document.getElementById("studio.tax_year_select");
    if (taxYearSel) {
      taxYearSel.addEventListener("change", function () {
        state.studio.taxYear = Number(taxYearSel.value || 2026);
        state.taxYear = state.studio.taxYear;
        updateFooter();
        markStudioDirty();
      });
    }
    const filingSel = document.getElementById("studio.filing_status_select");
    if (filingSel) {
      filingSel.addEventListener("change", function () {
        state.studio.filingStatus = String(filingSel.value || "single");
        markStudioDirty();
      });
    }
    const stateSel = document.getElementById("studio.state_tax_select");
    if (stateSel) {
      stateSel.addEventListener("change", function () {
        state.studio.stateCode = String(stateSel.value || "");
        state.taxState = state.studio.stateCode || null;
        if (state.studio.stateCode) state.studio.taxEnabled = true;
        renderStudioTaxAndRetirementControls();
        updateFooter();
        markStudioDirty();
      });
    }
    const ssToggle = document.getElementById("studio.ss_enabled_toggle");
    if (ssToggle) {
      ssToggle.addEventListener("change", function () {
        state.studio.ssEnabled = Boolean(ssToggle.checked);
        markStudioDirty();
      });
    }
    const ssStart = document.getElementById("studio.ss_start_input");
    if (ssStart) {
      ssStart.addEventListener("input", function () {
        state.studio.ssStartDate = ssStart.value;
        markStudioDirty();
      });
    }
    const ssBen = document.getElementById("studio.ss_benefit_input");
    if (ssBen) {
      ssBen.addEventListener("input", function () {
        state.studio.ssMonthlyBenefit = ssBen.value;
        markStudioDirty();
      });
    }
    const rmdToggle = document.getElementById("studio.rmd_enabled_toggle");
    if (rmdToggle) {
      rmdToggle.addEventListener("change", function () {
        state.studio.rmdEnabled = Boolean(rmdToggle.checked);
        markStudioDirty();
      });
    }
    const birthIn = document.getElementById("studio.birth_date_input");
    if (birthIn) {
      birthIn.addEventListener("input", function () {
        state.studio.birthDate = birthIn.value;
        markStudioDirty();
      });
    }

    const saveLibBtn = document.querySelector('[data-testid="studio.save_library_btn"]');
    if (saveLibBtn) {
      saveLibBtn.addEventListener("click", async function () {
        const nameInput = document.getElementById("studio.library_name_input");
        const rawName = nameInput ? nameInput.value.trim() : "";
        if (!rawName) {
          setStatus("Enter a scenario name before saving to the library.", true);
          return;
        }
        const res = await apiPost("/api/library/save", { name: rawName, config: buildStudioConfigDict() });
        if (!res.ok) {
          setStatus(res.error || "Unable to save scenario.", true);
          return;
        }
        renderStudioLibrary(res.scenarios || []);
        setStatus("Saved '" + rawName + "' to scenario library.", false);
      });
    }

    const startFreshBtn = document.querySelector('[data-testid="studio.start_fresh"]');
    if (startFreshBtn) {
      startFreshBtn.addEventListener("click", function () {
        openConfirmDialog("Replace the current Studio scenario? Your edits will be lost.", "Replace", resetStudioBlank);
      });
    }

    const undoBtn = document.querySelector('[data-testid="studio.undo"]');
    if (undoBtn) {
      undoBtn.addEventListener("click", function () {
        if (!state.lastRemoved) return;
        const entry = state.lastRemoved;
        const list = state.studio[entry.section];
        if (Array.isArray(list)) {
          list.splice(Math.min(entry.index, list.length), 0, entry.item);
        }
        state.lastRemoved = null;
        hideUndoToast();
        renderStudioEditors();
        markStudioDirty();
      });
    }

    document.querySelector('[data-testid="studio.load_preset_btn"]').addEventListener("click", async function () {
      const name = document.getElementById("scenario.select").value || "template_coast_fire.yaml";
      async function doLoad() {
        const detail = await apiGet("/api/scenario-detail?name=" + encodeURIComponent(name));
        if (detail.ok && detail.config) {
          populateStudioFromConfig(detail.config);
          setStatus("Loaded " + name + " into Scenario Studio.", false);
        } else {
          setStatus(detail.error || "Unable to load selected preset.", true);
        }
      }
      if (state.studioDirty) {
        openConfirmDialog("Replace the current Studio scenario? Your edits will be lost.", "Replace", doLoad);
      } else {
        await doLoad();
      }
    });

    document.querySelector('[data-testid="studio.import_yaml_btn"]').addEventListener("click", function () {
      document.getElementById("studio.yaml_file_input").click();
    });

    document.querySelector('[data-testid="studio.yaml_file_input"]').addEventListener("change", async function (ev) {
      const file = ev.target.files && ev.target.files[0];
      if (!file) return;
      const text = await file.text();
      const res = await apiPost("/api/scenario-validate", { yamlText: text });
      if (!res.ok || !res.config) {
        setStatus(res.error || "Invalid YAML scenario file.", true);
        return;
      }
      function applyImport() {
        populateStudioFromConfig(res.config);
        setStatus("Imported " + file.name + " into Scenario Studio.", false);
      }
      if (state.studioDirty) {
        openConfirmDialog("Replace the current Studio scenario? Your edits will be lost.", "Replace", applyImport);
      } else {
        applyImport();
      }
    });

    document.querySelector('[data-testid="studio.download_yaml_btn"]').addEventListener("click", async function () {
      const res = await apiPost("/api/scenario-validate", { config: buildStudioConfigDict() });
      if (!res.ok) {
        setStatus(res.error || "Scenario Studio validation error.", true);
        return;
      }
      const blob = new Blob([res.yamlText], { type: "text/yaml;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = "custom_scenario.yaml";
      link.click();
      URL.revokeObjectURL(url);
      setStatus("Downloaded custom_scenario.yaml", false);
    });

    document.querySelector('[data-testid="studio.run_custom_btn"]').addEventListener("click", async function () {
      const days = readValidatedDays("studio.days_input");
      if (days === null) return;
      const body = { config: buildStudioConfigDict(), label: "Custom Studio", png: false };
      const runOut = await withBusy("Running simulation...", function () { return apiPost("/api/simulate-custom", body); });
      if (runOut.value.ok) {
        state.lastRequests.dashboard = { url: "/api/simulate-custom", body: body };
        switchWorkspace("dashboard");
      }
      applyResult(runOut.value, runOut.elapsedSec);
    });

    document.querySelector('[data-testid="studio.add_account_btn"]').addEventListener("click", function () {
      state.studio.accounts.push({ name: "savings_" + (state.studio.accounts.length + 1), kind: "hysa", balance: "5000", ratePct: "4", rateUneditable: false, _raw: null, _shown: null });
      renderStudioEditors();
      markStudioDirty();
    });
    document.querySelector('[data-testid="studio.add_paycheck_btn"]').addEventListener("click", function () {
      state.studio.paychecks.push({ name: "Income_" + (state.studio.paychecks.length + 1), annualSalary: "75000", frequency: "biweekly", contribPct: "5", schedEditable: true, _raw: null, _shown: null });
      renderStudioEditors();
      markStudioDirty();
    });
    document.querySelector('[data-testid="studio.add_flow_btn"]').addEventListener("click", function () {
      const defAcc = state.studio.accounts[0] ? state.studio.accounts[0].name : "";
      state.studio.flows.push({ name: "Flow_" + (state.studio.flows.length + 1), type: "expense", scheduleType: "monthly", amount: "300", amountEditable: true, schedEditable: true, from: defAcc, to: "", _raw: null, _shown: null });
      renderStudioEditors();
      markStudioDirty();
    });
    document.querySelector('[data-testid="studio.add_event_btn"]').addEventListener("click", function () {
      state.studio.events.push({ name: "Event_" + (state.studio.events.length + 1), date: state.studio.start, disableFlows: "", enableFlows: "", _raw: null, _shown: null });
      renderStudioEditors();
      markStudioDirty();
    });
    document.querySelector('[data-testid="studio.add_policy_btn"]').addEventListener("click", function () {
      const defAcc = state.studio.accounts[0] ? state.studio.accounts[0].name : "checking";
      state.studio.policies.push({ name: "Policy_" + (state.studio.policies.length + 1), kind: "excess_sweep", priority: "10", fromAccount: defAcc, toAccount: defAcc, _raw: null, _shown: null });
      renderStudioEditors();
      markStudioDirty();
    });

    document.querySelector('[data-testid="compare.run_btn"]').addEventListener("click", async function () {
      const days = readValidatedDays("scenario.days_input");
      if (days === null) return;
      const selected = [];
      document.querySelectorAll(".compare-scenario-check:checked").forEach(function (el) { selected.push(el.value); });
      const includeStudio = document.getElementById("compare.include_studio_toggle").checked;
      const body = { scenarios: selected, days: days, png: false };
      if (includeStudio) {
        body.customConfig = buildStudioConfigDict();
        body.customLabel = "Scenario Studio";
      }
      const runOut = await withBusy("Comparing...", function () { return apiPost("/api/compare", body); });
      const res = runOut.value;
      if (!res.ok) {
        setStatus(res.error || "Comparison failed.", true);
        return;
      }
      state.lastRequests.comparison = { url: "/api/compare", body: body };
      if (res.charts && res.charts.comparison) {
        state.charts.comparison = res.charts.comparison;
      }
      if (res.chartData && res.chartData.comparison) {
        const comp = structuredClone(res.chartData.comparison);
        if (Array.isArray(comp.series)) {
          comp.series.forEach(function (s) { s.name = mapDisplayLabel(s.name); });
        }
        state.chartData.comparison = comp;
      }
      renderCompareChart();
      renderComparisonTable(res.table || []);
      setStatus(formatDurationLabel(res.message || "Comparison complete.", runOut.elapsedSec), false);
    });

    const assumptionsBtn = document.querySelector('[data-testid="app.assumptions"]');
    const assumptionsDlg = document.getElementById("assumptionsDialog");
    const assumptionsClose = document.getElementById("app.assumptions_close");
    if (assumptionsBtn && assumptionsDlg && assumptionsClose) {
      assumptionsBtn.addEventListener("click", function () {
        assumptionsDlg.showModal();
      });
      assumptionsClose.addEventListener("click", function () {
        assumptionsDlg.close();
        assumptionsBtn.focus();
      });
      assumptionsDlg.addEventListener("cancel", function () {
        window.setTimeout(function () { assumptionsBtn.focus(); }, 0);
      });
    }

    const displayBtn = document.querySelector('[data-testid="header.display_btn"]');
    const displayDlg = document.getElementById("displayDialog");
    const displaySave = document.querySelector('[data-testid="display.save_btn"]');
    const displayCancel = document.querySelector('[data-testid="display.cancel_btn"]');
    if (displayBtn && displayDlg && displaySave && displayCancel) {
      displayBtn.addEventListener("click", function () {
        const symInp = document.getElementById("display.symbol_input");
        const locSel = document.getElementById("display.locale_select");
        if (symInp) symInp.value = state.currencySymbol || "$";
        if (locSel) locSel.value = state.numberLocale || "en-US";
        displayDlg.showModal();
      });
      displayCancel.addEventListener("click", function () {
        displayDlg.close();
        displayBtn.focus();
      });
      displaySave.addEventListener("click", async function () {
        const symInp = document.getElementById("display.symbol_input");
        const locSel = document.getElementById("display.locale_select");
        const nextSym = (symInp && symInp.value.trim()) ? symInp.value.trim().slice(0, 4) : "$";
        const nextLoc = locSel ? String(locSel.value || "en-US") : "en-US";
        const runOut = await withBusy("Updating display format...", async function () {
          return await apiPost("/api/prefs", { currencySymbol: nextSym, numberLocale: nextLoc }).catch(function () { return { ok: false }; });
        });
        const saved = runOut.value;
        if (!saved.ok) {
          setStatus(saved.error || "Invalid display format.", true);
          return;
        }
        state.currencySymbol = nextSym;
        state.numberLocale = nextLoc;
        displayDlg.close();
        displayBtn.focus();
        if (state.lastKpis) renderKpis(state.lastKpis);
        showChart(state.activeChartKey);
        renderCompareChart();
        renderActiveLedger();
        setStatus("Updated display format to " + nextSym + " (" + nextLoc + ").", false);
      });
    }

    const quitBtn = document.querySelector('[data-testid="app.quit"]');
    if (quitBtn) {
      quitBtn.addEventListener("click", function () {
        openConfirmDialog("Stop TimeIsMoneySim?", "Quit", async function () {
          await apiPost("/api/quit", {}).catch(ignoreBackgroundError);
          document.body.textContent = "TimeIsMoneySim has stopped. You can close this tab.";
        });
      });
    }

    initApp().catch(function (err) {
      setStatus("Failed to initialize scenarios: " + String(err), true);
    });
  });

  document.addEventListener("wheel", function (event) {
    const el = document.activeElement;
    if (el && el.type === "number" && el === event.target) el.blur();
  }, { passive: true });
})();
