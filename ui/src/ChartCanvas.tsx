import React, { useMemo, useState } from "react";
import { EmptyState } from "@dontkwo/astryx-ui";
import type { AccountSeriesMeta, DailyRecord, GoalResult, MonteCarloResponse, SensitivityResponse } from "./types";
import { appStyles, sx } from "./styles";
import { CHART_PALETTE, GOAL_MARKER_COLOR } from "./theme";

export function SvgChartPreview({ svgMarkup, altLabel }: { svgMarkup: string; altLabel: string }): React.ReactElement {
  const dataUrl = `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svgMarkup)}`;
  return (
    <div {...sx("", appStyles.svgHost)}>
      <img src={dataUrl} alt={altLabel} {...sx("", appStyles.svgResponsive)} />
    </div>
  );
}

function compactMoney(amount: number, symbol: string): string {
  const absAmount = Math.abs(amount);
  const sign = amount < 0 ? "-" : "";
  if (absAmount >= 1_000_000) {
    return `${sign}${symbol}${(absAmount / 1_000_000).toFixed(1)}M`;
  }
  if (absAmount >= 1_000) {
    return `${sign}${symbol}${Math.round(absAmount / 1_000)}k`;
  }
  return `${sign}${symbol}${Math.round(absAmount)}`;
}

export function InteractiveBalancesChart({
  dailyRecords,
  accountMeta,
  goals,
  mode,
  hiddenKeys,
  onToggleKey,
  formatCurrency,
  symbol,
}: {
  dailyRecords: DailyRecord[];
  accountMeta: AccountSeriesMeta[];
  goals: GoalResult[];
  mode: "balances" | "networth";
  hiddenKeys: Set<string>;
  onToggleKey: (key: string) => void;
  formatCurrency: (v: number) => string;
  symbol: string;
}): React.ReactElement {
  const [hoverIdx, setHoverIdx] = useState<number | null>(null);

  const sampled = useMemo(() => {
    if (dailyRecords.length <= 220) {
      return dailyRecords;
    }
    const step = Math.max(1, Math.floor(dailyRecords.length / 220));
    const out: DailyRecord[] = [];
    for (let i = 0; i < dailyRecords.length; i += step) {
      out.push(dailyRecords[i]);
    }
    if (out[out.length - 1] !== dailyRecords[dailyRecords.length - 1]) {
      out.push(dailyRecords[dailyRecords.length - 1]);
    }
    return out;
  }, [dailyRecords]);

  const seriesList = useMemo(() => {
    if (mode === "networth") {
      return [
        { key: "total_net_worth", label: "Total Net Worth", color: CHART_PALETTE[0] },
        { key: "liquid_net_worth", label: "Liquid Net Worth", color: CHART_PALETTE[1] },
        { key: "total_assets", label: "Total Assets", color: CHART_PALETTE[2] },
      ];
    }
    return accountMeta.map((m, idx) => ({
      key: m.key,
      label: m.label,
      color: CHART_PALETTE[idx % CHART_PALETTE.length],
    }));
  }, [accountMeta, mode]);

  const visibleSeries = seriesList.filter((s) => !hiddenKeys.has(s.key));
  const activeSeries = visibleSeries.length > 0 ? visibleSeries : seriesList;

  const { lo, hi } = useMemo(() => {
    let minV = Number.POSITIVE_INFINITY;
    let maxV = Number.NEGATIVE_INFINITY;
    for (const r of sampled) {
      for (const s of activeSeries) {
        const seriesValue = Number(r[s.key] ?? 0);
        if (seriesValue < minV) minV = seriesValue;
        if (seriesValue > maxV) maxV = seriesValue;
      }
    }
    if (!Number.isFinite(minV)) {
      return { lo: 0, hi: 1 };
    }
    return { lo: minV, hi: Math.max(minV + 1, maxV) };
  }, [sampled, activeSeries]);

  if (sampled.length === 0) {
    return <EmptyState title="No simulation data" hint="Pick a scenario and click Run Simulation." />;
  }

  const w = 960;
  const h = 400;
  const padL = 72;
  const padR = 20;
  const padT = 14;
  const padB = 34;
  const plotW = w - padL - padR;
  const plotH = h - padT - padB;
  const span = Math.max(1, hi - lo);
  const denom = Math.max(1, sampled.length - 1);

  const yPos = (v: number): number => padT + (1 - (v - lo) / span) * plotH;
  const xPos = (i: number): number => padL + (i / denom) * plotW;

  const activeHoverIdx = hoverIdx !== null && hoverIdx < sampled.length ? hoverIdx : null;
  const hoveredRec = activeHoverIdx !== null ? sampled[activeHoverIdx] : null;

  return (
    <div>
      <div {...sx("", appStyles.legendRow)} role="group" aria-label="Chart Series Toggles">
        {seriesList.map((s) => {
          const isHidden = hiddenKeys.has(s.key);
          return (
            <button
              key={s.key}
              type="button"
              data-testid="charts.toggle_series"
              aria-pressed={!isHidden}
              onClick={(): void => onToggleKey(s.key)}
              {...sx("", appStyles.legendChip, isHidden && appStyles.legendChipMuted)}
            >
              <span
                aria-hidden="true"
                style={{
                  width: 9,
                  height: 9,
                  borderRadius: "50%",
                  backgroundColor: s.color,
                  display: "inline-block",
                }}
              />
              <span>{s.label}</span>
            </button>
          );
        })}
        {hoveredRec ? (
          <span style={{ marginLeft: "auto", fontSize: "0.78rem", opacity: 0.9 }}>
            <strong>{String(hoveredRec.date)}</strong>:{" "}
            {activeSeries.slice(0, 3).map((s, idx) => (
              <span key={s.key}>
                {idx > 0 ? " | " : ""}
                {s.label} {formatCurrency(Number(hoveredRec[s.key] ?? 0))}
              </span>
            ))}
          </span>
        ) : null}
      </div>

      <div {...sx("", appStyles.svgHost)}>
        <svg
          viewBox={`0 0 ${w} ${h}`}
          {...sx("", appStyles.svgResponsive)}
          role="img"
          aria-label={mode === "networth" ? "Net worth over time chart" : "Account balances over time chart"}
          onMouseLeave={(): void => setHoverIdx(null)}
          onMouseMove={(ev: React.MouseEvent<SVGSVGElement>): void => {
            const rect = ev.currentTarget.getBoundingClientRect();
            const relX = ((ev.clientX - rect.left) / rect.width) * w;
            const norm = Math.max(0, Math.min(1, (relX - padL) / plotW));
            setHoverIdx(Math.round(norm * (sampled.length - 1)));
          }}
        >
          {[0, 0.25, 0.5, 0.75, 1].map((frac) => {
            const y = padT + (1 - frac) * plotH;
            const tickDollars = lo + frac * span;
            return (
              <g key={frac}>
                <line
                  x1={padL}
                  y1={y}
                  x2={padL + plotW}
                  y2={y}
                  stroke="currentColor"
                  strokeOpacity={0.14}
                  strokeDasharray="3,3"
                />
                <text x={padL - 8} y={y + 4} textAnchor="end" fontSize="11" fill="currentColor" fillOpacity={0.65}>
                  {compactMoney(tickDollars, symbol)}
                </text>
              </g>
            );
          })}

          {mode === "networth"
            ? goals
                .filter((g) => g.achieved && g.achieved_date)
                .map((g) => {
                  const idx = sampled.findIndex((r) => String(r.date) >= String(g.achieved_date));
                  if (idx < 0) return null;
                  const gx = xPos(idx);
                  return (
                    <g key={g.name}>
                      <line
                        x1={gx}
                        y1={padT}
                        x2={gx}
                        y2={padT + plotH}
                        stroke={GOAL_MARKER_COLOR}
                        strokeDasharray="4,3"
                        strokeWidth="1.2"
                      />
                      <text x={gx + 4} y={padT + 14} fontSize="11" fill={GOAL_MARKER_COLOR}>
                        {g.name}
                      </text>
                    </g>
                  );
                })
            : null}

          {activeSeries.map((s) => {
            const pts = sampled
              .map((r, i) => `${xPos(i).toFixed(1)},${yPos(Number(r[s.key] ?? 0)).toFixed(1)}`)
              .join(" ");
            return <polyline key={s.key} fill="none" stroke={s.color} strokeWidth="2.3" points={pts} />;
          })}

          {activeHoverIdx !== null ? (
            <line
              x1={xPos(activeHoverIdx)}
              y1={padT}
              x2={xPos(activeHoverIdx)}
              y2={padT + plotH}
              stroke="currentColor"
              strokeOpacity={0.35}
              strokeWidth="1.2"
            />
          ) : null}

          <text x={padL} y={h - 10} fontSize="11" fill="currentColor" fillOpacity={0.65}>
            {String(sampled[0].date)}
          </text>
          <text x={padL + plotW} y={h - 10} textAnchor="end" fontSize="11" fill="currentColor" fillOpacity={0.65}>
            {String(sampled[sampled.length - 1].date)}
          </text>
        </svg>
      </div>
    </div>
  );
}

