"use client";

import Lenis from "lenis";
import { usePathname } from "next/navigation";
import { useEffect } from "react";

/** Smooth scrolling and one-time reveals for `.reveal` elements. */
export function Motion() {
  const pathname = usePathname();

  useEffect(() => {
    if (matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    // Editors and code blocks scroll natively.
    const lenis = new Lenis({
      autoRaf: true,
      lerp: 0.14,
      anchors: true,
      prevent: (node) => node.closest(".monaco-editor, [data-native-scroll]") !== null,
    });
    return () => lenis.destroy();
  }, []);

  useEffect(() => {
    document.documentElement.classList.add("js");
    const observer = new IntersectionObserver(
      (entries) => {
        for (const { isIntersecting, target } of entries) {
          if (!isIntersecting) continue;
          target.classList.add("shown");
          observer.unobserve(target);
        }
      },
      { rootMargin: "0px 0px -12% 0px" },
    );
    for (const element of document.querySelectorAll(".reveal")) observer.observe(element);
    return () => observer.disconnect();
  }, [pathname]);

  return null;
}
