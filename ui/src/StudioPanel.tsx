import React, { useState } from "react";
import { ConfirmDialog, RubberBandScroll, StyledFilePicker, WheelSafeNumberInput } from "@dontkwo/astryx-ui";
import type { ScenarioListItem, ScenarioModel, SavedScenarioEntry, StatePresetMeta } from "./types";
import { appStyles, sx } from "./styles";

export function StudioPanel({
  scenario,
  scenariosCatalog,
  selectedPresetName,
  statePresets,
  savedLibrary,
  canUndo,
  onChangeScenario,
  onLoadPreset,
  onImportYaml,
  onExportYaml,
  onSaveToLibrary,
  onLoadFromLibrary,
  onDeleteFromLibrary,
  onResetStudio,
  onUndo,
  onSimulateStudio,
  busy,
}: {
  scenario: ScenarioModel | null;
  scenariosCatalog: ScenarioListItem[];
  selectedPresetName: string;
  statePresets: StatePresetMeta[];
  savedLibrary: SavedScenarioEntry[];
  canUndo: boolean;
  onChangeScenario: (next: ScenarioModel) => void;
  onLoadPreset: (name: string) => void;
  onImportYaml: (file: File) => void;
  onExportYaml: () => void;
  onSaveToLibrary: (name: string) => void;
  onLoadFromLibrary: (entry: SavedScenarioEntry) => void;
  onDeleteFromLibrary: (id: string) => void;
  onResetStudio: () => void;
  onUndo: () => void;
  onSimulateStudio: () => void;
  busy: boolean;
}): React.ReactElement {
  const [libraryName, setLibraryName] = useState<string>("");
  const [confirmLoadOpen, setConfirmLoadOpen] = useState<boolean>(false);
  const [pickedFileName, setPickedFileName] = useState<string>("");

  if (!scenario) {
    return (
      <section {...sx("", appStyles.sectionPanel)}>
        <p style={{ margin: 0 }}>Loading Scenario Studio configuration...</p>
      </section>
    );
  }

  const taxes = scenario.taxes ?? {
    enabled: false,
    filing_status: "single" as const,
    tax_year: 2026,
    state: "",
  };
  const ss = scenario.social_security ?? {
    enabled: false,
    start_date: "2050-01-01",
    monthly_benefit: 2500,
  };

  return (
    <div {...sx("", appStyles.stackColMd)}>
      <section {...sx("", appStyles.sectionPanel)}>
        <div {...sx("", appStyles.controlsBar)}>
          <div {...sx("", appStyles.controlRow)}>
            <label {...sx("", appStyles.inlineField)} htmlFor="studio.start_input">
              <span>Start</span>
              <input
                id="studio.start_input"
                data-testid="studio.start_input"
                type="date"
                value={scenario.start}
                onChange={(ev: React.ChangeEvent<HTMLInputElement>): void =>
                  onChangeScenario({ ...scenario, start: ev.target.value })
                }
                {...sx("", appStyles.textInput)}
              />
            </label>
            <label {...sx("", appStyles.inlineField)} htmlFor="studio.days_input">
              <span>Days</span>
              <WheelSafeNumberInput
                id="studio.days_input"
                testId="studio.days_input"
                ariaLabel="Horizon Days"
                min={1}
                max={36500}
                value={scenario.days}
                onChange={(days: number): void => onChangeScenario({ ...scenario, days: Math.max(1, Math.round(days)) })}
              />
            </label>
            <label {...sx("", appStyles.inlineField)} htmlFor="studio.seed_input">
              <span>Seed</span>
              <WheelSafeNumberInput
                id="studio.seed_input"
                testId="studio.seed_input"
                ariaLabel="Random Seed"
                min={0}
                value={scenario.seed ?? 42}
                onChange={(seed: number): void => onChangeScenario({ ...scenario, seed: Math.max(0, Math.round(seed)) })}
              />
            </label>
          </div>
          <div {...sx("", appStyles.controlRow)}>
            <button
              type="button"
              data-testid="studio.load_preset_btn"
              onClick={(): void => setConfirmLoadOpen(true)}
              {...sx("", appStyles.secondaryBtn)}
            >
              Load Preset ({scenariosCatalog.find((s) => s.name === selectedPresetName)?.title ?? "Preset"})
            </button>
            <StyledFilePicker
              label="Import YAML"
              accept=".yaml,.yml"
              fileName={pickedFileName ? `Imported: ${pickedFileName}` : undefined}
              onSelectFile={(file: File): void => {
                setPickedFileName(file.name);
                onImportYaml(file);
              }}
            />
            <button
              type="button"
              data-testid="studio.download_yaml_btn"
              onClick={onExportYaml}
              {...sx("", appStyles.secondaryBtn)}
            >
              Download YAML
            </button>
            <button
              type="button"
              data-testid="studio.undo"
              disabled={!canUndo}
              onClick={onUndo}
              {...sx("", appStyles.secondaryBtn)}
            >
              Undo
            </button>
            <button
              type="button"
              data-testid="studio.start_fresh"
              onClick={onResetStudio}
              {...sx("", appStyles.secondaryBtn)}
            >
              Reset
            </button>
            <button
              type="button"
              data-testid="studio.run_custom_btn"
              disabled={busy}
              onClick={onSimulateStudio}
              {...sx("ui-pulse-confirm", appStyles.primaryBtn)}
            >
              {busy ? "Running..." : "Simulate Studio Scenario"}
            </button>
          </div>
        </div>

        <div {...sx("", appStyles.sectionHeader)}>
          <h2 style={{ margin: 0, fontSize: "1rem" }}>Saved Local Scenarios</h2>
          <div {...sx("", appStyles.controlRow)}>
            <input
              id="studio.library_name_input"
              data-testid="studio.library_name_input"
              type="text"
              placeholder="My FIRE Plan"
              aria-label="Scenario name to save"
              value={libraryName}
              onChange={(ev: React.ChangeEvent<HTMLInputElement>): void => setLibraryName(ev.target.value)}
              {...sx("", appStyles.textInput)}
            />
            <button
              type="button"
              data-testid="studio.save_library_btn"
              onClick={(): void => {
                const title = libraryName.trim() || `Plan ${savedLibrary.length + 1}`;
                onSaveToLibrary(title);
                setLibraryName("");
              }}
              {...sx("", appStyles.secondaryBtn)}
            >
              Save Scenario
            </button>
          </div>
        </div>

        {savedLibrary.length === 0 ? (
          <p style={{ margin: 0, fontSize: "0.85rem", opacity: 0.7 }}>
            No locally saved scenarios yet. Save any custom configuration above.
          </p>
        ) : (
          <div data-testid="studio.library_host" {...sx("", appStyles.controlRow)}>
            {savedLibrary.map((entry) => (
              <div key={entry.id} {...sx("", appStyles.inlineRowXs)}>
                <button
                  type="button"
                  data-testid="studio.library_load_btn"
                  onClick={(): void => onLoadFromLibrary(entry)}
                  {...sx("", appStyles.secondaryBtn)}
                >
                  {entry.name}
                </button>
                <button
                  type="button"
                  data-testid="studio.library_delete_btn"
                  aria-label={`Delete ${entry.name}`}
                  onClick={(): void => onDeleteFromLibrary(entry.id)}
                  {...sx("", appStyles.secondaryBtn)}
                >
                  ×
                </button>
              </div>
            ))}
          </div>
        )}
      </section>

      <section {...sx("", appStyles.sectionPanel)}>
        <h2 style={{ margin: 0, fontSize: "1rem" }}>Taxes, Social Security &amp; RMD</h2>
        <div {...sx("", appStyles.controlRow)}>
          <label {...sx("", appStyles.checkLabel)} htmlFor="studio.tax_enabled_toggle">
            <input
              id="studio.tax_enabled_toggle"
              data-testid="studio.tax_enabled_toggle"
              type="checkbox"
              checked={taxes.enabled}
              onChange={(ev: React.ChangeEvent<HTMLInputElement>): void =>
                onChangeScenario({ ...scenario, taxes: { ...taxes, enabled: ev.target.checked } })
              }
            />
            <span>Enable Taxes</span>
          </label>
          <label {...sx("", appStyles.inlineField)} htmlFor="studio.tax_year_select">
            <span>Tax Year</span>
            <select
              id="studio.tax_year_select"
              data-testid="studio.tax_year_select"
              value={String(taxes.tax_year)}
              onChange={(ev: React.ChangeEvent<HTMLSelectElement>): void =>
                onChangeScenario({ ...scenario, taxes: { ...taxes, tax_year: Number(ev.target.value) } })
              }
              {...sx("", appStyles.selectInput)}
            >
              <option value="2026">2026</option>
              <option value="2025">2025</option>
            </select>
          </label>
          <label {...sx("", appStyles.inlineField)} htmlFor="studio.filing_status_select">
            <span>Filing Status</span>
            <select
              id="studio.filing_status_select"
              data-testid="studio.filing_status_select"
              value={taxes.filing_status}
              onChange={(ev: React.ChangeEvent<HTMLSelectElement>): void =>
                onChangeScenario({
                  ...scenario,
                  taxes: {
                    ...taxes,
                    filing_status: ev.target.value as "single" | "married_joint" | "married_separate" | "head_of_household",
                  },
                })
              }
              {...sx("", appStyles.selectInput)}
            >
              <option value="single">Single</option>
              <option value="married_joint">Married Filing Jointly</option>
              <option value="married_separate">Married Filing Separately</option>
              <option value="head_of_household">Head of Household</option>
            </select>
          </label>
          <label {...sx("", appStyles.inlineField)} htmlFor="studio.state_tax_select">
            <span>State</span>
            <select
              id="studio.state_tax_select"
              data-testid="studio.state_tax_select"
              value={taxes.state ?? ""}
              onChange={(ev: React.ChangeEvent<HTMLSelectElement>): void =>
                onChangeScenario({ ...scenario, taxes: { ...taxes, state: ev.target.value || null } })
              }
              {...sx("", appStyles.selectInput)}
            >
              <option value="">None / Custom</option>
              {statePresets.map((sp) => (
                <option key={sp.code} value={sp.code}>
                  {sp.code} ({sp.name})
                </option>
              ))}
            </select>
          </label>
          <label {...sx("", appStyles.checkLabel)} htmlFor="studio.ss_enabled_toggle">
            <input
              id="studio.ss_enabled_toggle"
              data-testid="studio.ss_enabled_toggle"
              type="checkbox"
              checked={ss.enabled}
              onChange={(ev: React.ChangeEvent<HTMLInputElement>): void =>
                onChangeScenario({ ...scenario, social_security: { ...ss, enabled: ev.target.checked } })
              }
            />
            <span>Social Security</span>
          </label>
          <label {...sx("", appStyles.inlineField)} htmlFor="studio.ss_benefit_input">
            <span>SS Monthly ($)</span>
            <WheelSafeNumberInput
              id="studio.ss_benefit_input"
              testId="studio.ss_benefit_input"
              ariaLabel="Monthly Social Security benefit"
              min={0}
              value={ss.monthly_benefit}
              onChange={(val: number): void =>
                onChangeScenario({ ...scenario, social_security: { ...ss, monthly_benefit: Math.max(0, val) } })
              }
            />
          </label>
          <label {...sx("", appStyles.checkLabel)} htmlFor="studio.rmd_enabled_toggle">
            <input
              id="studio.rmd_enabled_toggle"
              data-testid="studio.rmd_enabled_toggle"
              type="checkbox"
              checked={Boolean(scenario.rmd_enabled)}
              onChange={(ev: React.ChangeEvent<HTMLInputElement>): void =>
                onChangeScenario({ ...scenario, rmd_enabled: ev.target.checked })
              }
            />
            <span>Enable RMD</span>
          </label>
        </div>
      </section>

      <section {...sx("", appStyles.sectionPanel)}>
        <div {...sx("", appStyles.sectionHeader)}>
          <h2 style={{ margin: 0, fontSize: "1rem" }}>Accounts ({Object.keys(scenario.accounts).length})</h2>
          <button
            type="button"
            data-testid="studio.add_account_btn"
            onClick={(): void => {
              const name = `account_${Object.keys(scenario.accounts).length + 1}`;
              onChangeScenario({
                ...scenario,
                accounts: {
                  ...scenario.accounts,
                  [name]: { kind: "savings", balance: 5000, annual_growth_rate: 0.04 },
                },
              });
            }}
            {...sx("", appStyles.secondaryBtn)}
          >
            Add Account
          </button>
        </div>
        <RubberBandScroll className={sx("", appStyles.scrollTable).className}>
          <table {...sx("", appStyles.table)}>
            <thead>
              <tr>
                <th {...sx("", appStyles.th)}>Account</th>
                <th {...sx("", appStyles.th)}>Kind</th>
                <th {...sx("", appStyles.th)}>Balance / Principal</th>
                <th {...sx("", appStyles.th)}>Return / Growth</th>
              </tr>
            </thead>
            <tbody>
              {Object.entries(scenario.accounts).map(([accName, accCfg]) => (
                <tr key={accName}>
                  <td {...sx("", appStyles.td)}>{accName}</td>
                  <td {...sx("", appStyles.td)}>
                    <select
                      aria-label={`${accName} kind`}
                      data-testid="studio.account_kind_select"
                      value={accCfg.kind}
                      onChange={(ev: React.ChangeEvent<HTMLSelectElement>): void =>
                        onChangeScenario({
                          ...scenario,
                          accounts: {
                            ...scenario.accounts,
                            [accName]: { ...accCfg, kind: ev.target.value },
                          },
                        })
                      }
                      {...sx("", appStyles.selectInput)}
                    >
                      {["checking", "savings", "hysa", "cd", "investment", "traditional_401k", "roth_401k", "traditional_ira", "roth_ira", "hsa", "fsa", "college_529", "credit_card", "loan", "mortgage", "student_loan", "auto_loan"].map((k) => (
                        <option key={k} value={k}>
                          {k}
                        </option>
                      ))}
                    </select>
                  </td>
                  <td {...sx("", appStyles.td)}>
                    <WheelSafeNumberInput
                      ariaLabel={`${accName} balance`}
                      value={Number(accCfg.principal ?? accCfg.balance ?? 0)}
                      onChange={(val: number): void => {
                        const updated = { ...accCfg };
                        if (updated.principal !== undefined && updated.principal !== null) {
                          updated.principal = val;
                        } else {
                          updated.balance = val;
                        }
                        onChangeScenario({
                          ...scenario,
                          accounts: { ...scenario.accounts, [accName]: updated },
                        });
                      }}
                    />
                  </td>
                  <td {...sx("", appStyles.td)}>
                    <WheelSafeNumberInput
                      ariaLabel={`${accName} rate`}
                      step="0.005"
                      value={Number(accCfg.expected_return ?? accCfg.annual_growth_rate ?? accCfg.apr ?? 0)}
                      onChange={(val: number): void => {
                        const updated = { ...accCfg };
                        if (updated.expected_return !== undefined && updated.expected_return !== null) {
                          updated.expected_return = val;
                        } else if (["credit_card", "loan", "mortgage", "student_loan", "auto_loan"].includes(updated.kind)) {
                          updated.apr = val;
                        } else {
                          updated.annual_growth_rate = val;
                        }
                        onChangeScenario({
                          ...scenario,
                          accounts: { ...scenario.accounts, [accName]: updated },
                        });
                      }}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </RubberBandScroll>
      </section>

      <section {...sx("", appStyles.sectionPanel)}>
        <div {...sx("", appStyles.sectionHeader)}>
          <h2 style={{ margin: 0, fontSize: "1rem" }}>
            Paychecks ({scenario.paychecks.length}) &amp; Flows ({scenario.flows.length})
          </h2>
          <div {...sx("", appStyles.controlRow)}>
            <button
              type="button"
              data-testid="studio.add_paycheck_btn"
              onClick={(): void => {
                onChangeScenario({
                  ...scenario,
                  paychecks: [
                    ...scenario.paychecks,
                    {
                      name: `Paycheck ${scenario.paychecks.length + 1}`,
                      enabled: true,
                      annual_salary: 85000,
                      schedule: { biweekly: "fri" },
                    },
                  ],
                });
              }}
              {...sx("", appStyles.secondaryBtn)}
            >
              Add Paycheck
            </button>
            <button
              type="button"
              data-testid="studio.add_flow_btn"
              onClick={(): void => {
                const defaultAcc = Object.keys(scenario.accounts)[0] ?? "checking";
                onChangeScenario({
                  ...scenario,
                  flows: [
                    ...scenario.flows,
                    {
                      name: `Monthly Flow ${scenario.flows.length + 1}`,
                      type: "expense",
                      enabled: true,
                      from: defaultAcc,
                      schedule: { monthly: 1 },
                      amount: { fixed: 250 },
                    },
                  ],
                });
              }}
              {...sx("", appStyles.secondaryBtn)}
            >
              Add Flow
            </button>
            <button
              type="button"
              data-testid="studio.add_event_btn"
              onClick={(): void => {
                const defaultAcc = Object.keys(scenario.accounts)[0] ?? "checking";
                onChangeScenario({
                  ...scenario,
                  events: [
                    ...scenario.events,
                    {
                      name: `Event ${scenario.events.length + 1}`,
                      enabled: true,
                      date: scenario.start,
                      one_time_flow: { name: "Bonus Windfall", type: "income", to_account: defaultAcc, amount: { fixed: 1000 } },
                    },
                  ],
                });
              }}
              {...sx("", appStyles.secondaryBtn)}
            >
              Add Event
            </button>
            <button
              type="button"
              data-testid="studio.add_policy_btn"
              onClick={(): void => {
                const accKeys = Object.keys(scenario.accounts);
                const toAcc = accKeys[0] ?? "checking";
                const fromAccs = accKeys.slice(1, 2);
                onChangeScenario({
                  ...scenario,
                  policies: [
                    ...scenario.policies,
                    {
                      name: `Policy ${scenario.policies.length + 1}`,
                      kind: "shortfall_cover",
                      enabled: true,
                      priority: 10,
                      to_account: toAcc,
                      from_accounts: fromAccs,
                    },
                  ],
                });
              }}
              {...sx("", appStyles.secondaryBtn)}
            >
              Add Policy
            </button>
          </div>
        </div>
        <RubberBandScroll className={sx("", appStyles.scrollTable).className}>
          <table {...sx("", appStyles.table)}>
            <thead>
              <tr>
                <th {...sx("", appStyles.th)}>Item</th>
                <th {...sx("", appStyles.th)}>Type</th>
                <th {...sx("", appStyles.th)}>Enabled</th>
                <th {...sx("", appStyles.th)}>Amount / Salary</th>
              </tr>
            </thead>
            <tbody>
              {scenario.paychecks.map((pc, idx) => (
                <tr key={`pc-${pc.name}-${idx}`}>
                  <td {...sx("", appStyles.td)}>{pc.name}</td>
                  <td {...sx("", appStyles.td)}>Paycheck</td>
                  <td {...sx("", appStyles.td)}>
                    <input
                      type="checkbox"
                      data-testid="studio.paycheck_enable_toggle"
                      aria-label={`Enable ${pc.name}`}
                      checked={pc.enabled}
                      onChange={(ev: React.ChangeEvent<HTMLInputElement>): void => {
                        const next = [...scenario.paychecks];
                        next[idx] = { ...pc, enabled: ev.target.checked };
                        onChangeScenario({ ...scenario, paychecks: next });
                      }}
                    />
                  </td>
                  <td {...sx("", appStyles.td)}>
                    <WheelSafeNumberInput
                      ariaLabel={`${pc.name} salary`}
                      value={Number(pc.annual_salary ?? 0)}
                      onChange={(val: number): void => {
                        const next = [...scenario.paychecks];
                        next[idx] = { ...pc, annual_salary: val };
                        onChangeScenario({ ...scenario, paychecks: next });
                      }}
                    />
                  </td>
                </tr>
              ))}
              {scenario.flows.map((fl, idx) => (
                <tr key={`fl-${fl.name}-${idx}`}>
                  <td {...sx("", appStyles.td)}>{fl.name}</td>
                  <td {...sx("", appStyles.td)}>{fl.type}</td>
                  <td {...sx("", appStyles.td)}>
                    <input
                      type="checkbox"
                      data-testid="studio.flow_enable_toggle"
                      aria-label={`Enable ${fl.name}`}
                      checked={fl.enabled}
                      onChange={(ev: React.ChangeEvent<HTMLInputElement>): void => {
                        const next = [...scenario.flows];
                        next[idx] = { ...fl, enabled: ev.target.checked };
                        onChangeScenario({ ...scenario, flows: next });
                      }}
                    />
                  </td>
                  <td {...sx("", appStyles.td)}>
                    <WheelSafeNumberInput
                      ariaLabel={`${fl.name} amount`}
                      value={Number(fl.amount?.fixed ?? 0)}
                      onChange={(val: number): void => {
                        const next = [...scenario.flows];
                        next[idx] = { ...fl, amount: { ...fl.amount, fixed: val } };
                        onChangeScenario({ ...scenario, flows: next });
                      }}
                    />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </RubberBandScroll>
      </section>

      <ConfirmDialog
        open={confirmLoadOpen}
        title="Replace Studio scenario"
        message="Loading the selected preset will overwrite current unsaved Studio edits."
        confirmLabel="Load Preset"
        onConfirm={(): void => {
          setConfirmLoadOpen(false);
          onLoadPreset(selectedPresetName);
        }}
        onCancel={(): void => setConfirmLoadOpen(false)}
      />
    </div>
  );
}
