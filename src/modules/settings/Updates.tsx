import { useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { inDesktopShell } from "../../lib/api";
import { bytes } from "../../lib/format";
import { Button, Panel, Pill, Progress } from "../../components/ui";

type State =
  | { s: "idle" }
  | { s: "checking" }
  | { s: "current" }
  | { s: "found"; update: Update }
  | { s: "installing"; done: number; total: number }
  | { s: "ready" }
  | { s: "error"; message: string };

// Updates are signed. The app only installs a package whose signature matches the
// public key built into it, so a tampered download is rejected. Your backups,
// mod library and database live in the data folder and are not touched by an update.
export function Updates({ version }: { version: string }) {
  const [st, setSt] = useState<State>({ s: "idle" });
  const desktop = inDesktopShell();

  async function look() {
    setSt({ s: "checking" });
    try {
      const u = await check();
      setSt(u ? { s: "found", update: u } : { s: "current" });
    } catch (e) {
      setSt({ s: "error", message: e instanceof Error ? e.message : String(e) });
    }
  }

  async function install(u: Update) {
    let total = 0, done = 0;
    setSt({ s: "installing", done, total });
    try {
      await u.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? 0;
        if (ev.event === "Progress") done += ev.data.chunkLength;
        setSt({ s: "installing", done, total });
      });
      setSt({ s: "ready" });
    } catch (e) {
      setSt({ s: "error", message: e instanceof Error ? e.message : String(e) });
    }
  }

  return (
    <Panel title="Updates">
      <div className="list">
        <div className="list-row row-between" style={{ gap: 24 }}>
          <div style={{ minWidth: 0 }}>
            <div style={{ fontWeight: 600 }}>
              {st.s === "found" ? `Version ${st.update.version} is available` : `You have Alpha ${version}`}
            </div>
            <div className="muted small" style={{ marginTop: 2 }}>
              {!desktop && "Updates only work in the desktop app."}
              {desktop && st.s === "idle" && "Updates are downloaded from the release page and checked against ModForge's signature before they are installed."}
              {st.s === "checking" && "Checking…"}
              {st.s === "current" && "This is the latest version."}
              {st.s === "ready" && "Update installed. Restart ModForge to use it."}
              {st.s === "error" && `Could not update: ${st.message}`}
              {st.s === "installing" && (st.total ? `Downloading ${bytes(st.done)} of ${bytes(st.total)}` : "Downloading…")}
            </div>
            {st.s === "found" && st.update.body && (
              <div className="logbox" tabIndex={0} style={{ marginTop: 10, maxHeight: 160 }}>{st.update.body}</div>
            )}
            {st.s === "installing" && st.total > 0 && <div style={{ marginTop: 10 }}><Progress done={st.done} total={st.total} /></div>}
          </div>
          <div className="row" style={{ flex: "none" }}>
            {st.s === "current" && <Pill tone="ok">Up to date</Pill>}
            {st.s === "found" && <Button onClick={() => void install(st.update)}>Download and install</Button>}
            {st.s === "ready" && <Button onClick={() => void relaunch()}>Restart now</Button>}
            {(st.s === "idle" || st.s === "current" || st.s === "error") && (
              <Button small variant="quiet" disabled={!desktop} onClick={() => void look()}>Check for updates</Button>
            )}
          </div>
        </div>
      </div>
    </Panel>
  );
}
