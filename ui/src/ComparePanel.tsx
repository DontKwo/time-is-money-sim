import React from "react";
import { EmptyState, RubberBandScroll } from "@dontkwo/astryx-ui";
import { SvgChartPreview } from "./ChartCanvas";
import type { CompareResponse, ScenarioListItem } from "./types";
import { appStyles, sx } from "./styles";

export function ComparePanel({
  scenariosCatalog,
  selectedNames,
  includeStudio,
  compareResult,
  busy,
  onToggleName,
  onToggleIncludeStudio,
  onRunCompare,
  formatCurrency,
}: {
  scenariosCatalog: ScenarioListItem[];
  selectedNames: string[];
  includeStudio: boolean;
  compareResult: CompareResponse | null;
  busy: boolean;
  onToggleName: (name: string) => void;
  onToggleIncludeStudio: (checked: boolean) => void;
  onRunCompare: () => void;
  formatCurrency: (val: number) => string;
}): React.ReactElement {
  return (
    <div {...sx("", appStyles.stackColMd)}>
      <section {...sx("", appStyles.sectionPanel)}>
        <div {...sx("", appStyles.sectionHeader)}>
          <h2 style={{ margin: 0, fontSize: "1rem" }}>Multi-Scenario Comparison</h2>
          <button
            type="button"
            data-testid="compare.run_btn"
            disabled={busy}
            onClick={onRunCompare}
            {...sx("ui-pulse-confirm", appStyles.primaryBtn)}
          >
            {busy ? "Comparing..." : "Run Comparison"}
          </button>
        </div>

        <div {...sx("", appStyles.controlRow)}>
          {scenariosCatalog.map((item) => (
            <label key={item.name} {...sx("", appStyles.checkLabel)}>
              <input
                type="checkbox"
                data-testid="compare.scenario_checkbox"
                checked={selectedNames.includes(item.name)}
                onChange={(): void => onToggleName(item.name)}
              />
              <span>{item.title}</span>
            </label>
          ))}
        </div>

        <label {...sx("", appStyles.checkLabel)} htmlFor="compare.include_studio_toggle">
          <input
            id="compare.include_studio_toggle"
            data-testid="compare.include_studio_toggle"
            type="checkbox"
            checked={includeStudio}
            onChange={(ev: React.ChangeEvent<HTMLInputElement>): void => onToggleIncludeStudio(ev.target.checked)}
          />
          <span>Include current Scenario Studio configuration</span>
        </label>
      </section>

      <section {...sx("", appStyles.chartSurface)}>
        {compareResult?.svg ? (
          <SvgChartPreview svgMarkup={compareResult.svg} altLabel="Scenario comparison chart" />
        ) : (
          <EmptyState
            title="No comparison computed yet"
            hint="Select two or more scenarios and click Run Comparison to overlay trajectories."
          />
        )}
      </section>

      {compareResult ? (
        <section {...sx("", appStyles.sectionPanel)}>
          <h2 style={{ margin: 0, fontSize: "1rem" }}>Comparison Summary</h2>
          <RubberBandScroll className={sx("", appStyles.scrollTable).className}>
            <table {...sx("", appStyles.table)}>
              <thead>
                <tr>
                  <th {...sx("", appStyles.th)}>Scenario</th>
                  <th {...sx("", appStyles.th)}>Ending Net Worth</th>
                  <th {...sx("", appStyles.th)}>Delta vs Baseline</th>
                  <th {...sx("", appStyles.th)}>Lowest Checking</th>
                  <th {...sx("", appStyles.th)}>FI / Coast Reached</th>
                </tr>
              </thead>
              <tbody>
                {compareResult.result.table.map((row) => (
                  <tr key={row.scenario}>
                    <td {...sx("", appStyles.td)}>{row.scenario}</td>
                    <td {...sx("", appStyles.td)}>{formatCurrency(row.ending_net_worth)}</td>
                    <td {...sx("", appStyles.td)}>{formatCurrency(row.delta_vs_baseline)}</td>
                    <td {...sx("", appStyles.td)}>{formatCurrency(row.lowest_checking)}</td>
                    <td {...sx("", appStyles.td)}>{row.fi_date}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </RubberBandScroll>
        </section>
      ) : null}
    </div>
  );
}
