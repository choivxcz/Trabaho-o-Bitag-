import { useMemo, useRef } from "react";
import { gsap, useGSAP } from "./lib/motion";
import type { Report } from "./engine";

interface Props {
  text: string;
  report: Report;
  run: number;
  linked: string | null;
  onLink: (id: string | null) => void;
}

type Part = { text: string; id?: string; s?: string };

/** The pasted offer with every warning phrase marked, linked to its finding on hover. */
export default function Highlighted({ text, report, run, linked, onLink }: Props) {
  const ref = useRef<HTMLDivElement>(null);

  const parts = useMemo(() => {
    const hits = report.findings
      .flatMap((f) => f.hits.map((h) => ({ ...h, id: f.id, s: f.strength })))
      .sort((a, b) => a.start - b.start || b.end - a.end);
    const out: Part[] = [];
    let pos = 0;
    for (const h of hits) {
      if (h.start < pos) continue; // overlaps an earlier mark
      if (h.start > pos) out.push({ text: text.slice(pos, h.start) });
      out.push({ text: text.slice(h.start, h.end), id: h.id, s: h.s });
      pos = h.end;
    }
    if (pos < text.length) out.push({ text: text.slice(pos) });
    return out;
  }, [text, report]);

  useGSAP(
    () => {
      gsap.matchMedia().add("(prefers-reduced-motion: no-preference)", () => {
        gsap.from(".mk", { backgroundSize: "0% 100%", duration: 0.7, ease: "power2.out", stagger: 0.07, delay: 0.1 });
      });
    },
    { scope: ref, dependencies: [run], revertOnUpdate: true },
  );

  return (
    <div ref={ref} className="read-text" tabIndex={0} aria-label="The offer, with warning signs highlighted" data-lenis-prevent>
      {parts.map((p, i) =>
        p.id ? (
          <mark
            key={i}
            className={`mk s-${p.s}${linked === p.id ? " is-linked" : ""}`}
            onMouseEnter={() => onLink(p.id!)}
            onMouseLeave={() => onLink(null)}
          >
            {p.text}
          </mark>
        ) : (
          <span key={i}>{p.text}</span>
        ),
      )}
    </div>
  );
}
