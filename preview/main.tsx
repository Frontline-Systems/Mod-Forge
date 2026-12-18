import "./shim";
import "../src/main";

// Inside Claude's sandboxed frame a real href makes the host ask "Open external link". Routing is in memory,
// so the hrefs are not needed: strip them (React Router still navigates from its own click handler).
const strip = () => document.querySelectorAll("a[href]").forEach((a) => { a.removeAttribute("href"); (a as HTMLElement).style.cursor = "pointer"; });
new MutationObserver(strip).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ["href"] });
strip();
