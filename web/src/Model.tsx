import CountUp from "./components/CountUp/CountUp";
import { alsoMeasured, learnedCount, longDate, measured, measuredDev, trained } from "./modelInfo";

const pct = (x: number) => `${Math.round(x * 100)}%`;
const span = ([lo, hi]: [number, number]) => `${Math.round(lo * 100)}–${Math.round(hi * 100)}%`;

/** 95% Wilson interval for k out of n, as in engine/examples/evaluate.rs. */
const wilson = (k: number, n: number): [number, number] => {
  if (!n) return [0, 0];
  const z = 1.96, p = k / n, c = p + (z * z) / (2 * n), d = 1 + (z * z) / n;
  const mg = z * Math.sqrt((p * (1 - p)) / n + (z * z) / (4 * n * n));
  return [Math.max(0, (c - mg) / d), Math.min(1, (c + mg) / d)];
};

/** Model card plus the scores measured on labeled real posts it never saw. */
export default function Model() {
  const m = measured;
  const t = trained;

  return (
    <section className="model" aria-labelledby="model-title">
      <h2 id="model-title" className="section-title">
        How much to <em>trust it.</em>
      </h2>

      <div className="model-grid">
        <dl className="facts">
          <div>
            <dt>Model</dt>
            <dd>
              A logistic regression scorer over {t ? t.weights.length : "its"} warning signs. Every result shows exactly how its score was added
              up.
            </dd>
          </div>
          <div>
            <dt>Trained on data</dt>
            <dd>
              {!t
                ? "Not yet. The weights are set by hand from DMW, DFA and 1343 Actionline advisories. They will be learned from labeled job posts once enough are collected."
                : learnedCount < t.weights.length
                  ? `Partly. ${learnedCount} general scam signs (like pay, urgency and "no experience") were learned from ${t.n.toLocaleString()} real job ads (${t.risky.toLocaleString()} fake) on ${longDate(t.trained_at)}. The other ${t.weights.length - learnedCount} signs, like tourist visa, Cambodia and fees paid to a recruiter, keep their weights from DMW, DFA and 1343 Actionline advisories, because US job ads can't teach what they mean in the Philippines.`
                  : `Yes. Weights learned from ${t.n.toLocaleString()} labeled job posts (${t.risky.toLocaleString()} traps) on ${longDate(t.trained_at)}, starting from expert weights based on DMW, DFA and 1343 Actionline advisories.`}
              {t?.dataset && (
                <>
                  {" "}
                  Data:{" "}
                  {t.url ? (
                    <a href={t.url} target="_blank" rel="noopener noreferrer">
                      {t.dataset}
                    </a>
                  ) : (
                    t.dataset
                  )}
                  .
                </>
              )}
            </dd>
          </div>
          <div>
            <dt>Runs</dt>
            <dd>In your browser, as Rust compiled to WebAssembly. Nothing is sent anywhere.</dd>
          </div>
          <div>
            <dt>Tested accuracy</dt>
            <dd>
              {!m
                ? "Not measured yet."
                : alsoMeasured
                  ? `Measured once, ${longDate(m.measured_at)}, on ${m.dataset ?? `${m.n} real Philippine cases`}. None of them were used to write or train the rules.${m.risky !== undefined && m.n - m.risky < 20 ? ` Only ${m.n - m.risky} unused official job posts were left to test, so the false-alarm side is barely measured.` : ""}${measuredDev ? ` On the ${measuredDev.risky ?? measuredDev.n} cases the rules were written from it caught ${pct(measuredDev.recall)}, so expect the lower number on posts it has never seen.` : ""} Most scam cases are the report's own description of the offer, because news outlets rarely print the recruiter's post.`
                  : `Measured on ${m.n.toLocaleString()} real job ads it never trained on${m.risky ? ` (${m.risky.toLocaleString()} fake)` : ""}, ${longDate(m.measured_at)}.${m.dataset ? ` These are from ${m.dataset.split(":")[0]}: general job scams, not trafficking lures, so most of them use none of the signs this checker looks for. It has not yet been measured on Philippine trafficking posts.` : ""}`}
            </dd>
          </div>
          <div>
            <dt>Known limits</dt>
            <dd>
              It matches words, not meaning, so a careful recruiter can avoid every phrase it knows. It can't tell
              whether a license number is real. It only knows the places and phrases on its lists, so an offer that names just a job, the pay and a
              country it doesn't watch (Armenia, Pakistan, "Eastern Europe") scores low: most of the unseen cases it
              missed were like that.
            </dd>
          </div>
        </dl>

        <figure className="scorecard">
          {m ? (
            <>
              <figcaption className="scorecard-head">Tested on {m.n} real posts it had never seen</figcaption>
              <ul className="scores">
                {[
                  { label: "Overall accuracy", v: m.accuracy, ci: wilson(m.tp + m.tn, m.n), of: `${m.tp + m.tn} of ${m.n} posts judged correctly` },
                  { label: "Scams caught", v: m.recall, ci: m.recall_ci, of: `${m.tp} of ${m.tp + m.fn} scam offers flagged High or Severe` },
                  { label: "Warnings that were right", v: m.precision, ci: m.precision_ci, of: `${m.tp} of ${m.tp + m.fp} High or Severe warnings were real scams` },
                  { label: "Real jobs wrongly flagged", v: m.fp / (m.fp + m.tn || 1), ci: wilson(m.fp, m.fp + m.tn), of: `${m.fp} of ${m.fp + m.tn} real job posts (lower is better)` },
                ].map((r) => (
                  <li key={r.label} className="score-row">
                    <span className="score-n">
                      <CountUp to={Math.round(r.v * 100)} suffix="%" duration={1.2} easing="expo" trigger="view" />
                    </span>
                    <span className="score-text">
                      <strong>{r.label}</strong>
                      <span>{r.of}</span>
                      <em>Likely {span(r.ci)}</em>
                    </span>
                  </li>
                ))}
              </ul>
              <p className="score-note">
                "Flagged" means a score of {m.threshold} or more (High or Severe). "Likely" is the 95% confidence range:
                with this many test posts, the true number is very probably inside it.
                {alsoMeasured &&
                  ` On ${(alsoMeasured.fp + alsoMeasured.tn).toLocaleString()} real US job ads it wrongly flagged ${alsoMeasured.fp} (${alsoMeasured.fp / (alsoMeasured.fp + alsoMeasured.tn) < 0.01 ? "under 1%" : pct(alsoMeasured.fp / (alsoMeasured.fp + alsoMeasured.tn))}).`}{" "}
                A Low score does not mean an offer is safe: always check the agency with DMW.
              </p>
            </>
          ) : (
            <p className="score-note">
              These scores appear once the checker is tested on real job posts that people have labeled as traps or
              real jobs. Until then no accuracy number is shown, because any number would be made up.
            </p>
          )}
        </figure>
      </div>
    </section>
  );
}
