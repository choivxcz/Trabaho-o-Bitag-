import wasmBase64 from "./wasm.gen";

export type Level = "low" | "caution" | "high" | "severe";
export interface Hit { start: number; end: number; text: string }
export type Strength = "strong" | "medium" | "weak";
/** `weight` and `bias` are in tenths (25 = 2.5); score = 100 / (1 + e^-(bias + Σweight)), capped at 99. */
export interface Finding { id: string; title: string; why: string; strength: Strength; weight: number; hits: Hit[] }
export interface Report { score: number; level: Level; abroad: boolean; bias: number; findings: Finding[]; licenses: string[] }

interface Exports {
  memory: WebAssembly.Memory;
  alloc(len: number): number;
  dealloc(ptr: number, len: number): void;
  analyze(ptr: number, len: number): bigint;
}

let engine: Promise<Exports> | null = null;

function load(): Promise<Exports> {
  engine ??= WebAssembly.instantiate(Uint8Array.from(atob(wasmBase64), (c) => c.charCodeAt(0))).then(
    ({ instance }) => instance.exports as unknown as Exports,
  );
  return engine;
}

/** Runs entirely in this tab. The text is never sent, stored or logged. */
export async function analyze(text: string): Promise<Report> {
  const e = await load();
  const input = new TextEncoder().encode(text);
  const ptr = e.alloc(input.length);
  new Uint8Array(e.memory.buffer, ptr, input.length).set(input);
  const packed = e.analyze(ptr, input.length);
  const outPtr = Number(packed >> 32n);
  const outLen = Number(packed & 0xffffffffn);
  const json = new TextDecoder().decode(new Uint8Array(e.memory.buffer, outPtr, outLen));
  e.dealloc(ptr, input.length);
  e.dealloc(outPtr, outLen);
  return JSON.parse(json) as Report;
}
