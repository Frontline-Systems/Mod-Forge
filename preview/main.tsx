import { mode } from "./shim";
import { useState } from "react";
import { createRoot } from "react-dom/client";
import { App } from "../src/app/App";
import "../src/index.css";
import "./preview.css";

function Preview() {
  const [sample, setSample] = useState(false);
  const pick = (v: boolean) => { mode.sample = v; setSample(v); };
  return <div className="pv">
    <div className="pv-bar"><b>Browser preview</b><span>{sample ? "These games and backups are made up." : "Buttons that need your PC will say so."}</span>
      <div role="group" aria-label="Preview data"><button aria-pressed={!sample} onClick={() => pick(false)}>Empty PC</button><button aria-pressed={sample} onClick={() => pick(true)}>Sample library</button></div></div>
    <div className="pv-app"><App key={String(sample)} /></div>
  </div>;
}
createRoot(document.getElementById("root")!).render(<Preview />);

// Inside a sandboxed frame a real href makes the host ask "Open external link". Routing is in memory, so the hrefs are not needed.
const strip = () => document.querySelectorAll("a[href]").forEach((a) => { a.removeAttribute("href"); (a as HTMLElement).style.cursor = "pointer"; (a as HTMLElement).tabIndex = 0; });
new MutationObserver(strip).observe(document.documentElement, { childList: true, subtree: true, attributes: true, attributeFilter: ["href"] });
strip();
