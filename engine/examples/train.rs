//! Learns the checker's weights from labeled job posts (logistic regression), then writes them into the engine.
//!
//! Run from engine/:  cargo run --example train [train.jsonl] [weights.rs] [model.json]
//! Defaults:          ../eval/train.jsonl  ->  src/weights.rs  +  ../web/src/eval/model.json
//! Afterwards: measure it with `cargo run --example evaluate` (uses ../eval/test.jsonl) and rebuild the web app.
//!
//! Input: one JSON object per line, same format as the test set:
//!   {"text": "<the whole post>", "label": "risky" | "safe", "source": "<where you found it>"}
//!
//! How it learns:
//! - Each post becomes a yes/no vector of which warning signs fire (engine::signals).
//! - Weights start at the expert priors and move toward what the data shows. A penalty keeps them near the
//!   priors when data is thin (MAP logistic regression with a Gaussian prior), so a sign your data hasn't shown
//!   yet keeps its expert weight instead of dropping to zero.
//! - Weights can't go below zero: a warning sign can only raise risk. If the data says a sign means nothing,
//!   it goes to zero and stops being shown.
//! - Both classes count equally, so a pile of real job posts can't teach it to ignore traps.
//! - It refuses to train if any post is also in the test set, which would make the accuracy numbers a lie.
//! - Optional ../eval/meta.json, written with the data: {"dataset": "<name>", "url": "<link>", "freeze": ["<signal id>" | "bias"]}.
//!   Frozen weights keep their expert prior. Use it when the data comes from a different setting than the
//!   checker's (e.g. US job-board ads), so the data can't rewrite signs whose meaning doesn't carry over.

use serde::Deserialize;
use std::{collections::HashSet, env, fs, path::Path, time::SystemTime};

/// How many posts' worth of evidence each expert prior counts as.
const PRIOR_STRENGTH: f64 = 3.0;
const STEPS: usize = 20000;
const LEARNING_RATE: f64 = 0.5;
const MIN_PER_CLASS: usize = 20;

#[derive(Deserialize)]
struct Row {
    text: String,
    label: String,
}

fn read_rows(path: &Path) -> Vec<(String, bool)> {
    let data = fs::read_to_string(path).unwrap_or_else(|e| panic!("can't read {}: {e}", path.display()));
    data.lines()
        .enumerate()
        .filter(|(_, l)| !l.trim().is_empty())
        .map(|(i, line)| {
            let row: Row = serde_json::from_str(line).unwrap_or_else(|e| panic!("{} line {}: {e}", path.display(), i + 1));
            let risky = match row.label.as_str() {
                "risky" => true,
                "safe" => false,
                other => panic!("{} line {}: label must be \"risky\" or \"safe\", got {other:?}", path.display(), i + 1),
            };
            (row.text, risky)
        })
        .collect()
}

