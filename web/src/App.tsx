import { useEffect, useRef, useState } from "react";
import { gsap, useGSAP, lenis } from "./lib/motion";
import SplitText from "./components/SplitText/SplitText";
import Magnet from "./components/Magnet/Magnet";
import { analyze, type Report } from "./engine";
import { SAMPLES } from "./samples";
import Highlighted from "./Highlighted";
import Reading from "./Reading";
import Model from "./Model";

type Phase = "edit" | "scanning" | "read";

const MAX = 20_000; // engine/src/lib.rs MAX_CHARS
const LOOKS_FOR = [
  "Being told to leave as a tourist",
  "Ways around DMW or immigration",
  "Destinations with scam compounds",
  "Someone keeping your passport",
  "Requests to keep it secret",
  "Fees before you fly",
  "Pay that is too good to be true",
  "No DMW license number",
];

const reducedMotion = () => window.matchMedia("(prefers-reduced-motion: reduce)").matches;

// Leaves for a neutral page and drops this one from history, for anyone being watched.
const quickExit = () => window.location.replace("https://www.google.com/search?q=weather+today");

export default function App() {
  const root = useRef<HTMLDivElement>(null);
  const readingRef = useRef<HTMLElement>(null);
  const inputRef = useRef<HTMLTextAreaElement>(null);
  const [text, setText] = useState("");
  const [phase, setPhase] = useState<Phase>("edit");
  const [report, setReport] = useState<Report | null>(null);
  const [run, setRun] = useState(0);
  const [linked, setLinked] = useState<string | null>(null);

  useEffect(() => {
    let last = 0;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      if (e.timeStamp - last < 600) quickExit();
      last = e.timeStamp;
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, []);

  const { contextSafe } = useGSAP(
    () => {
      gsap.matchMedia().add("(prefers-reduced-motion: no-preference)", () => {
        gsap.from(".reveal", { y: 24, autoAlpha: 0, duration: 0.9, ease: "expo.out", stagger: 0.08, delay: 0.45 });
        gsap.from(".vows > li", {
          y: 28,
          autoAlpha: 0,
          duration: 0.9,
          ease: "expo.out",
          stagger: 0.08,
          scrollTrigger: { trigger: ".vows", start: "top 85%", once: true },
        });
        gsap.from(".facts > div, .matrix-cell, .matrix figcaption", {
          y: 20,
          autoAlpha: 0,
          duration: 0.9,
          ease: "expo.out",
          stagger: 0.05,
          scrollTrigger: { trigger: ".model-grid", start: "top 80%", once: true },
        });
      });
    },
    { scope: root },
  );

  const scan = contextSafe(
    () =>
      new Promise<void>((done) => {
        if (reducedMotion()) return done();
        gsap
          .timeline({ onComplete: done })
          .fromTo(".scan", { top: "0%", autoAlpha: 0 }, { autoAlpha: 1, duration: 0.15 })
          .to(".scan", { top: "100%", duration: 0.85, ease: "power2.inOut" }, 0)
          .to(".scan", { autoAlpha: 0, duration: 0.2 }, "-=0.2");
      }),
  );

  async function check() {
    if (!text.trim() || phase === "scanning") return;
    setPhase("scanning");
    const [result] = await Promise.all([analyze(text), scan()]);
    setReport(result);
    setRun((n) => n + 1);
    setLinked(null);
    setPhase("read");
    if (window.innerWidth < 960 && readingRef.current) lenis?.scrollTo(readingRef.current, { offset: -72 });
  }

  function edit() {
    setPhase("edit");
    requestAnimationFrame(() => inputRef.current?.focus());
  }

  function clear() {
    setText("");
    setReport(null);
    setLinked(null);
    edit();
  }

  function loadSample(sample: string) {
    setText(sample);
    setReport(null);
    setPhase("edit");
  }

  return (
    <div ref={root} className="page">
      <header className="top">
        <a className="brand" href="#top" aria-label="Bitag? — top of page">
          Bitag<span>?</span>
        </a>
        <p className="status">
          <span className="dot" aria-hidden="true" />
          Runs on your device · 0 bytes sent
        </p>
        <button type="button" className="exit" onClick={quickExit}>
          Quick exit <kbd>Esc</kbd>
          <kbd>Esc</kbd>
        </button>
      </header>

      <main id="top">
        <section className="hero">
          <p className="eyebrow reveal">A job offer check for Filipino jobseekers</p>
          <h1 className="title">
            <span className="line">
              <SplitText
                tag="span"
                text="Trabaho,"
                trigger="load"
                textAlign="left"
                mask
                delay={30}
                duration={1.1}
                from={{ yPercent: 110 }}
                to={{ yPercent: 0 }}
                ease="expo.out"
              />
            </span>
            <span className="line line-2">
              <SplitText
                tag="span"
                className="title-em"
                text="o bitag?"
                trigger="load"
                textAlign="left"
                mask
                delay={30}
                duration={1.1}
                from={{ yPercent: 110 }}
                to={{ yPercent: 0, delay: 0.22 }}
                ease="expo.out"
              />
            </span>
          </h1>
          <div className="hero-foot">
            <p className="lede reveal">
              Paste a job offer from Facebook, Telegram or a text message. Bitag? points out the warning signs that
              recruiters for scam compounds use, and your text never leaves this device.
            </p>
            <p className="stat reveal">
              <span className="stat-n">1,293</span>
              <span className="stat-l">
                Filipino trafficking victims brought home from January to July 2026, most from Cambodia, Myanmar and
                Malaysia. Source: DMW.
              </span>
            </p>
          </div>
        </section>

        <section className="desk" aria-label="Check a job offer">
          <div className="pane offer">
            <div className="pane-head">
              <span className="num">01</span>
              <h2>The offer</h2>
              {phase === "read" && (
                <button type="button" className="link" onClick={edit}>
                  Edit text
                </button>
              )}
            </div>

            <div className="sheet">
              {phase === "read" && report ? (
                <Highlighted text={text} report={report} run={run} linked={linked} onLink={setLinked} />
              ) : (
                <textarea
                  ref={inputRef}
                  value={text}
                  onChange={(e) => setText(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === "Enter" && (e.ctrlKey || e.metaKey)) check();
                  }}
                  readOnly={phase === "scanning"}
                  maxLength={MAX}
                  aria-label="Job offer text"
                  placeholder="Paste the job post or chat message here…"
                  // Keep browser cloud spell-check and writing extensions away from the text.
                  spellCheck={false}
                  autoComplete="off"
                  autoCorrect="off"
                  autoCapitalize="off"
                  data-gramm="false"
                  data-gramm_editor="false"
                  data-enable-grammarly="false"
                  data-lenis-prevent
                />
              )}
              <div className="scan" aria-hidden="true" />
            </div>

            <div className="pane-foot">
              <div className="samples">
                <span>Try</span>
                {SAMPLES.map((s) => (
                  <button type="button" key={s.label} className="chip" onClick={() => loadSample(s.text)}>
                    {s.label}
                  </button>
                ))}
              </div>
              <div className="actions">
                <span className="count">{text ? `${text.length.toLocaleString()} / 20,000` : "Ctrl + Enter"}</span>
                {text && (
                  <button type="button" className="link" onClick={clear}>
                    Clear
                  </button>
                )}
                <Magnet padding={36} magnetStrength={6} maxOffset={6} disabled={!text.trim()}>
                  <button
                    type="button"
                    className="go"
                    onClick={check}
                    disabled={!text.trim() || phase === "scanning"}
                  >
                    {phase === "scanning" ? "Reading…" : "Check offer"}
                    <span className="go-arrow" aria-hidden="true">
                      →
                    </span>
                  </button>
                </Magnet>
              </div>
            </div>
          </div>

          <section ref={readingRef} className={`pane reading${phase === "scanning" ? " is-stale" : ""}`} aria-live="polite">
            <div className="pane-head">
              <span className="num">02</span>
              <h2>The reading</h2>
            </div>
            {report ? (
              <Reading report={report} run={run} linked={linked} onLink={setLinked} />
            ) : (
              <div className="empty">
                <p className="kicker">What it looks for</p>
                <ol>
                  {LOOKS_FOR.map((item) => (
                    <li key={item}>{item}</li>
                  ))}
                </ol>
                <p className="empty-note">Each sign comes from public warnings by DMW, DFA and the 1343 Actionline.</p>
              </div>
            )}
          </section>
        </section>

        <section className="privacy" aria-labelledby="privacy-title">
          <h2 id="privacy-title" className="section-title">
            Your text stays <em>yours.</em>
          </h2>
          <ol className="vows">
            <li>
              <span className="roman">i.</span>
              <h3>Checked on this device</h3>
              <p>
                The checker is a small program written in Rust that runs inside this page. The page is locked so it
                cannot connect to any server, so your text can't be uploaded, even by mistake.
              </p>
            </li>
            <li>
              <span className="roman">ii.</span>
              <h3>Nothing is kept</h3>
              <p>
                No account, cookies, history or analytics. Refresh or close the tab and the text is gone. Spell-check
                is off in the text box, so your browser's online spell-check never sees it.
              </p>
            </li>
            <li>
              <span className="roman">iii.</span>
              <h3>Test it yourself</h3>
              <p>
                Once this page has loaded, switch on airplane mode and check an offer. It still works, because nothing
                was ever being sent.
              </p>
            </li>
          </ol>
        </section>

        <Model />
      </main>

      <footer className="foot">
        <p>
          Bitag? is a warning tool, not legal advice. A low score does not prove an offer is safe, and a high score
          does not prove a crime.
        </p>
        <p>
          Need help now? Call the Actionline Against Human Trafficking at <a href="tel:1343">1343</a> or the DMW
          hotline at <a href="tel:1348">1348</a>, any time.
        </p>
      </footer>
    </div>
  );
}
