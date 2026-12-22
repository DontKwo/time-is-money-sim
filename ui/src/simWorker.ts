import initWasm, {
  backtest_json,
  compare_json,
  crisis_json,
  list_presets_json,
  monte_carlo_json,
  parse_yaml_to_json,
  scenario_json_to_yaml,
  sensitivity_json,
  simulate_json,
  validate_yaml_json,
} from "@lifesim-wasm/lifesim_wasm.js";
import wasmAssetUrl from "@lifesim-wasm/lifesim_wasm_bg.wasm?url";

let readyPromise: Promise<void> | null = null;

function decodeDataUrl(dataUrl: string): Uint8Array {
  const commaIdx = dataUrl.indexOf(",");
  const b64 = commaIdx >= 0 ? dataUrl.slice(commaIdx + 1) : dataUrl;
  const raw = atob(b64);
  const out = new Uint8Array(raw.length);
  for (let i = 0; i < raw.length; i += 1) {
    out[i] = raw.charCodeAt(i);
  }
  return out;
}

async function ensureReady(): Promise<void> {
  if (!readyPromise) {
    readyPromise = (async (): Promise<void> => {
      if (wasmAssetUrl.startsWith("data:")) {
        const bytes = decodeDataUrl(wasmAssetUrl);
        await initWasm({ module_or_path: bytes });
      } else {
        await initWasm({ module_or_path: wasmAssetUrl });
      }
    })();
  }
  await readyPromise;
}

export interface WorkerRequest {
  id: number;
  op: string;
  payload: string;
}

self.onmessage = async (ev: MessageEvent<WorkerRequest>): Promise<void> => {
  const { id, op, payload } = ev.data;
  try {
    await ensureReady();
    let result = "";
    switch (op) {
      case "list_presets":
        result = list_presets_json();
        break;
      case "parse_yaml":
        result = parse_yaml_to_json(payload);
        break;
      case "to_yaml":
        result = scenario_json_to_yaml(payload);
        break;
      case "validate_yaml":
        result = validate_yaml_json(payload);
        break;
      case "simulate":
        result = simulate_json(payload);
        break;
      case "monte_carlo":
        result = monte_carlo_json(payload);
        break;
      case "sensitivity":
        result = sensitivity_json(payload);
        break;
      case "backtest":
        result = backtest_json(payload);
        break;
      case "crisis":
        result = crisis_json(payload);
        break;
      case "compare":
        result = compare_json(payload);
        break;
      default:
        throw new Error(`Unknown worker op: ${op}`);
    }
    self.postMessage({ id, ok: true, data: JSON.parse(result) });
  } catch (err) {
    self.postMessage({
      id,
      ok: false,
      error: err instanceof Error ? err.message : String(err),
    });
  }
};
