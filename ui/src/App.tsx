import React, { useCallback, useEffect, useMemo, useState } from "react";
import {
  AppShell,
  EmptyState,
  ErrorBanner,
  IconCrossfade,
  MaskRevealDialog,
  MoreOptionsMenu,
  RubberBandScroll,
  WheelSafeNumberInput,
  useConfirmPulse,
} from "@dontkwo/astryx-ui";
import { AnalyticsChartHost, InteractiveBalancesChart, SvgChartPreview } from "./ChartCanvas";
import { ComparePanel } from "./ComparePanel";
import { StudioPanel } from "./StudioPanel";
import { engineClient } from "./engineClient";
import { appStyles, sx } from "./styles";
import type {
  BacktestResponse,
  CompareResponse,
  CrisisResponse,
  DisplayPrefs,
  MonteCarloResponse,
  PresetsCatalog,
  SavedScenarioEntry,
  ScenarioModel,
  SensitivityResponse,
  SimResponse,
} from "./types";

const THEME_KEY = "tims_theme";
const DISPLAY_KEY = "tims_display_prefs";
const LIBRARY_KEY = "tims_saved_library";

function downloadTextFile(filename: string, content: string, mimeType: string): void {
  const blob = new Blob([content], { type: mimeType });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  URL.revokeObjectURL(url);
}

function SunSvg(): React.ReactElement {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
      <circle cx="12" cy="12" r="4" />
      <path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M4.93 19.07l1.41-1.41M17.66 6.34l1.41-1.41" />
    </svg>
  );
}

function MoonSvg(): React.ReactElement {
  return (
    <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" aria-hidden="true">
      <path d="M21 12.79A9 9 0 1 1 11.21 3 7 7 0 0 0 21 12.79z" />
    </svg>
  );
}

