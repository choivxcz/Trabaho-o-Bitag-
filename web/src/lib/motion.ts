// GSAP + Lenis in one place. Import { gsap, ScrollTrigger, useGSAP, lenis } from here, not from the packages.
import gsap from "gsap";
import { ScrollTrigger } from "gsap/ScrollTrigger";
import { useGSAP } from "@gsap/react";
import Lenis from "lenis";
import "lenis/dist/lenis.css";

gsap.registerPlugin(ScrollTrigger, useGSAP);
// Result animations target optional parts (marks, findings) that a clean offer doesn't have.
gsap.config({ nullTargetWarn: false });

// GSAP's ticker drives Lenis so ScrollTrigger and smooth scroll share one frame loop.
// Lenis switches itself off for prefers-reduced-motion; nested scrollers (sheets, lists) keep native scrolling.
// Put data-lenis-prevent on elements that use the wheel themselves (zoom/pan canvases, maps).
export const lenis = typeof window === "undefined" ? null : new Lenis({ autoRaf: false, allowNestedScroll: true });
if (lenis) {
  lenis.on("scroll", ScrollTrigger.update);
  gsap.ticker.add((t) => lenis.raf(t * 1000));
  gsap.ticker.lagSmoothing(0);
}

export { gsap, ScrollTrigger, useGSAP };