export function AnalyticsChartHost({
  svgMarkup,
  mcResult,
  sensResult,
  formatCurrency,
}: {
  svgMarkup: string;
  mcResult: MonteCarloResponse["result"] | null;
  sensResult: SensitivityResponse["result"] | null;
  formatCurrency: (v: number) => string;
}): React.ReactElement {
  if (!svgMarkup) {
    return (
      <EmptyState
        title="No advanced analysis loaded"
        hint="Open More options and run Monte Carlo, Sensitivity, or Backtest."
      />
    );
  }
  return (
    <div {...sx("", appStyles.stackColMd)}>
      <SvgChartPreview svgMarkup={svgMarkup} altLabel="Analytics chart" />
      {mcResult ? (
        <div {...sx("", appStyles.kpiStrip)}>
          <div {...sx("", appStyles.kpiCell)}>
            <span {...sx("", appStyles.kpiLabel)}>Trials</span>
            <span {...sx("", appStyles.kpiValue)}>{mcResult.num_runs}</span>
          </div>
          <div {...sx("", appStyles.kpiCell)}>
            <span {...sx("", appStyles.kpiLabel)}>Overdraft Risk</span>
            <span {...sx("", appStyles.kpiValue)}>{(mcResult.prob_ever_overdrawn * 100).toFixed(1)}%</span>
          </div>
          <div {...sx("", appStyles.kpiCell)}>
            <span {...sx("", appStyles.kpiLabel)}>Checking P5</span>
            <span {...sx("", appStyles.kpiValue)}>{formatCurrency(mcResult.min_checking_p5)}</span>
          </div>
        </div>
      ) : null}
      {sensResult ? (
        <p style={{ margin: 0, fontSize: "0.85rem", opacity: 0.85 }}>
          Baseline ending net worth: <strong>{formatCurrency(sensResult.baseline_ending_nw)}</strong> across{" "}
          {sensResult.table.length} sensitivity levers.
        </p>
      ) : null}
    </div>
  );
}