export function App(): React.ReactElement {
  const [theme, setTheme] = useState<"dark" | "light">(() => {
    const saved = typeof window !== "undefined" ? window.localStorage.getItem(THEME_KEY) : null;
    return saved === "light" ? "light" : "dark";
  });
  const [workspaceTab, setWorkspaceTab] = useState<"dashboard" | "studio" | "compare">("dashboard");
  const [chartTab, setChartTab] = useState<"balances" | "networth" | "cashflow" | "analytics" | "comparison">("balances");

  const [catalog, setCatalog] = useState<PresetsCatalog | null>(null);
  const [selectedScenario, setSelectedScenario] = useState<string>("example_fire_lifecycle.yaml");
  const [daysOverride, setDaysOverride] = useState<number>(730);
  const [realDollars, setRealDollars] = useState<boolean>(false);
  const [crisisType, setCrisisType] = useState<string>("2008_gfc");
  const [hideDailyGrowth, setHideDailyGrowth] = useState<boolean>(true);
  const [hiddenSeries, setHiddenSeries] = useState<Set<string>>(new Set());

  const [simResult, setSimResult] = useState<SimResponse | null>(null);
  const [mcResult, setMcResult] = useState<MonteCarloResponse | null>(null);
  const [sensResult, setSensResult] = useState<SensitivityResponse | null>(null);
  const [backtestResult, setBacktestResult] = useState<BacktestResponse | null>(null);
  const [crisisResult, setCrisisResult] = useState<CrisisResponse | null>(null);
  const [compareResult, setCompareResult] = useState<CompareResponse | null>(null);
  const [activeAnalyticsSvg, setActiveAnalyticsSvg] = useState<string>("");

  const [studioScenario, setStudioScenario] = useState<ScenarioModel | null>(null);
  const [studioUndoStack, setStudioUndoStack] = useState<ScenarioModel[]>([]);
  const [savedLibrary, setSavedLibrary] = useState<SavedScenarioEntry[]>(() => {
    try {
      const raw = typeof window !== "undefined" ? window.localStorage.getItem(LIBRARY_KEY) : null;
      return raw ? (JSON.parse(raw) as SavedScenarioEntry[]) : [];
    } catch {
      return [];
    }
  });

  const [compareSelected, setCompareSelected] = useState<string[]>([
    "template_house_downpayment_buy.yaml",
    "template_house_vs_invest_rent.yaml",
  ]);
  const [compareIncludeStudio, setCompareIncludeStudio] = useState<boolean>(false);

  const [displayPrefs, setDisplayPrefs] = useState<DisplayPrefs>(() => {
    try {
      const raw = typeof window !== "undefined" ? window.localStorage.getItem(DISPLAY_KEY) : null;
      return raw ? (JSON.parse(raw) as DisplayPrefs) : { symbol: "$", locale: "en-US" };
    } catch {
      return { symbol: "$", locale: "en-US" };
    }
  });
  const [draftSymbol, setDraftSymbol] = useState<string>(displayPrefs.symbol);
  const [draftLocale, setDraftLocale] = useState<string>(displayPrefs.locale);
  const [displayModalOpen, setDisplayModalOpen] = useState<boolean>(false);
  const [assumptionsOpen, setAssumptionsOpen] = useState<boolean>(false);

  const [busy, setBusy] = useState<boolean>(false);
  const [statusMsg, setStatusMsg] = useState<string>("Ready.");
  const [isError, setIsError] = useState<boolean>(false);
  const { pulseProps, triggerPulse } = useConfirmPulse();

  useEffect(() => {
    document.documentElement.setAttribute("data-theme", theme);
    window.localStorage.setItem(THEME_KEY, theme);
  }, [theme]);

  useEffect(() => {
    if (busy) {
      document.body.setAttribute("aria-busy", "true");
    } else {
      document.body.removeAttribute("aria-busy");
    }
  }, [busy]);

  useEffect(() => {
    window.localStorage.setItem(LIBRARY_KEY, JSON.stringify(savedLibrary));
  }, [savedLibrary]);

  const formatCurrency = useCallback(
    (amount: number): string => {
      const formatted = new Intl.NumberFormat(displayPrefs.locale, {
        minimumFractionDigits: 2,
        maximumFractionDigits: 2,
      }).format(Math.abs(amount));
      return `${amount < 0 ? "-" : ""}${displayPrefs.symbol}${formatted}`;
    },
    [displayPrefs],
  );

  const runSimulation = useCallback(
    async (opts: { scenarioName?: string; customScenario?: ScenarioModel; days?: number; useRealDollars?: boolean; darkTheme?: boolean }): Promise<void> => {
      setBusy(true);
      setIsError(false);
      setStatusMsg("Simulating daily cashflow trajectory...");
      try {
        const res = await engineClient.simulate({
          scenarioName: opts.scenarioName,
          scenarioJson: opts.customScenario,
          days: opts.days,
          realDollars: opts.useRealDollars ?? realDollars,
          dark: opts.darkTheme ?? theme === "dark",
        });
        setSimResult(res);
        setHiddenSeries(new Set());
        const nw = res.metrics.net_worth?.ending ?? 0;
        setStatusMsg(`Simulated ${res.dailyRecords.length} days. Ending net worth: ${formatCurrency(nw)}.`);
        triggerPulse();
      } catch (err) {
        setIsError(true);
        setStatusMsg(err instanceof Error ? err.message : String(err));
      } finally {
        setBusy(false);
      }
    },
    [formatCurrency, realDollars, theme, triggerPulse],
  );

  useEffect(() => {
    let active = true;
    (async (): Promise<void> => {
      try {
        const cat = await engineClient.listPresets();
        if (!active) return;
        setCatalog(cat);
        const firstPreset =
          cat.scenarios.find((s) => s.name === "example_fire_lifecycle.yaml") ?? cat.scenarios[0];
        if (firstPreset) {
          setSelectedScenario(firstPreset.name);
          setDaysOverride(firstPreset.days);
          const detail = cat.details[firstPreset.name];
          if (detail) {
            setStudioScenario(structuredClone(detail.config));
          }
          await runSimulation({
            scenarioName: firstPreset.name,
            days: firstPreset.days,
            useRealDollars: false,
            darkTheme: theme === "dark",
          });
        }
      } catch (err) {
        if (!active) return;
        setIsError(true);
        setStatusMsg(err instanceof Error ? err.message : String(err));
      }
    })();
    return () => {
      active = false;
    };
    // Run once on initial mount
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const handleSelectScenario = async (name: string): Promise<void> => {
    setSelectedScenario(name);
    const meta = catalog?.scenarios.find((s) => s.name === name);
    const nextDays = meta?.days ?? daysOverride;
    setDaysOverride(nextDays);
    const detail = catalog?.details[name];
    if (detail) {
      setStudioScenario(structuredClone(detail.config));
    }
    await runSimulation({ scenarioName: name, days: nextDays });
  };

  const handleMonteCarlo = async (): Promise<void> => {
    setBusy(true);
    setIsError(false);
    setStatusMsg("Running 100 Monte Carlo seeded projections...");
    try {
      const res = await engineClient.monteCarlo({
        scenarioName: selectedScenario,
        days: daysOverride,
        numRuns: 100,
        realDollars,
        dark: theme === "dark",
      });
      setMcResult(res);
      setActiveAnalyticsSvg(res.svg);
      setChartTab("analytics");
      setStatusMsg(
        `Monte Carlo (${res.result.num_runs} trials): Overdraft risk ${(res.result.prob_ever_overdrawn * 100).toFixed(1)}%.`,
      );
      triggerPulse();
    } catch (err) {
      setIsError(true);
      setStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleSensitivity = async (): Promise<void> => {
    setBusy(true);
    setIsError(false);
    setStatusMsg("Computing sensitivity tornado levers...");
    try {
      const res = await engineClient.sensitivity({
        scenarioName: selectedScenario,
        days: daysOverride,
        dark: theme === "dark",
      });
      setSensResult(res);
      setActiveAnalyticsSvg(res.svg);
      setChartTab("analytics");
      setStatusMsg(`Sensitivity completed across ${res.result.table.length} levers.`);
      triggerPulse();
    } catch (err) {
      setIsError(true);
      setStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleBacktest = async (): Promise<void> => {
    setBusy(true);
    setIsError(false);
    setStatusMsg("Running NYU Stern 1928-2025 historical backtest...");
    try {
      const res = await engineClient.backtest({
        scenarioName: selectedScenario,
        days: daysOverride,
        stockWeight: 0.8,
      });
      setBacktestResult(res);
      setStatusMsg(
        `Backtest (${res.result.horizon_years}y): ${res.result.successful_cohorts}/${res.result.total_cohorts} cohorts succeeded (Median ${formatCurrency(res.result.median_ending_nw)}).`,
      );
      triggerPulse();
    } catch (err) {
      setIsError(true);
      setStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCrisis = async (): Promise<void> => {
    setBusy(true);
    setIsError(false);
    setStatusMsg(`Stress testing against ${crisisType}...`);
    try {
      const res = await engineClient.crisis({
        scenarioName: selectedScenario,
        days: daysOverride,
        crisisType,
      });
      setCrisisResult(res);
      setStatusMsg(
        `Crisis ${res.summary.crisis_type}: Max drawdown ${res.summary.max_drawdown_pct.toFixed(1)}%, Ending ${formatCurrency(res.summary.end_net_worth)}.`,
      );
      triggerPulse();
    } catch (err) {
      setIsError(true);
      setStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCompare = async (): Promise<void> => {
    setBusy(true);
    setIsError(false);
    setStatusMsg("Comparing selected scenarios...");
    try {
      const res = await engineClient.compare({
        scenarioNames: compareSelected,
        customScenario: compareIncludeStudio ? studioScenario : null,
        customLabel: "Scenario Studio",
        realDollars,
        dark: theme === "dark",
      });
      setCompareResult(res);
      setStatusMsg(`Compared ${res.result.table.length} scenarios.`);
      triggerPulse();
    } catch (err) {
      setIsError(true);
      setStatusMsg(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const filteredLedgerRows = useMemo(() => {
    if (!simResult) return [];
    const base = hideDailyGrowth
      ? simResult.records.filter(
          (r) => !r.flow.endsWith("Investment Growth") && !r.flow.endsWith("Monthly Interest"),
        )
      : simResult.records;
    return base.slice(0, 150);
  }, [hideDailyGrowth, simResult]);

  const activeEndingNw = simResult?.metrics.net_worth?.ending ?? 0;
  const activeLiquidNw = simResult?.metrics.net_worth?.ending_liquid ?? 0;
  const activeDebt = simResult?.dailyRecords[simResult.dailyRecords.length - 1]?.total_debt ?? 0;
  const achievedGoals = simResult?.goalResults.filter((g) => g.achieved).length ?? 0;
  const totalGoals = simResult?.goalResults.length ?? 0;

  return (
    <RubberBandScroll>
      <AppShell
        markText="TM"
        title="TimeIsMoneySim"
        subtitle="Cashflow, tax, Scenario Studio & Monte Carlo"
        headerActions={
          <div {...sx("", appStyles.topActions)}>
            <div {...sx("", appStyles.tabBar)} role="tablist" aria-label="Workspaces">
              <button
                type="button"
                role="tab"
                aria-selected={workspaceTab === "dashboard"}
                data-testid="workspace.dashboard_tab"
                onClick={(): void => setWorkspaceTab("dashboard")}
                {...sx("", appStyles.tabBtn, workspaceTab === "dashboard" && appStyles.tabBtnActive)}
              >
                Dashboard
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={workspaceTab === "studio"}
                data-testid="workspace.studio_tab"
                onClick={(): void => setWorkspaceTab("studio")}
                {...sx("", appStyles.tabBtn, workspaceTab === "studio" && appStyles.tabBtnActive)}
              >
                Scenario Studio
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={workspaceTab === "compare"}
                data-testid="workspace.compare_tab"
                onClick={(): void => setWorkspaceTab("compare")}
                {...sx("", appStyles.tabBtn, workspaceTab === "compare" && appStyles.tabBtnActive)}
              >
                Compare
              </button>
            </div>
            <button
              type="button"
              data-testid="header.display_btn"
              onClick={(): void => {
                setDraftSymbol(displayPrefs.symbol);
                setDraftLocale(displayPrefs.locale);
                setDisplayModalOpen(true);
              }}
              {...sx("", appStyles.secondaryBtn)}
            >
              Currency ({displayPrefs.symbol})
            </button>
            <button
              type="button"
              data-testid="header.theme_toggle"
              aria-label="Toggle light or dark theme"
              onClick={(): void => setTheme((prev) => (prev === "dark" ? "light" : "dark"))}
              {...sx("", appStyles.secondaryBtn)}
            >
              <IconCrossfade
                active={theme === "dark"}
                whenActive={<SunSvg />}
                whenIdle={<MoonSvg />}
                label={theme === "dark" ? "Switch to light theme" : "Switch to dark theme"}
              />
              <span>{theme === "dark" ? "Light" : "Dark"}</span>
            </button>
          </div>
        }
      >
        {isError ? (
          <div role="region" aria-label="Simulation error">
            <ErrorBanner message={statusMsg} isError={isError} id="errorBanner" />
          </div>
        ) : null}

        {workspaceTab === "dashboard" ? (
          <div {...sx("", appStyles.stackColSm)}>
            <section {...sx("", appStyles.controlsBar)}>
              <div {...sx("", appStyles.controlRow)}>
                <label {...sx("", appStyles.inlineField)} htmlFor="scenario.select">
                  <span>Scenario</span>
                  <select
                    id="scenario.select"
                    data-testid="scenario.select"
                    value={selectedScenario}
                    onChange={(ev: React.ChangeEvent<HTMLSelectElement>): void => {
                      void handleSelectScenario(ev.target.value);
                    }}
                    {...sx("", appStyles.selectInput)}
                  >
                    {(catalog?.scenarios ?? []).map((item) => (
                      <option key={item.name} value={item.name}>
                        {item.title}
                      </option>
                    ))}
                  </select>
                </label>

                <label {...sx("", appStyles.inlineField)} htmlFor="scenario.days_input">
                  <span>Days</span>
                  <WheelSafeNumberInput
                    id="scenario.days_input"
                    testId="scenario.days_input"
                    ariaLabel="Simulation horizon days"
                    min={1}
                    max={36500}
                    value={daysOverride}
                    onChange={(d: number): void => setDaysOverride(Math.max(1, Math.min(36500, Math.round(d))))}
                  />
                </label>

                <label {...sx("", appStyles.checkLabel)} htmlFor="sim.real_dollars_toggle">
                  <input
                    id="sim.real_dollars_toggle"
                    data-testid="sim.real_dollars_toggle"
                    type="checkbox"
                    checked={realDollars}
                    onChange={(ev: React.ChangeEvent<HTMLInputElement>): void => {
                      const next = ev.target.checked;
                      setRealDollars(next);
                      void runSimulation({ scenarioName: selectedScenario, days: daysOverride, useRealDollars: next });
                    }}
                  />
                  <span>Today&apos;s dollars</span>
                </label>

                <button
                  type="button"
                  data-testid="sim.run_btn"
                  disabled={busy}
                  onClick={(): void => {
                    void runSimulation({ scenarioName: selectedScenario, days: daysOverride });
                  }}
                  {...sx(pulseProps.className, appStyles.primaryBtn)}
                  data-pulse={pulseProps["data-pulse"]}
                >
                  {busy ? "Simulating..." : "Run Simulation"}
                </button>

                {busy ? (
                  <button
                    type="button"
                    data-testid="sim.cancel_btn"
                    onClick={(): void => {
                      engineClient.cancelWorkerJobs();
                      setBusy(false);
                      setStatusMsg("Simulation cancelled.");
                    }}
                    {...sx("", appStyles.secondaryBtn)}
                  >
                    Cancel
                  </button>
                ) : null}
              </div>

              <MoreOptionsMenu label="More options">
                <div {...sx("", appStyles.disclosureBox)}>
                  <div {...sx("", appStyles.controlRow)}>
                    <button type="button" data-testid="sim.montecarlo_btn" disabled={busy} onClick={(): void => { void handleMonteCarlo(); }} {...sx("", appStyles.secondaryBtn)}>
                      Monte Carlo (100)
                    </button>
                    <button type="button" data-testid="sim.sensitivity_btn" disabled={busy} onClick={(): void => { void handleSensitivity(); }} {...sx("", appStyles.secondaryBtn)}>
                      Sensitivity
                    </button>
                    <button type="button" data-testid="sim.backtest_btn" disabled={busy} onClick={(): void => { void handleBacktest(); }} {...sx("", appStyles.secondaryBtn)}>
                      Backtest (1928-2025)
                    </button>
                    <select
                      id="sim.crisis_select"
                      data-testid="sim.crisis_select"
                      aria-label="Crisis stress scenario"
                      value={crisisType}
                      onChange={(ev: React.ChangeEvent<HTMLSelectElement>): void => setCrisisType(ev.target.value)}
                      {...sx("", appStyles.selectInput)}
                    >
                      <option value="2008_gfc">2008 Financial Crisis</option>
                      <option value="1929_depression">1929 Great Depression</option>
                      <option value="1973_stagflation">1973 Stagflation</option>
                      <option value="2000_dotcom">2000 Dot-Com Crash</option>
                    </select>
                    <button type="button" data-testid="sim.crisis_btn" disabled={busy} onClick={(): void => { void handleCrisis(); }} {...sx("", appStyles.secondaryBtn)}>
                      Crisis Test
                    </button>
                  </div>
                  <div {...sx("", appStyles.controlRow)}>
                    <button
                      type="button"
                      data-testid="sim.export_btn"
                      disabled={!simResult}
                      onClick={(): void => {
                        if (!simResult) return;
                        downloadTextFile(`${selectedScenario.replace(".yaml", "")}_ledger.csv`, simResult.ledgerCsv, "text/csv;charset=utf-8");
                      }}
                      {...sx("", appStyles.secondaryBtn)}
                    >
                      Export CSV
                    </button>
                    <button
                      type="button"
                      data-testid="sim.export_png_btn"
                      disabled={!simResult}
                      onClick={(): void => {
                        if (!simResult) return;
                        const svg = chartTab === "networth" ? simResult.charts.netWorthSvg : simResult.charts.balancesSvg;
                        if (engineClient.isTauriDesktop()) {
                          void engineClient.nativeExport("png", simResult.scenario, svg).then((p) => setStatusMsg(`Saved PNG: ${p}`));
                        } else {
                          downloadTextFile("chart.svg", svg, "image/svg+xml;charset=utf-8");
                        }
                      }}
                      {...sx("", appStyles.secondaryBtn)}
                    >
                      Export Chart
                    </button>
                    <button
                      type="button"
                      data-testid="sim.export_html_btn"
                      disabled={!simResult}
                      onClick={(): void => {
                        if (!simResult) return;
                        if (engineClient.isTauriDesktop()) {
                          void engineClient.nativeExport("html", simResult.scenario).then((p) => setStatusMsg(`Saved HTML report: ${p}`));
                        } else {
                          downloadTextFile("report.svg", simResult.charts.netWorthSvg, "image/svg+xml;charset=utf-8");
                        }
                      }}
                      {...sx("", appStyles.secondaryBtn)}
                    >
                      HTML Report
                    </button>
                    <button
                      type="button"
                      data-testid="sim.export_sqlite_btn"
                      disabled={!simResult || !engineClient.isTauriDesktop()}
                      title={engineClient.isTauriDesktop() ? "Export SQLite DB" : "SQLite export available in Desktop app"}
                      onClick={(): void => {
                        if (!simResult) return;
                        void engineClient.nativeExport("sqlite", simResult.scenario).then((p) => setStatusMsg(`Saved SQLite DB: ${p}`));
                      }}
                      {...sx("", appStyles.secondaryBtn)}
                    >
                      SQLite DB
                    </button>
                  </div>
                  {backtestResult ? (
                    <p style={{ margin: 0, fontSize: "0.82rem" }}>
                      <strong>Backtest:</strong> {backtestResult.result.successful_cohorts}/{backtestResult.result.total_cohorts} cohorts succeeded ({(backtestResult.result.success_rate * 100).toFixed(1)}%), P10 {formatCurrency(backtestResult.result.p10_ending_nw)}, Median {formatCurrency(backtestResult.result.median_ending_nw)}, P90 {formatCurrency(backtestResult.result.p90_ending_nw)}.
                    </p>
                  ) : null}
                  {crisisResult ? (
                    <p style={{ margin: 0, fontSize: "0.82rem" }}>
                      <strong>Crisis ({crisisResult.summary.crisis_type}):</strong> Drawdown {crisisResult.summary.max_drawdown_pct.toFixed(1)}%, Ending Net Worth {formatCurrency(crisisResult.summary.end_net_worth)}.
                    </p>
                  ) : null}
                </div>
              </MoreOptionsMenu>
            </section>

            <section {...sx("", appStyles.kpiStrip)} aria-label="Simulation Summary Metrics">
              <div {...sx("", appStyles.kpiCell)}>
                <span {...sx("", appStyles.kpiLabel)}>Ending Net Worth</span>
                <span id="kpiNetWorth" {...sx("", appStyles.kpiValue)}>
                  {simResult ? formatCurrency(activeEndingNw) : "--"}
                </span>
              </div>
              <div {...sx("", appStyles.kpiCell)}>
                <span {...sx("", appStyles.kpiLabel)}>Liquid Net Worth</span>
                <span id="kpiLiquid" {...sx("", appStyles.kpiValue)}>
                  {simResult ? formatCurrency(activeLiquidNw) : "--"}
                </span>
              </div>
              <div {...sx("", appStyles.kpiCell)}>
                <span {...sx("", appStyles.kpiLabel)}>Total Debt</span>
                <span id="kpiDebt" {...sx("", appStyles.kpiValue)}>
                  {simResult ? formatCurrency(activeDebt) : "--"}
                </span>
              </div>
              <div {...sx("", appStyles.kpiCell)}>
                <span {...sx("", appStyles.kpiLabel)}>Goals Achieved</span>
                <span id="kpiGoals" {...sx("", appStyles.kpiValue)}>
                  {simResult ? `${achievedGoals}/${totalGoals}` : "--"}
                </span>
              </div>
            </section>

            <div {...sx("", appStyles.tabBar)} role="tablist" aria-label="Analytics Views">
              <button
                type="button"
                role="tab"
                aria-selected={chartTab === "balances"}
                data-testid="charts.balances_tab"
                onClick={(): void => setChartTab("balances")}
                {...sx("", appStyles.tabBtn, chartTab === "balances" && appStyles.tabBtnActive)}
              >
                Account Balances
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={chartTab === "networth"}
                data-testid="charts.networth_tab"
                onClick={(): void => setChartTab("networth")}
                {...sx("", appStyles.tabBtn, chartTab === "networth" && appStyles.tabBtnActive)}
              >
                Net Worth Stack
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={chartTab === "cashflow"}
                data-testid="charts.cashflow_tab"
                onClick={(): void => setChartTab("cashflow")}
                {...sx("", appStyles.tabBtn, chartTab === "cashflow" && appStyles.tabBtnActive)}
              >
                Monthly Cashflow
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={chartTab === "analytics"}
                data-testid="charts.analytics_tab"
                onClick={(): void => setChartTab("analytics")}
                {...sx("", appStyles.tabBtn, chartTab === "analytics" && appStyles.tabBtnActive)}
              >
                Monte Carlo / Tornado
              </button>
              <button
                type="button"
                role="tab"
                aria-selected={chartTab === "comparison"}
                data-testid="charts.comparison_tab"
                onClick={(): void => setChartTab("comparison")}
                {...sx("", appStyles.tabBtn, chartTab === "comparison" && appStyles.tabBtnActive)}
              >
                Scenario Comparison
              </button>
            </div>

            <section id="chartSvgHost" {...sx("", appStyles.chartSurface)} aria-label="Primary Projection Chart">
              {chartTab === "balances" || chartTab === "networth" ? (
                simResult ? (
                  <InteractiveBalancesChart
                    dailyRecords={simResult.dailyRecords}
                    accountMeta={simResult.accountMeta}
                    goals={simResult.goalResults}
                    mode={chartTab}
                    hiddenKeys={hiddenSeries}
                    onToggleKey={(k: string): void => {
                      setHiddenSeries((prev) => {
                        const next = new Set(prev);
                        if (next.has(k)) next.delete(k);
                        else next.add(k);
                        return next;
                      });
                    }}
                    formatCurrency={formatCurrency}
                    symbol={displayPrefs.symbol}
                  />
                ) : (
                  <EmptyState title="Computing projection" hint="Select a scenario or click Run Simulation." />
                )
              ) : null}

              {chartTab === "cashflow" ? (
                simResult?.charts.cashflowSvg ? (
                  <SvgChartPreview svgMarkup={simResult.charts.cashflowSvg} altLabel="Monthly cashflow chart" />
                ) : (
                  <EmptyState title="No cashflow data" />
                )
              ) : null}

              {chartTab === "analytics" ? (
                <AnalyticsChartHost
                  svgMarkup={activeAnalyticsSvg}
                  mcResult={mcResult?.result ?? null}
                  sensResult={sensResult?.result ?? null}
                  formatCurrency={formatCurrency}
                />
              ) : null}

              {chartTab === "comparison" ? (
                compareResult?.svg ? (
                  <SvgChartPreview svgMarkup={compareResult.svg} altLabel="Scenario comparison chart" />
                ) : (
                  <EmptyState
                    title="No comparison computed"
                    hint="Switch to the Compare tab and click Run Comparison."
                  />
                )
              ) : null}
            </section>

            <section {...sx("", appStyles.sectionPanel)}>
              <div {...sx("", appStyles.sectionHeader)}>
                <h2 style={{ margin: 0, fontSize: "1rem" }}>Transaction Ledger Preview</h2>
                <label {...sx("", appStyles.checkLabel)} htmlFor="ledger.hide_daily">
                  <input
                    id="ledger.hide_daily"
                    data-testid="ledger.hide_daily"
                    type="checkbox"
                    checked={hideDailyGrowth}
                    onChange={(ev: React.ChangeEvent<HTMLInputElement>): void => setHideDailyGrowth(ev.target.checked)}
                  />
                  <span>Hide daily growth rows</span>
                </label>
              </div>
              {filteredLedgerRows.length === 0 ? (
                <EmptyState title="No transactions visible" hint="Uncheck Hide daily growth rows or run a simulation." />
              ) : (
                <RubberBandScroll className={sx("", appStyles.scrollTable).className}>
                  <table {...sx("", appStyles.table)}>
                    <thead>
                      <tr>
                        <th {...sx("", appStyles.th)}>Date</th>
                        <th {...sx("", appStyles.th)}>Flow</th>
                        <th {...sx("", appStyles.th)}>Account</th>
                        <th {...sx("", appStyles.th)}>Amount</th>
                        <th {...sx("", appStyles.th)}>Balance</th>
                      </tr>
                    </thead>
                    <tbody>
                      {filteredLedgerRows.map((row, idx) => (
                        <tr key={`${row.date}-${row.flow}-${row.account}-${idx}`}>
                          <td {...sx("", appStyles.td)}>{row.date}</td>
                          <td {...sx("", appStyles.td)}>{row.flow}</td>
                          <td {...sx("", appStyles.td)}>{row.account}</td>
                          <td {...sx("", appStyles.td)}>{formatCurrency(row.amount)}</td>
                          <td {...sx("", appStyles.td)}>{formatCurrency(row.balance)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </RubberBandScroll>
              )}
            </section>
          </div>
        ) : null}

        {workspaceTab === "studio" ? (
          <StudioPanel
            scenario={studioScenario}
            scenariosCatalog={catalog?.scenarios ?? []}
            selectedPresetName={selectedScenario}
            statePresets={catalog?.statePresets ?? []}
            savedLibrary={savedLibrary}
            canUndo={studioUndoStack.length > 0}
            onChangeScenario={(next: ScenarioModel): void => {
              if (studioScenario) {
                setStudioUndoStack((prev) => [...prev.slice(-19), studioScenario]);
              }
              setStudioScenario(next);
            }}
            onLoadPreset={(name: string): void => {
              const detail = catalog?.details[name];
              if (detail) {
                setStudioScenario(structuredClone(detail.config));
                setStatusMsg(`Loaded preset ${name} into Scenario Studio.`);
              }
            }}
            onImportYaml={(file: File): void => {
              void file.text().then(async (txt) => {
                const parsed = await engineClient.parseYaml(txt);
                setStudioScenario(parsed);
                setStatusMsg(`Imported ${file.name} into Scenario Studio.`);
              }).catch((err) => {
                setIsError(true);
                setStatusMsg(err instanceof Error ? err.message : String(err));
              });
            }}
            onExportYaml={(): void => {
              if (!studioScenario) return;
              void engineClient.toYaml(studioScenario).then((yamlStr) => {
                downloadTextFile("studio_scenario.yaml", yamlStr, "text/yaml;charset=utf-8");
              });
            }}
            onSaveToLibrary={(name: string): void => {
              if (!studioScenario) return;
              const entry: SavedScenarioEntry = {
                id: `plan_${Date.now()}`,
                name,
                updatedAt: new Date().toISOString(),
                scenario: structuredClone(studioScenario),
              };
              setSavedLibrary((prev) => [entry, ...prev]);
              setStatusMsg(`Saved '${name}' locally.`);
            }}
            onLoadFromLibrary={(entry: SavedScenarioEntry): void => {
              setStudioScenario(structuredClone(entry.scenario));
              setStatusMsg(`Loaded '${entry.name}'.`);
            }}
            onDeleteFromLibrary={(id: string): void => {
              setSavedLibrary((prev) => prev.filter((item) => item.id !== id));
            }}
            onResetStudio={(): void => {
              const detail = catalog?.details[selectedScenario];
              if (detail) {
                setStudioScenario(structuredClone(detail.config));
                setStudioUndoStack([]);
                setStatusMsg("Reset Scenario Studio to active preset.");
              }
            }}
            onUndo={(): void => {
              if (studioUndoStack.length === 0) return;
              const prev = studioUndoStack[studioUndoStack.length - 1];
              setStudioUndoStack((s) => s.slice(0, -1));
              setStudioScenario(prev);
            }}
            onSimulateStudio={(): void => {
              if (!studioScenario) return;
              setWorkspaceTab("dashboard");
              void runSimulation({ customScenario: studioScenario });
            }}
            busy={busy}
          />
        ) : null}

        {workspaceTab === "compare" ? (
          <ComparePanel
            scenariosCatalog={catalog?.scenarios ?? []}
            selectedNames={compareSelected}
            includeStudio={compareIncludeStudio}
            compareResult={compareResult}
            busy={busy}
            onToggleName={(name: string): void => {
              setCompareSelected((prev) =>
                prev.includes(name) ? prev.filter((n) => n !== name) : [...prev, name],
              );
            }}
            onToggleIncludeStudio={setCompareIncludeStudio}
            onRunCompare={(): void => {
              void handleCompare();
            }}
            formatCurrency={formatCurrency}
          />
        ) : null}

        <footer {...sx("", appStyles.footer)} data-testid="app.footer">
          <span id="statusBanner" role="status" aria-live="polite">
            TimeIsMoneySim v0.3.0 | {statusMsg} | US tax tables 2025/2026 | Local-only data
          </span>
          <div {...sx("", appStyles.controlRow)}>
            <button
              type="button"
              data-testid="app.assumptions"
              onClick={(): void => setAssumptionsOpen(true)}
              {...sx("", appStyles.secondaryBtn)}
            >
              Assumptions &amp; limits
            </button>
            {engineClient.isTauriDesktop() ? (
              <button
                type="button"
                data-testid="app.quit"
                onClick={(): void => {
                  void engineClient.quitDesktop();
                }}
                {...sx("", appStyles.secondaryBtn)}
              >
                Quit
              </button>
            ) : null}
          </div>
        </footer>

        <MaskRevealDialog open={assumptionsOpen} title="Assumptions and limits" onClose={(): void => setAssumptionsOpen(false)}>
          <ul {...sx("", appStyles.modalList)}>
            <li>US federal income tax uses IRS brackets matching scenario start year (2025 or 2026); state presets reflect 10 state revenue schedules.</li>
            <li>Historical backtesting replays NYU Stern / Aswath Damodaran US annual S&amp;P 500 and 10-Year Treasury returns (1928-2025).</li>
            <li>Monte Carlo executes seeded PCG64 stochastic trajectories across P5..P95 quantiles.</li>
            <li>Currency preferences alter formatting only; tax calculations remain US dollar statutory rules.</li>
          </ul>
          <div {...sx("", appStyles.modalActions)}>
            <button type="button" data-testid="app.assumptions_close" onClick={(): void => setAssumptionsOpen(false)} {...sx("", appStyles.primaryBtn)}>
              Close
            </button>
          </div>
        </MaskRevealDialog>

        <MaskRevealDialog open={displayModalOpen} title="Display Currency & Format" onClose={(): void => setDisplayModalOpen(false)}>
          <div {...sx("", appStyles.controlRow)}>
            <label {...sx("", appStyles.inlineField)} htmlFor="display.symbol_input">
              <span>Symbol</span>
              <input
                id="display.symbol_input"
                data-testid="display.symbol_input"
                type="text"
                maxLength={4}
                value={draftSymbol}
                onChange={(ev: React.ChangeEvent<HTMLInputElement>): void => setDraftSymbol(ev.target.value)}
                {...sx("", appStyles.textInput)}
              />
            </label>
            <label {...sx("", appStyles.inlineField)} htmlFor="display.locale_select">
              <span>Locale</span>
              <select
                id="display.locale_select"
                data-testid="display.locale_select"
                value={draftLocale}
                onChange={(ev: React.ChangeEvent<HTMLSelectElement>): void => setDraftLocale(ev.target.value)}
                {...sx("", appStyles.selectInput)}
              >
                <option value="en-US">English (US) 1,234.56</option>
                <option value="en-GB">English (UK) 1,234.56</option>
                <option value="de-DE">German (DE) 1.234,56</option>
                <option value="fr-FR">French (FR) 1 234,56</option>
                <option value="ja-JP">Japanese (JP) 1,234.56</option>
              </select>
            </label>
          </div>
          <div {...sx("", appStyles.modalActions)}>
            <button type="button" data-testid="display.cancel_btn" onClick={(): void => setDisplayModalOpen(false)} {...sx("", appStyles.secondaryBtn)}>
              Cancel
            </button>
            <button
              type="button"
              data-testid="display.save_btn"
              onClick={(): void => {
                const next = { symbol: draftSymbol || "$", locale: draftLocale || "en-US" };
                setDisplayPrefs(next);
                window.localStorage.setItem(DISPLAY_KEY, JSON.stringify(next));
                setDisplayModalOpen(false);
              }}
              {...sx("", appStyles.primaryBtn)}
            >
              Save Format
            </button>
          </div>
        </MaskRevealDialog>
      </AppShell>
    </RubberBandScroll>
  );
}
