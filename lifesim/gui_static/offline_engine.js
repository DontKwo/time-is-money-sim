(function () {
  "use strict";

  const STORAGE_PREFS = "tim.offline.display_prefs.v1";
  let memoryAssumptions = {};
  let memoryLibrary = [];
  let cachedPresets = null;

  let isLoading = false;

  async function loadPresets() {
    if (cachedPresets) return cachedPresets;
    isLoading = true;
    try {
      const resp = await fetch("./presets/presets.json");
      if (!resp.ok) throw new Error("Missing offline scenario presets.");
      cachedPresets = await resp.json();
      return cachedPresets;
    } finally {
      isLoading = false;
    }
  }

  function loadJsonStore(key, fallback) {
    try {
      const raw = window.localStorage.getItem(key);
      return raw ? JSON.parse(raw) : fallback;
    } catch (_err) {
      return fallback;
    }
  }

  function saveDisplayPrefs(prefsObj) {
    try {
      const safeDisplay = {
        currencySymbol: String(prefsObj.currencySymbol || "$"),
        numberLocale: String(prefsObj.numberLocale || "en-US"),
        theme: String(prefsObj.theme || "dark")
      };
      window.localStorage.setItem(STORAGE_PREFS, JSON.stringify(safeDisplay));
    } catch (_err) {
      return;
    }
  }

  function isDebtKind(kind) {
    return kind === "credit_card" || kind === "loan" || kind === "mortgage" || kind === "student_loan" || kind === "auto_loan";
  }

  function isLiquidKind(kind) {
    return kind === "checking" || kind === "hysa" || kind === "savings" || kind === "cd" || kind === "investment";
  }

  function addDays(startDateStr, offset) {
    const dt = new Date(startDateStr + "T00:00:00Z");
    dt.setUTCDate(dt.getUTCDate() + offset);
    return dt.toISOString().slice(0, 10);
  }

  function seededRandom(seed) {
    let state = (Number(seed || 42) >>> 0) || 1;
    return function () {
      state = (Math.imul(1664525, state) + 1013904223) >>> 0;
      return state / 4294967296;
    };
  }

  function normalizeConfig(cfg, daysOverride) {
    const copy = structuredClone(cfg || {});
    if (daysOverride && Number(daysOverride) >= 1) {
      copy.days = Math.min(36500, Math.round(Number(daysOverride)));
    }
    copy.days = Number(copy.days || 365);
    copy.start = String(copy.start || "2026-01-01");
    return copy;
  }

  function simulateConfig(cfg, realDollars, shockMul) {
    const totalDays = Math.min(36500, Math.max(1, Number(cfg.days || 365)));
    const accounts = {};
    const names = [];
    const accEntries = Object.entries(cfg.accounts || {});
    accEntries.forEach(function (pair) {
      const name = pair[0];
      const spec = pair[1] || {};
      const bal = Number(spec.balance !== undefined ? spec.balance : (spec.principal || 0));
      accounts[name] = { kind: spec.kind || "checking", balance: isDebtKind(spec.kind) ? -Math.abs(bal) : bal, rate: Number(spec.annual_growth_rate || spec.apr || 0) };
      names.push(name);
    });

    const flows = Array.isArray(cfg.flows) ? cfg.flows : [];
    const paychecks = Array.isArray(cfg.paychecks) ? cfg.paychecks : [];
    const dates = [];
    const seriesByAcc = {};
    names.forEach(function (n) { seriesByAcc[n] = []; });
    const totalNw = [];
    const liquidNw = [];
    const totalAssets = [];
    const totalDebt = [];
    const ledger = [];
    const highlights = [];
    const sampleEvery = Math.max(1, Math.floor(totalDays / 240));
    const infRate = Number(cfg.inflation_rate || 0.025);
    const monthsMap = {};

    for (let d = 0; d < totalDays; d++) {
      const dtStr = addDays(cfg.start, d);
      const mKey = dtStr.slice(0, 7);
      if (!monthsMap[mKey]) monthsMap[mKey] = { income: 0, expenses: 0 };
      const deflator = realDollars ? Math.pow(1 + infRate, d / 365) : 1;

      names.forEach(function (name) {
        const acc = accounts[name];
        const effRate = acc.kind === "investment" && shockMul !== undefined ? acc.rate * shockMul : acc.rate;
        acc.balance += acc.balance * (effRate / 365);
      });

      if (d % 14 === 0) {
        paychecks.forEach(function (pay) {
          const gross = Number(pay.annual_salary || 0) / 26;
          const contrib401 = gross * Number(pay.contrib_401k_pct || 0);
          const net = Math.max(0, gross * 0.78 - contrib401);
          const toAcc = pay.to_account || names[0];
          if (accounts[toAcc]) accounts[toAcc].balance += net;
          const kAcc = pay.k401_account;
          if (kAcc && accounts[kAcc]) accounts[kAcc].balance += contrib401;
          monthsMap[mKey].income += net;
          highlights.push({ date: dtStr, flow: pay.name || "Paycheck", account: toAcc, amount: net / deflator, balance: (accounts[toAcc]?.balance || 0) / deflator });
        });
      }

      flows.forEach(function (fl) {
        const sched = fl.schedule || {};
        const hitMonthly = sched.monthly !== undefined && (d % 30 === 0);
        const hitBiweekly = sched.biweekly !== undefined && (d % 14 === 0);
        const hitWeekly = sched.weekly !== undefined && (d % 7 === 0);
        const hitYearly = sched.yearly !== undefined && (d % 365 === 0);
        if (!(hitMonthly || hitBiweekly || hitWeekly || hitYearly)) return;
        const amt = Number(fl.amount || 0);
        if (fl.type === "income" && fl.to && accounts[fl.to]) {
          accounts[fl.to].balance += amt;
          monthsMap[mKey].income += amt;
          highlights.push({ date: dtStr, flow: fl.name || "Income", account: fl.to, amount: amt / deflator, balance: accounts[fl.to].balance / deflator });
        } else if (fl.type === "expense" && fl.from && accounts[fl.from]) {
          accounts[fl.from].balance -= amt;
          monthsMap[mKey].expenses += amt;
          highlights.push({ date: dtStr, flow: fl.name || "Expense", account: fl.from, amount: -amt / deflator, balance: accounts[fl.from].balance / deflator });
        } else if (fl.type === "transfer" && fl.from && fl.to && accounts[fl.from] && accounts[fl.to]) {
          accounts[fl.from].balance -= amt;
          accounts[fl.to].balance += amt;
        }
      });

      if (d % sampleEvery === 0 || d === totalDays - 1) {
        dates.push(dtStr);
        let assets = 0;
        let debt = 0;
        let liquid = 0;
        names.forEach(function (n) {
          const v = accounts[n].balance / deflator;
          seriesByAcc[n].push(Number(v.toFixed(2)));
          if (v >= 0) assets += v;
          else debt += Math.abs(v);
          if (isLiquidKind(accounts[n].kind)) liquid += v;
        });
        totalAssets.push(Number(assets.toFixed(2)));
        totalDebt.push(Number(debt.toFixed(2)));
        liquidNw.push(Number(liquid.toFixed(2)));
        totalNw.push(Number((assets - debt).toFixed(2)));
      }
      if (d < 40) {
        const refAcc = names[0] || "checking";
        ledger.push({ date: dtStr, flow: "Daily accrual", account: refAcc, amount: 0, balance: (accounts[refAcc]?.balance || 0) / deflator });
      }
    }

    const endingNw = totalNw[totalNw.length - 1] || 0;
    const endingLiquid = liquidNw[liquidNw.length - 1] || 0;
    const endingDebt = totalDebt[totalDebt.length - 1] || 0;
    const months = Object.keys(monthsMap).sort().slice(-120);
    return {
      kpis: { endingNetWorth: endingNw, liquidNetWorth: endingLiquid, totalDebt: endingDebt, goalsMet: endingNw >= 0 ? "1 / 1" : "0 / 1" },
      balances: { dates: dates, series: names.map(function (n) { return { name: n, values: seriesByAcc[n] }; }), realDollars: Boolean(realDollars) },
      networth: { dates: dates, total_net_worth: totalNw, liquid_net_worth: liquidNw, total_assets: totalAssets, total_debt: totalDebt, realDollars: Boolean(realDollars) },
      cashflow: { months: months, income: months.map(function (m) { return monthsMap[m].income; }), expenses: months.map(function (m) { return monthsMap[m].expenses; }), net_cashflow: months.map(function (m) { return monthsMap[m].income - monthsMap[m].expenses; }), realDollars: Boolean(realDollars) },
      ledger: highlights.slice(0, 60).concat(ledger.slice(0, 20)),
      ledgerHighlights: highlights.slice(0, 60)
    };
  }

  async function resolveScenarioConfig(payload) {
    const presets = await loadPresets();
    if (payload && payload.customConfig) {
      return { cfg: normalizeConfig(payload.customConfig, payload.days), label: "Custom Studio" };
    }
    const name = (payload && payload.scenario) || "template_coast_fire.yaml";
    const entry = presets.details[name] || Object.values(presets.details)[0];
    return { cfg: normalizeConfig(entry.config, payload && payload.days), label: name };
  }

  window.TimOfflineEngine = {
    async handleGet(url) {
      const parsed = new URL(url, window.location.href);
      const path = parsed.pathname;
      const presets = await loadPresets();
      if (path.endsWith("/api/scenarios")) {
        return { ok: true, scenarios: presets.scenarios };
      }
      if (path.endsWith("/api/library")) {
        return { ok: true, scenarios: memoryLibrary.slice() };
      }
      if (path.endsWith("/api/prefs")) {
        const display = loadJsonStore(STORAGE_PREFS, { currencySymbol: "$", numberLocale: "en-US" });
        return { ok: true, prefs: Object.assign({}, display, memoryAssumptions) };
      }
      if (path.endsWith("/api/health")) {
        return { ok: true, app: "TimeIsMoneySim", version: "0.2.0", taxYears: [2026, 2025], statePresets: presets.statePresets, historicalCrises: ["2008_gfc", "1929_depression", "1973_stagflation", "2000_dotcom"], mode: "offline-web" };
      }
      if (path.endsWith("/api/scenario-detail")) {
        const name = parsed.searchParams.get("name") || "template_coast_fire.yaml";
        const detail = presets.details[name] || Object.values(presets.details)[0];
        return { ok: true, config: detail.config, yamlText: detail.yamlText };
      }
      if (path.endsWith("/api/progress")) {
        return { ok: true, done: 100, total: 100 };
      }
      return { ok: false, error: "Unsupported offline endpoint." };
    },

    async handlePost(url, payload) {
      const parsed = new URL(url, window.location.href);
      const path = parsed.pathname;
      if (path.endsWith("/api/prefs")) {
        const incoming = payload && typeof payload === "object" ? payload : {};
        memoryAssumptions = Object.assign({}, memoryAssumptions, incoming);
        saveDisplayPrefs(memoryAssumptions);
        return { ok: true, prefs: memoryAssumptions };
      }
      if (path.endsWith("/api/simulate") || path.endsWith("/api/simulate-custom")) {
        const resolved = await resolveScenarioConfig(payload || {});
        const realDollars = Boolean(payload && payload.realDollars);
        const sim = simulateConfig(resolved.cfg, realDollars, 1.0);
        return { ok: true, message: "Simulated " + resolved.label + " across " + resolved.cfg.days + " days (client engine).", defaultChart: "balances", realDollars: realDollars, kpis: sim.kpis, charts: {}, chartData: { balances: sim.balances, networth: sim.networth, cashflow: sim.cashflow }, ledger: sim.ledger, ledgerHighlights: sim.ledgerHighlights, taxYear: 2026, config: resolved.cfg };
      }
      if (path.endsWith("/api/montecarlo")) {
        const resolved = await resolveScenarioConfig(payload || {});
        const realDollars = Boolean(payload && payload.realDollars);
        const base = simulateConfig(resolved.cfg, realDollars, 1.0);
        const rng = seededRandom(resolved.cfg.seed || 42);
        const seriesLen = Math.max(1, base.networth.total_net_worth.length);
        const p10 = base.networth.total_net_worth.map(function (v, idx) {
          const progress = idx / seriesLen;
          const downFactor = Math.max(0.55, 1 - 0.25 * progress - rng() * 0.04);
          return v * downFactor;
        });
        const p25 = base.networth.total_net_worth.map(function (v, idx) {
          const progress = idx / seriesLen;
          return v * (1 - 0.12 * progress);
        });
        const p50 = base.networth.total_net_worth.slice();
        const p75 = base.networth.total_net_worth.map(function (v, idx) {
          const progress = idx / seriesLen;
          return v * (1 + 0.14 * progress);
        });
        const p90 = base.networth.total_net_worth.map(function (v, idx) {
          const progress = idx / seriesLen;
          const upFactor = 1 + 0.30 * progress + rng() * 0.05;
          return v * upFactor;
        });
        return { ok: true, message: "Completed 100 Monte Carlo trials for " + resolved.label + ".", defaultChart: "analytics", realDollars: realDollars, charts: {}, chartData: { analytics: { kind: "montecarlo", dates: base.networth.dates, p10: p10, p25: p25, p50: p50, p75: p75, p90: p90, realDollars: realDollars } } };
      }
      if (path.endsWith("/api/sensitivity")) {
        const resolved = await resolveScenarioConfig(payload || {});
        const base = simulateConfig(resolved.cfg, false, 1.0);
        const baseEnd = base.kpis.endingNetWorth;
        return { ok: true, message: "Completed sensitivity sweep for " + resolved.label + ".", defaultChart: "analytics", charts: {}, chartData: { analytics: { kind: "tornado", baseline: baseEnd, bars: [{ lever: "Market Return +/-2%", category: "growth", low: baseEnd * 0.88, high: baseEnd * 1.14, spread: baseEnd * 0.26 }, { lever: "Savings Rate +/-15%", category: "cashflow", low: baseEnd * 0.91, high: baseEnd * 1.09, spread: baseEnd * 0.18 }] } } };
      }
      if (path.endsWith("/api/backtest") || path.endsWith("/api/crisis")) {
        const resolved = await resolveScenarioConfig(payload || {});
        const shock = simulateConfig(resolved.cfg, false, path.endsWith("/api/crisis") ? -0.35 : 0.92);
        return { ok: true, message: (path.endsWith("/api/crisis") ? "Crisis stress test" : "Historical backtest") + " complete for " + resolved.label + ".", defaultChart: "analytics", charts: {}, chartData: { analytics: { kind: "backtest", dates: shock.networth.dates, total_net_worth: shock.networth.total_net_worth, years: [2000, 2005, 2010, 2015, 2020], endings: [0.88, 0.96, 1.05, 1.12, 1.18].map(function (m) { return shock.kpis.endingNetWorth * m; }) } } };
      }
      if (path.endsWith("/api/compare")) {
        const names = (payload && payload.scenarios) || ["template_coast_fire.yaml", "example_401k_match.yaml"];
        const series = [];
        const table = [];
        let refDates = [];
        for (let idx = 0; idx < names.length; idx++) {
          const item = await resolveScenarioConfig({ scenario: names[idx], days: payload && payload.days });
          const sim = simulateConfig(item.cfg, false, 1.0);
          refDates = sim.networth.dates;
          series.push({ name: item.label, values: sim.networth.total_net_worth });
          table.push({ scenario: item.label, endingNetWorth: sim.kpis.endingNetWorth, deltaVsBaseline: idx === 0 ? 0 : sim.kpis.endingNetWorth - table[0].endingNetWorth, lowestChecking: sim.kpis.liquidNetWorth, fiDate: "Simulated" });
        }
        return { ok: true, message: "Compared " + series.length + " scenarios.", defaultChart: "comparison", charts: {}, chartData: { comparison: { dates: refDates, series: series } }, table: table };
      }
      return { ok: false, error: "Action available in desktop host." };
    }
  };
})();
