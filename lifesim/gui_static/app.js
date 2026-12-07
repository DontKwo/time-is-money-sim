(function () {
  "use strict";

  function setHtml(el, html) {
    const isTable = html.startsWith("<thead");
    const doc = new DOMParser().parseFromString(isTable ? "<table>" + html + "</table>" : html, "text/html");
    el.replaceChildren(...(isTable ? doc.querySelector("table") : doc.body).childNodes);
  }


  const state = {
    scenarios: [],
    charts: {},
    chartData: {},
    hiddenSeries: {},
    ledgerCsv: "",
    activeChartKey: "balances",
    studio: {
      start: "2026-01-01",
      days: 365,
      seed: 42,
      accounts: [
        { name: "checking", kind: "checking", balance: 4000, rate: 0.0 },
        { name: "hysa", kind: "hysa", balance: 15000, rate: 0.045 }
      ],
      paychecks: [
        { name: "Salary", annualSalary: 95000, frequency: "biweekly", matchPct: 0.04 }
      ],
      flows: [
        { name: "Rent", type: "expense", scheduleType: "monthly", amount: 1800, from: "checking", to: "" }
      ],
      events: [],
      policies: [],
      goals: [{ name: "Emergency Buffer", kind: "net_worth", target_amount: 25000 }],
      rawConfig: null
    }
  };

  function setStatus(message) {
    const el = document.getElementById("statusBanner");
    if (el) el.textContent = message;
  }

  window.addEventListener("error", function (event) {
    setStatus("Unexpected interface error: " + (event.message || "Unknown failure"));
  });

  window.addEventListener("unhandledrejection", function (event) {
    setStatus("Request did not finish cleanly: " + (event.reason ? String(event.reason) : "Unknown error"));
  });

  function formatUsd(value) {
    const num = Number(value || 0);
    return "$" + num.toLocaleString(undefined, { minimumFractionDigits: 2, maximumFractionDigits: 2 });
  }

  function formatCompactUsd(value) {
    const num = Number(value || 0);
    const abs = Math.abs(num);
    const sign = num < 0 ? "-" : "";
    if (abs >= 1000000) return sign + "$" + (abs / 1000000).toFixed(2) + "M";
    if (abs >= 1000) return sign + "$" + (abs / 1000).toFixed(1) + "k";
    return sign + "$" + Math.round(abs);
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

  function renderTimeSeriesSvg(host, chartKey, title, dates, seriesDefs, rerenderFn) {
    if (!dates || dates.length === 0) return false;
    const tokens = getThemeTokens();
    const legendItems = seriesDefs.map(function (s, idx) {
      return { name: s.name, color: s.color || tokens.series[idx % tokens.series.length] };
    });
    const shell = buildSvgChartShell(host, title, [], chartKey, legendItems, rerenderFn);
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
    const shell = buildSvgChartShell(host, "Monthly Cashflow", [], chartKey, legendItems, rerenderFn);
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
    const shell = buildSvgChartShell(host, "Monte Carlo Net Worth Projection", badges, chartKey, legendItems, rerenderFn);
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

  function renderChartIntoHost(host, chartKey, rerenderFn) {
    const data = state.chartData[chartKey];
    if (!data) return false;
    if (chartKey === "balances") {
      return renderTimeSeriesSvg(host, chartKey, "Account Balances", data.dates, data.series || [], rerenderFn);
    }
    if (chartKey === "networth") {
      const series = [
        { name: "Total Net Worth", values: data.total_net_worth || [], fillArea: true },
        { name: "Liquid Net Worth", values: data.liquid_net_worth || [], dashed: true },
        { name: "Total Assets", values: data.total_assets || [] },
        { name: "Total Debt", values: data.total_debt || [] }
      ];
      return renderTimeSeriesSvg(host, chartKey, "Net Worth Trajectory", data.dates, series, rerenderFn);
    }
    if (chartKey === "cashflow") {
      return renderCashflowSvg(host, chartKey, data, rerenderFn);
    }
    if (chartKey === "analytics") {
      if (data.kind === "montecarlo") return renderMonteCarloSvg(host, chartKey, data, rerenderFn);
      if (data.kind === "tornado") return renderTornadoSvg(host, chartKey, data, rerenderFn);
    }
    if (chartKey === "comparison") {
      return renderTimeSeriesSvg(host, chartKey, "Scenario Net Worth Comparison", data.dates, data.series || [], rerenderFn);
    }
    return false;
  }

  async function apiGet(url) {
    const resp = await fetch(url, { cache: "no-store" });
    if (!resp.ok) throw new Error("HTTP " + resp.status);
    return resp.json();
  }

  async function apiPost(url, payload) {
    const resp = await fetch(url, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify(payload || {})
    });
    if (!resp.ok) throw new Error("HTTP " + resp.status);
    return resp.json();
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
      if (btn) btn.classList.toggle("active", isSelected);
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
      if (btn) btn.classList.toggle("active", key === chartKey);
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
    setHtml(table, "<thead><tr><th>Date</th><th>Flow</th><th>Account</th><th>Amount</th><th>Balance</th></tr></thead><tbody></tbody>");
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

  function applyResult(res) {
    if (!res.ok) {
      setStatus(res.error || "Simulation returned an error.");
      return;
    }
    if (res.kpis) {
      const kpi = res.kpis;
      document.getElementById("kpiNetWorth").textContent = formatUsd(kpi.endingNetWorth);
      document.getElementById("kpiLiquid").textContent = formatUsd(kpi.liquidNetWorth);
      document.getElementById("kpiDebt").textContent = formatUsd(kpi.totalDebt);
      document.getElementById("kpiGoals").textContent = String(kpi.goalsMet || "0 / 0");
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
      renderLedger(res.ledger);
    }
    showChart(res.defaultChart || state.activeChartKey);
    setStatus(res.message || "Completed simulation.");
  }

  function makeCellInput(type, val, onChange, step) {
    const inp = document.createElement("input");
    inp.className = "studio-input";
    inp.type = type;
    if (type === "number") inp.addEventListener("wheel", function () { inp.blur(); }, { passive: true });
    inp.value = val !== undefined && val !== null ? String(val) : "";
    if (step) inp.step = step;
    inp.addEventListener("input", function () { onChange(inp.value); });
    return inp;
  }

  function makeCellSelect(options, selected, onChange) {
    const sel = document.createElement("select");
    sel.className = "studio-input";
    options.forEach(function (optVal) {
      const opt = document.createElement("option");
      opt.value = optVal;
      opt.textContent = optVal;
      sel.appendChild(opt);
    });
    sel.value = selected;
    sel.addEventListener("change", function () { onChange(sel.value); });
    return sel;
  }

  function makeRemoveBtn(onClick) {
    const btn = document.createElement("button");
    btn.type = "button";
    btn.className = "btn-secondary";
    btn.textContent = "Remove";
    btn.addEventListener("click", onClick);
    return btn;
  }

  function renderStudioEditors() {
    document.getElementById("studio.start_input").value = state.studio.start;
    document.getElementById("studio.days_input").value = String(state.studio.days);
    document.getElementById("studio.seed_input").value = String(state.studio.seed);

    const accHost = document.getElementById("studioAccountsHost");
    accHost.textContent = "";
    const accTable = document.createElement("table");
    setHtml(accTable, "<thead><tr><th>Account Name</th><th>Kind</th><th>Starting Balance / Principal ($)</th><th>Annual Rate / APR</th><th>Action</th></tr></thead><tbody></tbody>");
    const accBody = accTable.querySelector("tbody");
    const accKinds = [
      "checking", "hysa", "savings", "cd", "investment",
      "traditional_401k", "roth_401k", "traditional_ira", "roth_ira",
      "hsa", "fsa", "529", "college_529",
      "credit_card", "loan", "mortgage", "student_loan", "auto_loan"
    ];
    state.studio.accounts.forEach(function (acc, idx) {
      const tr = document.createElement("tr");
      [
        makeCellInput("text", acc.name, function (v) { acc.name = v; }),
        makeCellSelect(accKinds, acc.kind, function (v) { acc.kind = v; }),
        makeCellInput("number", acc.balance, function (v) { acc.balance = Number(v || 0); }, "100"),
        makeCellInput("number", acc.rate, function (v) { acc.rate = Number(v || 0); }, "0.005"),
        makeRemoveBtn(function () { state.studio.accounts.splice(idx, 1); renderStudioEditors(); })
      ].forEach(function (el) { const td = document.createElement("td"); td.appendChild(el); tr.appendChild(td); });
      accBody.appendChild(tr);
    });
    accHost.appendChild(accTable);

    const payHost = document.getElementById("studioPaychecksHost");
    payHost.textContent = "";
    const payTable = document.createElement("table");
    setHtml(payTable, "<thead><tr><th>Paycheck Name</th><th>Annual Salary ($)</th><th>Frequency</th><th>401(k) Contrib (%)</th><th>Action</th></tr></thead><tbody></tbody>");
    const payBody = payTable.querySelector("tbody");
    state.studio.paychecks.forEach(function (pay, idx) {
      const tr = document.createElement("tr");
      [
        makeCellInput("text", pay.name, function (v) { pay.name = v; }),
        makeCellInput("number", pay.annualSalary, function (v) { pay.annualSalary = Number(v || 0); }, "1000"),
        makeCellSelect(["biweekly", "semimonthly", "monthly", "weekly"], pay.frequency, function (v) { pay.frequency = v; }),
        makeCellInput("number", pay.matchPct, function (v) { pay.matchPct = Number(v || 0); }, "0.01"),
        makeRemoveBtn(function () { state.studio.paychecks.splice(idx, 1); renderStudioEditors(); })
      ].forEach(function (el) { const td = document.createElement("td"); td.appendChild(el); tr.appendChild(td); });
      payBody.appendChild(tr);
    });
    payHost.appendChild(payTable);

    const flowHost = document.getElementById("studioFlowsHost");
    flowHost.textContent = "";
    const flowTable = document.createElement("table");
    setHtml(flowTable, "<thead><tr><th>Flow Name</th><th>Type</th><th>Cadence</th><th>Amount ($)</th><th>From Account</th><th>To Account</th><th>Action</th></tr></thead><tbody></tbody>");
    const flowBody = flowTable.querySelector("tbody");
    state.studio.flows.forEach(function (flow, idx) {
      const tr = document.createElement("tr");
      [
        makeCellInput("text", flow.name, function (v) { flow.name = v; }),
        makeCellSelect(["expense", "income", "transfer"], flow.type, function (v) { flow.type = v; }),
        makeCellSelect(["monthly", "biweekly", "weekly", "yearly"], flow.scheduleType, function (v) { flow.scheduleType = v; }),
        makeCellInput("number", flow.amount, function (v) { flow.amount = Number(v || 0); }, "50"),
        makeCellInput("text", flow.from, function (v) { flow.from = v; }),
        makeCellInput("text", flow.to, function (v) { flow.to = v; }),
        makeRemoveBtn(function () { state.studio.flows.splice(idx, 1); renderStudioEditors(); })
      ].forEach(function (el) { const td = document.createElement("td"); td.appendChild(el); tr.appendChild(td); });
      flowBody.appendChild(tr);
    });
    flowHost.appendChild(flowTable);

    const evHost = document.getElementById("studioEventsHost");
    evHost.textContent = "";
    const evTable = document.createElement("table");
    setHtml(evTable, "<thead><tr><th>Event Name</th><th>Date</th><th>Disable Flows (comma list)</th><th>Enable Flows (comma list)</th><th>Action</th></tr></thead><tbody></tbody>");
    const evBody = evTable.querySelector("tbody");
    state.studio.events.forEach(function (ev, idx) {
      const tr = document.createElement("tr");
      [
        makeCellInput("text", ev.name, function (v) { ev.name = v; }),
        makeCellInput("date", ev.date, function (v) { ev.date = v; }),
        makeCellInput("text", ev.disableFlows, function (v) { ev.disableFlows = v; }),
        makeCellInput("text", ev.enableFlows, function (v) { ev.enableFlows = v; }),
        makeRemoveBtn(function () { state.studio.events.splice(idx, 1); renderStudioEditors(); })
      ].forEach(function (el) { const td = document.createElement("td"); td.appendChild(el); tr.appendChild(td); });
      evBody.appendChild(tr);
    });
    evHost.appendChild(evTable);

    const polHost = document.getElementById("studioPoliciesHost");
    polHost.textContent = "";
    const polTable = document.createElement("table");
    setHtml(polTable, "<thead><tr><th>Policy Name</th><th>Kind</th><th>Priority</th><th>From Account</th><th>To / Targets</th><th>Action</th></tr></thead><tbody></tbody>");
    const polBody = polTable.querySelector("tbody");
    const polKinds = [
      "excess_sweep", "debt_payoff", "shortfall_cover", "payday_skim",
      "emergency_fund_target", "portfolio_rebalance", "retirement_drawdown",
      "sinking_fund", "roth_conversion_ladder", "mega_backdoor_roth"
    ];
    state.studio.policies.forEach(function (pol, idx) {
      const tr = document.createElement("tr");
      [
        makeCellInput("text", pol.name, function (v) { pol.name = v; }),
        makeCellSelect(polKinds, pol.kind, function (v) { pol.kind = v; }),
        makeCellInput("number", pol.priority, function (v) { pol.priority = Number(v || 10); }, "1"),
        makeCellInput("text", pol.fromAccount, function (v) { pol.fromAccount = v; }),
        makeCellInput("text", pol.toAccount, function (v) { pol.toAccount = v; }),
        makeRemoveBtn(function () { state.studio.policies.splice(idx, 1); renderStudioEditors(); })
      ].forEach(function (el) { const td = document.createElement("td"); td.appendChild(el); tr.appendChild(td); });
      polBody.appendChild(tr);
    });
    polHost.appendChild(polTable);
  }

  function populateStudioFromConfig(cfg) {
    state.studio.rawConfig = cfg;
    state.studio.start = String(cfg.start || "2026-01-01");
    state.studio.days = Number(cfg.days || 365);
    state.studio.seed = Number(cfg.seed !== undefined ? cfg.seed : 42);

    const accounts = [];
    const rawAccs = cfg.accounts || {};
    Object.keys(rawAccs).forEach(function (accName) {
      const acc = rawAccs[accName] || {};
      const kind = String(acc.kind || "checking");
      const bal = acc.principal !== undefined && acc.principal !== null ? Number(acc.principal) : Number(acc.balance || 0);
      const rate = acc.expected_return !== undefined && acc.expected_return !== null
        ? Number(acc.expected_return)
        : Number(acc.apr || acc.annual_growth_rate || 0);
      accounts.push({ name: accName, kind: kind, balance: bal, rate: rate });
    });
    state.studio.accounts = accounts;

    state.studio.paychecks = (cfg.paychecks || []).map(function (p) {
      let freq = "biweekly";
      const sch = p.schedule || {};
      if (sch.monthly !== undefined) freq = "monthly";
      else if (sch.semimonthly !== undefined) freq = "semimonthly";
      else if (sch.weekly !== undefined) freq = "weekly";
      const contrib = p.retirement_401k ? Number(p.retirement_401k.traditional_pct || 0) : 0;
      return {
        name: String(p.name || "Paycheck"),
        annualSalary: Number(p.annual_salary || 80000),
        frequency: freq,
        matchPct: contrib
      };
    });

    state.studio.flows = (cfg.flows || []).map(function (fl) {
      const sch = fl.schedule || {};
      let scheduleType = "monthly";
      if (sch.biweekly !== undefined) scheduleType = "biweekly";
      else if (sch.weekly !== undefined) scheduleType = "weekly";
      else if (sch.yearly !== undefined) scheduleType = "yearly";
      const amt = fl.amount && fl.amount.fixed !== undefined ? Number(fl.amount.fixed) : 0;
      return {
        name: String(fl.name || "Flow"),
        type: String(fl.type || "expense"),
        scheduleType: scheduleType,
        amount: amt,
        from: String(fl.from || fl.from_account || ""),
        to: String(fl.to || fl.to_account || "")
      };
    });

    state.studio.events = (cfg.events || []).map(function (ev) {
      return {
        name: String(ev.name || "Event"),
        date: String(ev.date || state.studio.start),
        disableFlows: (ev.disable_flows || []).join(", "),
        enableFlows: (ev.enable_flows || []).join(", ")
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
      return {
        name: String(pol.name || "Policy"),
        kind: kind,
        priority: Number(pol.priority || 10),
        fromAccount: fromAcc,
        toAccount: toAcc,
        _raw: pol
      };
    });

    state.studio.goals = Array.isArray(cfg.goals) ? cfg.goals : [];
    renderStudioEditors();
  }

  function buildStudioConfigDict() {
    const startVal = document.getElementById("studio.start_input").value || "2026-01-01";
    const daysVal = Number(document.getElementById("studio.days_input").value || 365);
    const seedVal = Number(document.getElementById("studio.seed_input").value || 42);
    const accountsObj = {};
    const debtKinds = { credit_card: true, loan: true, mortgage: true, student_loan: true, auto_loan: true };

    state.studio.accounts.forEach(function (acc) {
      const cleanName = (acc.name || "account").trim();
      if (!cleanName) return;
      if (debtKinds[acc.kind]) {
        accountsObj[cleanName] = { kind: acc.kind, principal: Number(acc.balance || 0), apr: Number(acc.rate || 0), term_months: 120 };
      } else if (acc.kind === "investment") {
        accountsObj[cleanName] = { kind: acc.kind, balance: Number(acc.balance || 0), expected_return: Number(acc.rate || 0) };
      } else {
        accountsObj[cleanName] = { kind: acc.kind, balance: Number(acc.balance || 0), annual_growth_rate: Number(acc.rate || 0) };
      }
    });

    const paychecksArr = state.studio.paychecks.map(function (p) {
      const sch = p.frequency === "monthly" ? { monthly: 1 }
        : (p.frequency === "semimonthly" ? { semimonthly: [1, 15] }
        : (p.frequency === "weekly" ? { weekly: "fri" } : { biweekly: "fri", anchor: startVal }));
      const entry = { name: p.name || "Salary", enabled: true, schedule: sch, annual_salary: Number(p.annualSalary || 0) };
      if (Number(p.matchPct || 0) > 0 && accountsObj.traditional_401k) {
        entry.retirement_401k = { enabled: true, traditional_pct: Number(p.matchPct), traditional_account: "traditional_401k" };
      }
      return entry;
    });

    const flowsArr = state.studio.flows.map(function (fl) {
      const sch = fl.scheduleType === "biweekly" ? { biweekly: "fri", anchor: startVal }
        : (fl.scheduleType === "weekly" ? { weekly: "fri" }
        : (fl.scheduleType === "yearly" ? { yearly: { month: 1, day: 15 } } : { monthly: 1 }));
      const obj = { name: fl.name || "Flow", type: fl.type, schedule: sch, amount: { fixed: Number(fl.amount || 0) }, enabled: true };
      if (fl.from && fl.from.trim()) obj.from = fl.from.trim();
      if (fl.to && fl.to.trim()) obj.to = fl.to.trim();
      return obj;
    });

    const eventsArr = state.studio.events.map(function (ev) {
      return {
        name: ev.name || "Event",
        enabled: true,
        date: ev.date || startVal,
        disable_flows: ev.disableFlows ? ev.disableFlows.split(",").map(function (s) { return s.trim(); }).filter(Boolean) : [],
        enable_flows: ev.enableFlows ? ev.enableFlows.split(",").map(function (s) { return s.trim(); }).filter(Boolean) : []
      };
    });

    const policiesArr = state.studio.policies.map(function (pol) {
      const base = pol._raw && pol._raw.kind === pol.kind ? Object.assign({}, pol._raw) : {};
      const item = Object.assign(base, {
        name: pol.name || "Policy",
        kind: pol.kind,
        enabled: true,
        priority: Number(pol.priority || 10)
      });
      const toList = pol.toAccount ? pol.toAccount.split(",").map(function (s) { return s.trim(); }).filter(Boolean) : [];
      const fromList = pol.fromAccount ? pol.fromAccount.split(",").map(function (s) { return s.trim(); }).filter(Boolean) : [];
      if (pol.kind === "debt_payoff") {
        item.from_account = fromList[0] || "checking";
        item.schedule = item.schedule || { monthly: 26 };
        item.target_accounts = toList;
      } else if (pol.kind === "shortfall_cover") {
        item.to_account = toList[0] || "checking";
        item.from_accounts = fromList;
      } else if (pol.kind === "mega_backdoor_roth") {
        item.after_tax_source_account = fromList[0] || "checking";
        item.roth_target_account = toList[0] || "roth_ira";
      } else if (pol.kind === "roth_conversion_ladder") {
        item.from_account = fromList[0] || "traditional_401k";
        item.to_account = toList[0] || "roth_ira";
        item.conversion_amount = Number(item.conversion_amount || 40000);
        item.schedule = item.schedule || { yearly: { month: 1, day: 15 } };
      } else if (pol.kind === "retirement_drawdown") {
        item.to_account = toList[0] || "checking";
        item.schedule = item.schedule || { monthly: 25 };
        if (item.target_checking_balance === undefined && item.fixed_withdrawal === undefined) {
          item.target_checking_balance = 5000;
        }
      } else if (pol.kind === "excess_sweep") {
        item.from_account = fromList[0] || "checking";
        item.schedule = item.schedule || { monthly: 28 };
        if (toList.length > 0 && (!Array.isArray(item.allocations) || item.allocations.length === 0)) {
          item.allocations = [{ to_account: toList[0], weight: 1.0 }];
        }
      } else {
        if (fromList[0]) item.from_account = fromList[0];
        if (toList[0]) item.to_account = toList[0];
        if (!item.schedule && pol.kind !== "payday_skim") item.schedule = { monthly: 28 };
      }
      return item;
    });

    return {
      start: startVal,
      days: daysVal,
      seed: seedVal,
      accounts: accountsObj,
      paychecks: paychecksArr,
      flows: flowsArr,
      events: eventsArr,
      policies: policiesArr,
      goals: state.studio.goals || []
    };
  }

  function renderCompareChecklist(scenarios) {
    const host = document.getElementById("compareScenariosHost");
    if (!host) return;
    host.textContent = "";
    scenarios.forEach(function (item, idx) {
      const label = document.createElement("label");
      label.className = "studio-check-label";
      const box = document.createElement("input");
      box.type = "checkbox";
      box.className = "compare-scenario-check";
      box.value = item.name;
      box.checked = idx < 2;
      const span = document.createElement("span");
      span.textContent = item.label;
      label.appendChild(box);
      label.appendChild(span);
      host.appendChild(label);
    });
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
    setHtml(table, "<thead><tr><th>Scenario</th><th>Ending Net Worth</th><th>Delta vs Baseline</th><th>Lowest Checking</th><th>FI Target</th></tr></thead><tbody></tbody>");
    const tbody = table.querySelector("tbody");
    rows.forEach(function (row) {
      const tr = document.createElement("tr");
      [
        row.scenario,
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

  function currentPayload() {
    return {
      scenario: document.getElementById("scenario.select").value,
      days: Number(document.getElementById("scenario.days_input").value || 365)
    };
  }

  async function initScenarios() {
    const data = await apiGet("/api/scenarios");
    state.scenarios = data.scenarios || [];
    const select = document.getElementById("scenario.select");
    select.textContent = "";
    state.scenarios.forEach(function (item) {
      const opt = document.createElement("option");
      opt.value = item.name;
      opt.textContent = item.label;
      select.appendChild(opt);
    });
    renderCompareChecklist(state.scenarios);
    renderStudioEditors();
    if (state.scenarios.length > 0) {
      document.getElementById("scenario.days_input").value = String(state.scenarios[0].days || 365);
      const res = await apiPost("/api/simulate", currentPayload());
      applyResult(res);
      const detail = await apiGet("/api/scenario-detail?name=" + encodeURIComponent(state.scenarios[0].name));
      if (detail.ok && detail.config) populateStudioFromConfig(detail.config);
    }
  }

  document.addEventListener("DOMContentLoaded", function () {
    document.querySelector('[data-testid="workspace.dashboard_tab"]').addEventListener("click", function () { switchWorkspace("dashboard"); });
    document.querySelector('[data-testid="workspace.studio_tab"]').addEventListener("click", function () { switchWorkspace("studio"); });
    document.querySelector('[data-testid="workspace.compare_tab"]').addEventListener("click", function () { switchWorkspace("compare"); });

    document.querySelector('[data-testid="charts.balances_tab"]').addEventListener("click", function () { showChart("balances"); });
    document.querySelector('[data-testid="charts.networth_tab"]').addEventListener("click", function () { showChart("networth"); });
    document.querySelector('[data-testid="charts.cashflow_tab"]').addEventListener("click", function () { showChart("cashflow"); });
    document.querySelector('[data-testid="charts.analytics_tab"]').addEventListener("click", function () { showChart("analytics"); });
    document.querySelector('[data-testid="charts.comparison_tab"]').addEventListener("click", function () { showChart("comparison"); });

    document.querySelector('[data-testid="header.theme_toggle"]').addEventListener("click", function (ev) {
      const root = document.documentElement;
      const isLight = root.getAttribute("data-theme") === "light";
      if (isLight) {
        root.removeAttribute("data-theme");
        ev.currentTarget.textContent = "Light Theme";
      } else {
        root.setAttribute("data-theme", "light");
        ev.currentTarget.textContent = "Dark Theme";
      }
      showChart(state.activeChartKey);
      renderCompareChart();
    });

    document.querySelector('[data-testid="scenario.select"]').addEventListener("change", function (ev) {
      const match = state.scenarios.find(function (item) { return item.name === ev.target.value; });
      if (match && match.days) {
        document.getElementById("scenario.days_input").value = String(match.days);
      }
    });

    document.querySelector('[data-testid="sim.run_btn"]').addEventListener("click", async function () {
      setStatus("Running daily-tick simulation...");
      applyResult(await apiPost("/api/simulate", currentPayload()));
    });

    document.querySelector('[data-testid="sim.montecarlo_btn"]').addEventListener("click", async function () {
      setStatus("Running 100 Monte Carlo trials...");
      applyResult(await apiPost("/api/montecarlo", currentPayload()));
    });

    document.querySelector('[data-testid="sim.sensitivity_btn"]').addEventListener("click", async function () {
      setStatus("Running parameter sensitivity sweep...");
      applyResult(await apiPost("/api/sensitivity", currentPayload()));
    });

    document.querySelector('[data-testid="sim.export_btn"]').addEventListener("click", function () {
      if (!state.ledgerCsv) {
        setStatus("Run a simulation before exporting CSV.");
        return;
      }
      const blob = new Blob([state.ledgerCsv], { type: "text/csv;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = "lifesim_ledger.csv";
      link.click();
      URL.revokeObjectURL(url);
      setStatus("Downloaded lifesim_ledger.csv");
    });

    document.querySelector('[data-testid="sim.export_png_btn"]').addEventListener("click", function () {
      const src = state.charts[state.activeChartKey];
      if (!src) {
        setStatus("No active chart available to export as PNG.");
        return;
      }
      const link = document.createElement("a");
      link.href = src;
      link.download = "lifesim_" + state.activeChartKey + ".png";
      link.click();
      setStatus("Downloaded lifesim_" + state.activeChartKey + ".png");
    });

    document.querySelector('[data-testid="studio.load_preset_btn"]').addEventListener("click", async function () {
      const name = document.getElementById("scenario.select").value || "example_mvp.yaml";
      const detail = await apiGet("/api/scenario-detail?name=" + encodeURIComponent(name));
      if (detail.ok && detail.config) {
        populateStudioFromConfig(detail.config);
        setStatus("Loaded " + name + " into Scenario Studio.");
      } else {
        setStatus(detail.error || "Unable to load selected preset.");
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
      if (res.ok && res.config) {
        populateStudioFromConfig(res.config);
        setStatus("Imported " + file.name + " into Scenario Studio.");
      } else {
        setStatus(res.error || "Invalid YAML scenario file.");
      }
    });

    document.querySelector('[data-testid="studio.download_yaml_btn"]').addEventListener("click", async function () {
      const res = await apiPost("/api/scenario-validate", { config: buildStudioConfigDict() });
      if (!res.ok) {
        setStatus(res.error || "Scenario Studio validation error.");
        return;
      }
      const blob = new Blob([res.yamlText], { type: "text/yaml;charset=utf-8" });
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = "custom_scenario.yaml";
      link.click();
      URL.revokeObjectURL(url);
      setStatus("Downloaded custom_scenario.yaml");
    });

    document.querySelector('[data-testid="studio.run_custom_btn"]').addEventListener("click", async function () {
      setStatus("Validating and simulating Scenario Studio configuration...");
      const res = await apiPost("/api/simulate-custom", { config: buildStudioConfigDict(), label: "Custom Studio" });
      applyResult(res);
      if (res.ok) switchWorkspace("dashboard");
    });

    document.querySelector('[data-testid="studio.add_account_btn"]').addEventListener("click", function () {
      state.studio.accounts.push({ name: "savings_" + (state.studio.accounts.length + 1), kind: "hysa", balance: 5000, rate: 0.04 });
      renderStudioEditors();
    });
    document.querySelector('[data-testid="studio.add_paycheck_btn"]').addEventListener("click", function () {
      state.studio.paychecks.push({ name: "Income_" + (state.studio.paychecks.length + 1), annualSalary: 75000, frequency: "biweekly", matchPct: 0.05 });
      renderStudioEditors();
    });
    document.querySelector('[data-testid="studio.add_flow_btn"]').addEventListener("click", function () {
      const defAcc = state.studio.accounts[0] ? state.studio.accounts[0].name : "checking";
      state.studio.flows.push({ name: "Flow_" + (state.studio.flows.length + 1), type: "expense", scheduleType: "monthly", amount: 300, from: defAcc, to: "" });
      renderStudioEditors();
    });
    document.querySelector('[data-testid="studio.add_event_btn"]').addEventListener("click", function () {
      state.studio.events.push({ name: "Event_" + (state.studio.events.length + 1), date: state.studio.start, disableFlows: "", enableFlows: "" });
      renderStudioEditors();
    });
    document.querySelector('[data-testid="studio.add_policy_btn"]').addEventListener("click", function () {
      const defAcc = state.studio.accounts[0] ? state.studio.accounts[0].name : "checking";
      state.studio.policies.push({ name: "Policy_" + (state.studio.policies.length + 1), kind: "excess_sweep", priority: 10, fromAccount: defAcc, toAccount: defAcc });
      renderStudioEditors();
    });

    document.querySelector('[data-testid="compare.run_btn"]').addEventListener("click", async function () {
      const selected = [];
      document.querySelectorAll(".compare-scenario-check:checked").forEach(function (el) { selected.push(el.value); });
      const includeStudio = document.getElementById("compare.include_studio_toggle").checked;
      const body = { scenarios: selected, days: Number(document.getElementById("scenario.days_input").value || 365) };
      if (includeStudio) {
        body.customConfig = buildStudioConfigDict();
        body.customLabel = "Scenario Studio";
      }
      setStatus("Comparing selected scenarios...");
      const res = await apiPost("/api/compare", body);
      if (!res.ok) {
        setStatus(res.error || "Comparison failed.");
        return;
      }
      if (res.charts && res.charts.comparison) {
        state.charts.comparison = res.charts.comparison;
      }
      if (res.chartData && res.chartData.comparison) {
        state.chartData.comparison = res.chartData.comparison;
      }
      renderCompareChart();
      renderComparisonTable(res.table || []);
      setStatus(res.message || "Comparison complete.");
    });

    initScenarios().catch(function (err) {
      setStatus("Failed to initialize scenarios: " + String(err));
    });
  });
})();
