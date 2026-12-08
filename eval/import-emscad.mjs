// Converts EMSCAD (Employment Scam Aegean Dataset: 17,880 real job ads, 866 fake; University of the Aegean, 2014)
// into the trainer's JSONL: eval/train.jsonl (70%) and eval/test.jsonl (30%), split per class, duplicates removed.
//
//   node eval/import-emscad.mjs path/to/fake_job_postings.csv
//
// Source: Vidros et al., "Automatic Detection of Online Recruitment Frauds", Future Internet 9(1):6, 2017.
// Copy used: https://www.kaggle.com/datasets/shivamb/real-or-fake-fake-jobposting-prediction (labelled CC0 by its uploader).
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const csvPath = process.argv[2];
if (!csvPath) throw new Error("usage: node eval/import-emscad.mjs fake_job_postings.csv");

/** RFC 4180 parser: quoted fields may contain commas, quotes ("") and newlines. */
function parseCsv(s) {
  const rows = [];
  let row = [], field = "", q = false;
  for (let i = 0; i < s.length; i++) {
    const c = s[i];
    if (q) {
      if (c === '"' && s[i + 1] === '"') { field += '"'; i++; }
      else if (c === '"') q = false;
      else field += c;
    } else if (c === '"') q = true;
    else if (c === ",") { row.push(field); field = ""; }
    else if (c === "\n" || c === "\r") {
      if (c === "\r" && s[i + 1] === "\n") i++;
      row.push(field); rows.push(row); row = []; field = "";
    } else field += c;
  }
  if (field || row.length) { row.push(field); rows.push(row); }
  return rows;
}

const [head, ...body] = parseCsv(readFileSync(csvPath, "utf8")).filter((r) => r.length > 1);
const col = Object.fromEntries(head.map((h, i) => [h, i]));
const TEXT = ["title", "location", "salary_range", "company_profile", "description", "requirements", "benefits"];

// Same post despite different spacing or capitals (matches the trainer's leakage check).
const fp = (t) => t.split(/\s+/).filter(Boolean).join(" ").toLowerCase();
const byText = new Map();
for (const r of body) {
  const text = TEXT.map((k) => r[col[k]].trim()).filter(Boolean).join("\n");
  const label = r[col.fraudulent] === "1" ? "risky" : "safe";
  const key = fp(text);
  const seen = byText.get(key);
  byText.set(key, seen && seen.label !== label ? { conflict: true } : { text, label, source: `emscad#${r[col.job_id]}` });
}
const rows = [...byText.values()].filter((r) => !r.conflict);

// Seeded shuffle so the split is reproducible.
let seed = 20141;
const rand = () => ((seed = (seed * 1103515245 + 12345) % 2147483648) / 2147483648);
const train = [], test = [];
for (const label of ["risky", "safe"]) {
  const group = rows.filter((r) => r.label === label);
  for (let i = group.length - 1; i > 0; i--) {
    const j = Math.floor(rand() * (i + 1));
    [group[i], group[j]] = [group[j], group[i]];
  }
  const cut = Math.round(group.length * 0.7);
  train.push(...group.slice(0, cut));
  test.push(...group.slice(cut));
}

const here = dirname(fileURLToPath(import.meta.url));
const out = (rs) => rs.map((r) => JSON.stringify(r)).join("\n") + "\n";
writeFileSync(join(here, "train.jsonl"), out(train));
writeFileSync(join(here, "test.jsonl"), out(test));
// US job-board ads from 2012–14: the bias (base rate differs) and the Philippine/OFW-specific signs can't be
// learned from them, so those keep their DMW-based priors. Only the general scam signs are learned.
writeFileSync(join(here, "meta.json"), JSON.stringify({
  dataset: "EMSCAD: real job ads from a US job board, 2012–2014 (University of the Aegean)",
  url: "https://www.kaggle.com/datasets/shivamb/real-or-fake-fake-jobposting-prediction",
  freeze: ["bias", "tourist_visa", "bypass", "destination", "passport_hold", "backdoor_route", "secrecy",
    "passport_send", "off_platform", "no_license", "fees", "conflict_zone", "no_agency", "impersonation"],
}, null, 2) + "\n");
const count = (rs, l) => rs.filter((r) => r.label === l).length;
console.log(`${body.length} ads read, ${body.length - rows.length} duplicates/conflicts dropped`);
console.log(`train: ${train.length} (${count(train, "risky")} risky)  test: ${test.length} (${count(test, "risky")} risky)`);
