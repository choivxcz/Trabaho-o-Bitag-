//! Measures the checker against real, labeled job posts and writes the results the website shows.
//!
//! Run from engine/:  cargo run --example evaluate [input.jsonl] [output.json] [dataset name]
//! Defaults:          ../eval/test.jsonl  ->  ../web/src/eval/results.json, dataset name from ../eval/meta.json
//!
//! Input: one JSON object per line:
//!   {"text": "<the whole post>", "label": "risky" | "safe", "source": "<where you found it>"}
//!
//! For the numbers to mean anything:
//! - Use real posts only (DMW/DFA/1343 advisories, reported scams, real agency job orders). Never invented ones.
//! - Remove names, phone numbers and photos of private people before saving a post.
//! - Never train on (or tune weights while looking at) these posts. Training uses ../eval/train.jsonl,
//!   and the trainer refuses to run if the two files share a post.

use serde::Deserialize;
use std::{env, fs, path::Path, time::SystemTime};

/// A post counts as "flagged" at this score or higher (the High and Severe levels).
const THRESHOLD: u8 = 50;

#[derive(Deserialize)]
struct Row {
    text: String,
    label: String,
}

/// 95% Wilson score interval for k successes out of n.
fn wilson(k: u32, n: u32) -> [f64; 2] {
    if n == 0 {
        return [0.0, 0.0];
    }
    let (z, n, p) = (1.96_f64, n as f64, k as f64 / n as f64);
    let centre = p + z * z / (2.0 * n);
    let margin = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt();
    let d = 1.0 + z * z / n;
    [(centre - margin) / d, (centre + margin) / d]
}

fn ratio(k: u32, n: u32) -> f64 {
    if n == 0 { 0.0 } else { k as f64 / n as f64 }
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let args: Vec<String> = env::args().skip(1).collect();
    let input = args.first().map(Into::into).unwrap_or_else(|| root.join("eval/test.jsonl"));
    let output = args.get(1).map(Into::into).unwrap_or_else(|| root.join("web/src/eval/results.json"));

    let data = fs::read_to_string(&input).unwrap_or_else(|e| panic!("can't read {}: {e}", input.display()));
    let (mut tp, mut fp, mut fn_, mut tn) = (0u32, 0u32, 0u32, 0u32);
    let lines: Vec<(usize, &str)> = data.lines().enumerate().filter(|(_, l)| !l.trim().is_empty()).collect();
    // Small, hand-collected sets are worth reading case by case.
    let show_cases = lines.len() <= 200;
    for (i, line) in lines {
        let row: Row = serde_json::from_str(line).unwrap_or_else(|e| panic!("line {}: {e}", i + 1));
        let risky = match row.label.as_str() {
            "risky" => true,
            "safe" => false,
            other => panic!("line {}: label must be \"risky\" or \"safe\", got {other:?}", i + 1),
        };
        let report = engine::analyze(&row.text);
        let flagged = report.score >= THRESHOLD;
        if show_cases && risky != flagged {
            let ids: Vec<&str> = report.findings.iter().map(|f| f.id).collect();
            let start: String = row.text.chars().take(70).collect();
            println!("{} {:>2} [{}] {start}…", if risky { "missed" } else { "false alarm" }, report.score, ids.join(", "));
        }
        match (risky, flagged) {
            (true, true) => tp += 1,
            (false, true) => fp += 1,
            (true, false) => fn_ += 1,
            (false, false) => tn += 1,
        }
    }

    let meta: serde_json::Value = fs::read_to_string(root.join("eval/meta.json"))
        .map(|s| serde_json::from_str(&s).expect("eval/meta.json is not valid JSON"))
        .unwrap_or_default();
    let n = tp + fp + fn_ + tn;
    assert!(tp + fn_ > 0 && fp + tn > 0, "need at least one risky and one safe post to measure anything");
    let (precision, recall) = (ratio(tp, tp + fp), ratio(tp, tp + fn_));
    let results = serde_json::json!({
        "n": n,
        "risky": tp + fn_,
        "dataset": args.get(2).map_or(meta["dataset"].clone(), |d| serde_json::Value::from(d.as_str())),
        "threshold": THRESHOLD,
        "tp": tp, "fp": fp, "fn": fn_, "tn": tn,
        "precision": precision,
        "precision_ci": wilson(tp, tp + fp),
        "recall": recall,
        "recall_ci": wilson(tp, tp + fn_),
        "specificity": ratio(tn, tn + fp),
        "accuracy": ratio(tp + tn, n),
        "f1": if precision + recall > 0.0 { 2.0 * precision * recall / (precision + recall) } else { 0.0 },
        "measured_at": SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs(),
    });

    if let Some(dir) = output.parent() {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(&output, serde_json::to_string_pretty(&results).unwrap()).unwrap();
    println!("{n} posts  ->  TP {tp}  FP {fp}  FN {fn_}  TN {tn}");
    println!("recall {:.1}%  precision {:.1}%  ->  {}", recall * 100.0, precision * 100.0, output.display());
}