/// Same post despite different spacing or capitals.
fn fingerprint(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

fn sigmoid(z: f64) -> f64 {
    1.0 / (1.0 + (-z).exp())
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf();
    let args: Vec<String> = env::args().skip(1).collect();
    let train_path = args.first().map(Into::into).unwrap_or_else(|| root.join("eval/train.jsonl"));
    let weights_path = args.get(1).map(Into::into).unwrap_or_else(|| root.join("engine/src/weights.rs"));
    let model_path = args.get(2).map(Into::into).unwrap_or_else(|| root.join("web/src/eval/model.json"));
    let test_path = root.join("eval/test.jsonl");

    let meta: serde_json::Value = fs::read_to_string(root.join("eval/meta.json"))
        .map(|s| serde_json::from_str(&s).expect("eval/meta.json is not valid JSON"))
        .unwrap_or_default();
    let frozen: Vec<String> = meta["freeze"].as_array().into_iter().flatten()
        .map(|v| v.as_str().expect("freeze entries must be strings").to_string())
        .collect();
    for f in &frozen {
        assert!(f == "bias" || engine::signal_ids().contains(&f.as_str()), "eval/meta.json: unknown signal {f:?} in freeze");
    }
    let is_frozen = |id: &str| frozen.iter().any(|f| f == id);

    let rows = read_rows(&train_path);
    let risky = rows.iter().filter(|r| r.1).count();
    let safe = rows.len() - risky;
    assert!(
        risky >= MIN_PER_CLASS && safe >= MIN_PER_CLASS,
        "need at least {MIN_PER_CLASS} risky and {MIN_PER_CLASS} safe posts to learn anything (have {risky} and {safe})"
    );

    if test_path.exists() {
        let test: HashSet<String> = read_rows(&test_path).iter().map(|r| fingerprint(&r.0)).collect();
        let leaked = rows.iter().filter(|r| test.contains(&fingerprint(&r.0))).count();
        assert!(leaked == 0, "{leaked} training posts are also in {}. Remove them from one file.", test_path.display());
    }

    // Features: which signals fire in each post.
    let ids = engine::signal_ids();
    let x: Vec<Vec<f64>> = rows
        .iter()
        .map(|(text, _)| {
            let fired = engine::signals(text);
            ids.iter().map(|id| if fired.contains(id) { 1.0 } else { 0.0 }).collect()
        })
        .collect();
    let y: Vec<f64> = rows.iter().map(|r| if r.1 { 1.0 } else { 0.0 }).collect();
    let class_weight = |is_risky: bool| rows.len() as f64 / (2.0 * if is_risky { risky } else { safe } as f64);
    let c: Vec<f64> = rows.iter().map(|r| class_weight(r.1)).collect();
    let total_c: f64 = c.iter().sum();

    let priors: Vec<f64> = ids.iter().map(|id| engine::prior(id) as f64).collect();
    let prior_bias = engine::PRIOR_BIAS as f64;
    let mut w = priors.clone();
    let mut b = prior_bias;

    // Projected gradient descent on the (convex) penalized, class-weighted log loss.
    let mut last_move = 0.0_f64;
    for _ in 0..STEPS {
        let before: Vec<f64> = w.iter().copied().chain([b]).collect();
        let mut gw = vec![0.0; w.len()];
        let mut gb = 0.0;
        for i in 0..x.len() {
            let z = b + w.iter().zip(&x[i]).map(|(wj, xj)| wj * xj).sum::<f64>();
            let err = c[i] * (sigmoid(z) - y[i]);
            gb += err;
            for j in 0..w.len() {
                gw[j] += err * x[i][j];
            }
        }
        // The bias is always fitted, so the weights come out as this data's real odds ratios. A frozen bias is
        // only replaced by the prior when written out (its base rate is the data's, not the checker's).
        b -= LEARNING_RATE * (gb + 2.0 * PRIOR_STRENGTH * (b - prior_bias)) / total_c;
        for j in 0..w.len() {
            if is_frozen(ids[j]) {
                continue;
            }
            w[j] -= LEARNING_RATE * (gw[j] + 2.0 * PRIOR_STRENGTH * (w[j] - priors[j])) / total_c;
            w[j] = w[j].max(0.0);
        }
        last_move = w.iter().chain([&b]).zip(&before).map(|(a, z)| (a - z).abs()).fold(0.0, f64::max);
    }
    if last_move > 1e-5 {
        eprintln!("warning: weights were still moving ({last_move:.1e} per step) when training stopped; raise STEPS");
    }

    let fitted_bias = b;
    if is_frozen("bias") {
        b = prior_bias;
    }
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap().as_secs();
    let n = rows.len();

    let mut rs = format!(
        "// Generated by `cargo run --example train`. Do not edit by hand.\n\
         // Learned from {n} labeled posts ({risky} risky, {safe} safe), starting from the expert priors in lib.rs.\n\n\
         pub const TRAINED_ON: u32 = {n};\n\
         pub const BIAS: Option<f32> = Some({b:.4});\n\
         pub const WEIGHTS: &[(&str, f32)] = &[\n"
    );
    for (id, wj) in ids.iter().zip(&w) {
        rs.push_str(&format!("    ({id:?}, {wj:.4}),\n"));
    }
    rs.push_str("];\n");
    fs::write(&weights_path, rs).unwrap();

    let model = serde_json::json!({
        "n": n,
        "risky": risky,
        "safe": safe,
        "trained_at": now,
        "prior_strength": PRIOR_STRENGTH,
        "dataset": meta["dataset"],
        "url": meta["url"],
        "bias": { "prior": prior_bias, "learned": b, "fitted": fitted_bias, "frozen": is_frozen("bias") },
        "weights": ids.iter().zip(priors.iter().zip(&w))
            .map(|(id, (p, l))| serde_json::json!({ "id": id, "prior": p, "learned": l, "frozen": is_frozen(id) }))
            .collect::<Vec<_>>(),
    });
    if let Some(dir) = model_path.parent() {
        fs::create_dir_all(dir).unwrap();
    }
    fs::write(&model_path, serde_json::to_string_pretty(&model).unwrap()).unwrap();

    println!("Trained on {n} posts ({risky} risky, {safe} safe).\n");
    println!("{:<16} {:>7} {:>8}", "signal", "prior", "learned");
    let mark = |id: &str| if is_frozen(id) { "  (kept)" } else { "" };
    println!("{:<16} {:>7.2} {:>8.2}{}", "(starting point)", prior_bias, b, mark("bias"));
    if is_frozen("bias") {
        println!("{:<16} {:>7} {:>8.2}  (fitted to this data's base rate, not shipped)", "", "", fitted_bias);
    }
    for (id, (p, l)) in ids.iter().zip(priors.iter().zip(&w)) {
        println!("{id:<16} {p:>7.2} {l:>8.2}{}", mark(id));
    }
    println!("\nWrote {} and {}", weights_path.display(), model_path.display());
    println!("Next: cargo run --example evaluate, then rebuild the web app.");
}
