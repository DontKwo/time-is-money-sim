import type {
  BacktestResponse,
  CompareResponse,
  CrisisResponse,
  MonteCarloResponse,
  PresetsCatalog,
  ScenarioModel,
  SensitivityResponse,
  SimResponse,
} from "./types";

declare global {
  interface Window {
    __TAURI_INTERNALS__?: {
      invoke?: (cmd: string, args?: Record<string, unknown>) => Promise<unknown>;
    };
  }
}

interface PendingJob {
  resolve: (data: unknown) => void;
  reject: (err: Error) => void;
}

class EngineClient {
  private worker: Worker | null = null;
  private nextId = 1;
  private pending = new Map<number, PendingJob>();

  public isTauriDesktop(): boolean {
    return typeof window !== "undefined" && Boolean(window.__TAURI_INTERNALS__?.invoke);
  }

  private getWorker(): Worker {
    if (!this.worker) {
      this.worker = new Worker(new URL("./simWorker.ts", import.meta.url), { type: "module" });
      this.worker.onmessage = (ev: MessageEvent<{ id: number; ok: boolean; data?: unknown; error?: string }>): void => {
        const entry = this.pending.get(ev.data.id);
        if (!entry) {
          return;
        }
        this.pending.delete(ev.data.id);
        if (ev.data.ok) {
          entry.resolve(ev.data.data);
        } else {
          entry.reject(new Error(ev.data.error || "Simulation error"));
        }
      };
      this.worker.onerror = (ev: ErrorEvent): void => {
        for (const [id, entry] of this.pending.entries()) {
          entry.reject(new Error(ev.message || "Worker execution error"));
          this.pending.delete(id);
        }
        this.worker?.terminate();
        this.worker = null;
      };
    }
    return this.worker;
  }

  public cancelWorkerJobs(): void {
    if (this.worker) {
      this.worker.terminate();
      this.worker = null;
    }
    for (const [id, entry] of this.pending.entries()) {
      entry.reject(new Error("Simulation cancelled."));
      this.pending.delete(id);
    }
  }

  private runOp<T>(op: string, payloadObj: unknown): Promise<T> {
    const payload = typeof payloadObj === "string" ? payloadObj : JSON.stringify(payloadObj);
    if (this.isTauriDesktop() && window.__TAURI_INTERNALS__?.invoke) {
      return window.__TAURI_INTERNALS__.invoke("engine_dispatch", { op, payload }).then((resJson) => JSON.parse(String(resJson)) as T);
    }
    if (typeof window !== "undefined" && window.location.protocol === "http:" && window.location.hostname === "127.0.0.1" && window.location.port !== "5173" && window.location.port !== "4173") {
      return fetch(`/api/dispatch?op=${encodeURIComponent(op)}`, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: payload,
        signal: AbortSignal.timeout(30000),
      }).then(async (resp) => {
        const parsed = (await resp.json()) as { error?: string } & T;
        if (!resp.ok) {
          throw new Error(parsed.error || `Request failed (${resp.status})`);
        }
        return parsed;
      });
    }
    return new Promise<T>((resolve, reject): void => {
      const id = this.nextId;
      this.nextId += 1;
      this.pending.set(id, {
        resolve: resolve as (data: unknown) => void,
        reject,
      });
      this.getWorker().postMessage({ id, op, payload });
    });
  }

  public listPresets(): Promise<PresetsCatalog> {
    return this.runOp<PresetsCatalog>("list_presets", "");
  }

  public parseYaml(yamlText: string): Promise<ScenarioModel> {
    return this.runOp<ScenarioModel>("parse_yaml", yamlText);
  }

  public toYaml(scenario: ScenarioModel): Promise<string> {
    return this.runOp<string>("to_yaml", scenario);
  }

  public validateYaml(yamlText: string): Promise<{ ok: boolean; errors: string[] }> {
    return this.runOp<{ ok: boolean; errors: string[] }>("validate_yaml", yamlText);
  }

  public simulate(req: {
    scenarioName?: string;
    scenarioJson?: ScenarioModel;
    days?: number;
    realDollars: boolean;
    dark: boolean;
  }): Promise<SimResponse> {
    return this.runOp<SimResponse>("simulate", req);
  }

  public monteCarlo(req: {
    scenarioName?: string;
    scenarioJson?: ScenarioModel;
    days?: number;
    numRuns: number;
    realDollars: boolean;
    dark: boolean;
  }): Promise<MonteCarloResponse> {
    return this.runOp<MonteCarloResponse>("monte_carlo", req);
  }

  public sensitivity(req: {
    scenarioName?: string;
    scenarioJson?: ScenarioModel;
    days?: number;
    dark: boolean;
  }): Promise<SensitivityResponse> {
    return this.runOp<SensitivityResponse>("sensitivity", req);
  }

  public backtest(req: {
    scenarioName?: string;
    scenarioJson?: ScenarioModel;
    days?: number;
    stockWeight?: number;
  }): Promise<BacktestResponse> {
    return this.runOp<BacktestResponse>("backtest", req);
  }

  public crisis(req: {
    scenarioName?: string;
    scenarioJson?: ScenarioModel;
    days?: number;
    crisisType: string;
  }): Promise<CrisisResponse> {
    return this.runOp<CrisisResponse>("crisis", req);
  }

  public compare(req: {
    scenarioNames: string[];
    customScenario?: ScenarioModel | null;
    customLabel?: string;
    realDollars: boolean;
    dark: boolean;
  }): Promise<CompareResponse> {
    return this.runOp<CompareResponse>("compare", req);
  }

  public async nativeExport(kind: "png" | "html" | "sqlite", scenario: ScenarioModel, svgText?: string): Promise<string> {
    if (this.isTauriDesktop() && window.__TAURI_INTERNALS__?.invoke) {
      return (await window.__TAURI_INTERNALS__.invoke("export_artifact", {
        kind,
        scenarioJson: JSON.stringify(scenario),
        svgText: svgText ?? "",
      })) as string;
    }
    throw new Error("Native file export requires desktop mode or browser download.");
  }

  public quitDesktop(): Promise<void> {
    if (this.isTauriDesktop() && window.__TAURI_INTERNALS__?.invoke) {
      return window.__TAURI_INTERNALS__.invoke("quit_app").then(() => undefined);
    }
    return Promise.resolve();
  }
}

export const engineClient = new EngineClient();
