// Files written by the Rust tools in engine/examples. Each exists only after its tool has run on real,
// labeled posts, so until then the page says "not trained" / "not measured", never a made-up number.

export interface Trained {
  n: number;
  risky: number;
  safe: number;
  trained_at: number;
  dataset?: string;
  url?: string;
  /** frozen = kept at its expert prior because this data can't teach it. */
  weights: { id: string; frozen?: boolean }[];
}

export interface Measured {
  n: number;
  risky?: number;
  dataset?: string;
  threshold: number;
  tp: number;
  fp: number;
  fn: number;
  tn: number;
  precision: number;
  precision_ci: [number, number];
  recall: number;
  recall_ci: [number, number];
  accuracy: number;
  measured_at: number;
}

const files = import.meta.glob<Trained | Measured>("./eval/*.json", { eager: true, import: "default" });

/** From `npm run train` (engine/examples/train.rs). */
export const trained = files["./eval/model.json"] as Trained | undefined;
/** Test on unseen Philippine cases collected after the rules were locked (`npm run eval:ph`); the page leads with it. */
const measuredPh = files["./eval/results-ph.json"] as Measured | undefined;
/** Test on the general dataset it was trained on (`npm run eval`). */
const measuredGeneral = files["./eval/results.json"] as Measured | undefined;

/** The Philippine cases the rules were written from (`npm run eval:dev`); shown only for comparison. */
export const measuredDev = files["./eval/results-dev.json"] as Measured | undefined;

export const measured = measuredPh ?? measuredGeneral;
/** The general-dataset result, when it isn't already the headline one. */
export const alsoMeasured = measuredPh ? measuredGeneral : undefined;

/** How many signs this training run actually learned (the rest kept their DMW-based weights). */
export const learnedCount = trained ? trained.weights.filter((w) => !w.frozen).length : 0;

export const longDate =(secs: number) => new Date(secs * 1000).toLocaleDateString("en-PH", { dateStyle: "long" });
