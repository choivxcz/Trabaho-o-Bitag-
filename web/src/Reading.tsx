import { useRef, useState, type CSSProperties } from "react";
import { gsap, useGSAP } from "./lib/motion";
import CountUp from "./components/CountUp/CountUp";
import type { Level, Report } from "./engine";

const VERDICT: Record<Level, { tag: string; title: string; sub: string }> = {
  low: {
    tag: "Low",
    title: "No common warning signs",
    sub: "That does not prove it is safe. Verify the agency with DMW before you pay or sign anything.",
  },
  caution: {
    tag: "Caution",
    title: "Some warning signs",
    sub: "Ask questions and verify the agency before you go any further.",
  },
  high: {
    tag: "High",
    title: "Strong warning signs",
    sub: "Do not send documents or money until DMW confirms the agency and the job.",
  },
  severe: {
    tag: "Severe",
    title: "This looks like a trafficking lure",
    sub: "Stop replying. Do not send your passport or money. If someone is already on the way, call 1343 now.",
  },
};

const STRENGTH_LABEL = { strong: "Strong", medium: "Medium", weak: "Weak" } as const;

interface Props {
  report: Report;
  run: number;
  linked: string | null;
  onLink: (id: string | null) => void;
}

export default function Reading({ report, run, linked, onLink }: Props) {
  const ref = useRef<HTMLDivElement>(null);
  const [copied, setCopied] = useState<string | null>(null);
  const v = VERDICT[report.level];

  useGSAP(
    () => {
      gsap.matchMedia().add("(prefers-reduced-motion: no-preference)", () => {
        gsap
          .timeline({ defaults: { ease: "expo.out" } })
          .from(".verdict-copy > *", { y: 18, autoAlpha: 0, duration: 0.8, stagger: 0.06 })
          .from(".meter-fill", { scaleX: 0, duration: 1.3, ease: "power3.out" }, 0.05)
          .from(".finding, .license, .next", { y: 16, autoAlpha: 0, duration: 0.7, stagger: 0.06 }, 0.3);
      });
    },
    { scope: ref, dependencies: [run], revertOnUpdate: true },
  );

  async function copy(license: string) {
    await navigator.clipboard.writeText(license);
    setCopied(license);
  }

  return (
    <div ref={ref} className={`result lvl-${report.level}`}>
      <p className="sr-only">
        Score {report.score} out of 100. {v.title}. {report.findings.length} warning signs found.
      </p>

      <div className="verdict" aria-hidden="true">
        <p className="score">
          <CountUp key={run} to={report.score} duration={1.3} easing="expo" trigger="load" />
          <span className="of">/100</span>
        </p>
        <div className="verdict-copy">
          <p className="lvl-tag">{v.tag} risk</p>
          <h3>{v.title}</h3>
          <p className="verdict-sub">{v.sub}</p>
        </div>
      </div>

      <div className="meter" aria-hidden="true">
        <div className="meter-track">
          <div className="meter-fill" style={{ "--p": report.score / 100 } as CSSProperties} />
        </div>
        <div className="meter-scale">
          <span>Low</span>
          <span>Caution</span>
          <span>High</span>
          <span>Severe</span>
        </div>
      </div>

      {report.findings.length > 0 && (
        <ol className="findings">
          {report.findings.map((f) => {
            const s = f.strength;
            const quotes = [...new Set(f.hits.map((h) => h.text.replace(/\s+/g, " ")))].slice(0, 4);
            return (
              <li
                key={f.id}
                className={`finding s-${s}${linked === f.id ? " is-linked" : ""}`}
                tabIndex={0}
                onMouseEnter={() => onLink(f.id)}
                onMouseLeave={() => onLink(null)}
                onFocus={() => onLink(f.id)}
                onBlur={() => onLink(null)}
              >
                <span className="pips" role="img" aria-label={`${STRENGTH_LABEL[s]} sign`}>
                  <i />
                  <i />
                  <i />
                </span>
                <div>
                  <h4>{f.title}</h4>
                  <p>{f.why}</p>
                  {quotes.length > 0 && (
                    <p className="quotes">
                      {quotes.map((q) => (
                        <q key={q}>{q}</q>
                      ))}
                    </p>
                  )}
                </div>
              </li>
            );
          })}
        </ol>
      )}

      {report.licenses.length > 0 && (
        <div className="license">
          <p className="kicker">License number in the offer</p>
          {report.licenses.map((l) => (
            <div className="lic-row" key={l}>
              <code>{l}</code>
              <button type="button" className="link" onClick={() => copy(l)}>
                {copied === l ? "Copied" : "Copy"}
              </button>
            </div>
          ))}
          <p>
            A number in a post can be fake or borrowed. Check that it is active and belongs to this agency on{" "}
            <a href="https://dmw.gov.ph" target="_blank" rel="noopener noreferrer">
              dmw.gov.ph
            </a>
            .
          </p>
        </div>
      )}

      <div className="next">
        <p className="kicker">Before you reply</p>
        <ul>
          <li>Look up the agency on dmw.gov.ph and call DMW to confirm the job order exists.</li>
          <li>Never leave as a tourist to work abroad. Go through DMW and get your OEC or OFW Pass.</li>
          <li>Keep your passport. Do not send copies to people you only know from chat.</li>
          <li>Tell someone you trust who recruited you and where you are going.</li>
        </ul>
        <div className="hotlines">
          <a href="tel:1343" className="hotline">
            <span className="hl-n">1343</span>
            <span className="hl-l">Actionline Against Human Trafficking · 24/7 · (02) 1343 outside Metro Manila</span>
          </a>
          <a href="tel:1348" className="hotline">
            <span className="hl-n">1348</span>
            <span className="hl-l">DMW hotline · 24/7 · +632 1348 from abroad</span>
          </a>
        </div>
      </div>
    </div>
  );
}
