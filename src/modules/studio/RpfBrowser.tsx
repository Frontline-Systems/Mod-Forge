import { useEffect, useMemo, useState } from "react";
import { studio, type RpfEntry, type RpfExtracted, type RpfPreview, type RpfView } from "../../lib/api";
import { bytes, plural } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, ErrorBanner, Pill } from "../../components/ui";
import { msg } from "./shared";
import { breadcrumbs, countFiles, listDir, search, supportOf } from "./rpfLogic";

const STAGE_TONE = { implemented: "ok", experimental: "warn", unavailable: "plain" } as const;

/** Read-only browser for an RPF archive. Opens only what ModForge can legitimately read; says plainly what it cannot. */
export function RpfBrowser({ installationId, rel, hasWorkspace, onClose }: { installationId: number; rel: string; hasWorkspace: boolean; onClose: () => void }) {
  const { notify } = useApp();
  const [view, setView] = useState<RpfView | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [dir, setDir] = useState(0);
  const [sel, setSel] = useState<RpfEntry | null>(null);
  const [prev, setPrev] = useState<RpfPreview | null>(null);
  const [q, setQ] = useState("");
  const [done, setDone] = useState<RpfExtracted | null>(null);
  const [busy, setBusy] = useState(false);
  const [stages, setStages] = useState(false);

  useEffect(() => { studio.rpfOpen(installationId, rel).then(setView).catch((e) => setErr(msg(e))); }, [installationId, rel]);
  const o = view?.opened;
  const archive = o?.state === "readable" ? o.archive : null;
  const entries = archive?.entries ?? [];
  const rows = useMemo(() => (q.trim() ? search(entries, q) : listDir(entries, dir)), [entries, dir, q]);
  const crumbs = useMemo(() => breadcrumbs(entries, dir), [entries, dir]);

  async function pick(e: RpfEntry) {
    setDone(null); setPrev(null); setSel(e);
    if (e.kind === "directory") { setQ(""); setDir(e.index); setSel(null); return; }
    if (e.supported) { try { setPrev(await studio.rpfPreview(installationId, rel, e.index)); } catch (x) { setPrev({ kind: "unavailable", reason: msg(x) }); } }
  }
  async function extract(toWorkspace: boolean) {
    if (!sel) return;
    setBusy(true);
    try { const r = await studio.rpfExtract(installationId, rel, sel.index, toWorkspace); setDone(r); notify("ok", `Extracted ${sel.name} (${bytes(r.size)}), checked after copying.`); } catch (x) { notify("error", msg(x)); } finally { setBusy(false); }
  }

  return (
    <Dialog title={`Archive: ${rel.split("/").pop()}`} onClose={onClose} actions={<Button onClick={onClose}>Close</Button>}>
      <div className="stack" style={{ gap: 10, minWidth: 620 }}>
        {err && <ErrorBanner message={err} />}
        {!view && !err && <div className="muted">Reading…</div>}
        {view && !o && <div className="banner warn">This file does not start with an RPF header, or it is too small to be one.</div>}
        {o?.state === "locked" && (
          <>
            <div className="row"><strong>{o.header.version}</strong><Pill tone="warn">Contents unavailable</Pill><span className="muted small">{o.header.entryCount.toLocaleString()} entries declared · encryption: {o.header.encryption}</span></div>
            <div className="banner warn">{o.reason}</div>
          </>
        )}
        {archive && (
          <>
            <div className="row" style={{ flexWrap: "wrap" }}>
              <strong>{archive.header.version}</strong><Pill tone="warn">Experimental</Pill><Pill tone="ok">Read-only</Pill>
              <span className="muted small">{plural(archive.header.entryCount, "entry", "entries")} · unencrypted · {bytes(view?.size ?? 0)}</span>
              {archive.problems.length > 0 && <Pill tone={archive.problems.some((p) => p.severity === "error") ? "bad" : "warn"}>{plural(archive.problems.length, "validation problem")}</Pill>}
            </div>
            {archive.problems.length > 0 && <ul className="small faint" style={{ maxHeight: 90, overflow: "auto" }}>{archive.problems.slice(0, 20).map((p, i) => <li key={i}>{p.severity === "error" ? "Error: " : ""}{p.entry != null ? `${entries[p.entry]?.name ?? "entry " + p.entry}: ` : ""}{p.message}</li>)}</ul>}
            <div className="row" style={{ justifyContent: "space-between", gap: 8 }}>
              <div className="row small" style={{ flexWrap: "wrap", gap: 4 }}>{crumbs.map((c, i) => <span key={c.index}>{i > 0 && " / "}<a href="#" onClick={(ev) => { ev.preventDefault(); setQ(""); setSel(null); setDir(c.index); }}>{c.name}</a></span>)}</div>
              <input className="input" style={{ width: 160, minWidth: 0 }} placeholder="Search names…" value={q} onChange={(e) => setQ(e.target.value)} />
            </div>
            <div className="cmp-scroll" style={{ maxHeight: "34vh" }}>
              <table className="fx"><thead><tr><th>Name</th><th>Status</th><th className="r">Size</th></tr></thead>
                <tbody>
                  {rows.length === 0 && <tr><td colSpan={3} className="muted">{q ? "No names match." : "This folder is empty."}</td></tr>}
                  {rows.map((e) => { const s = supportOf(e); return (
                    <tr key={e.index} onClick={() => void pick(e)} style={{ cursor: "pointer", background: sel?.index === e.index ? "var(--panel-2)" : undefined }}>
                      <td className="n"><span className="nm">{e.kind === "directory" ? "▸ " : ""}{q ? e.path : e.name}</span></td>
                      <td><Pill tone={s.tone}>{s.label}</Pill></td>
                      <td className="r muted">{e.kind === "directory" ? plural(countFiles(entries, e.index).files, "file") : bytes(e.size)}</td>
                    </tr>); })}
                </tbody></table>
            </div>
            {sel && sel.kind !== "directory" && (
              <div className="stack" style={{ gap: 8 }}>
                <dl className="kv">
                  <dt>Path</dt><dd className="mono-sm">{sel.path}</dd>
                  <dt>Type</dt><dd>{sel.kind === "resource" ? "Resource file" : "Binary file"}{sel.compressed && " · compressed"}{sel.encrypted && " · encrypted"}</dd>
                  <dt>Size</dt><dd>{bytes(sel.size)}</dd>
                </dl>
                {sel.reason && <div className="banner warn">{sel.reason}</div>}
                {prev?.kind === "text" && <pre className="mono-sm" style={{ maxHeight: 160, overflow: "auto", margin: 0 }}>{prev.text}{prev.truncated ? "\n… (preview cut off)" : ""}</pre>}
                {prev?.kind === "hex" && <pre className="mono-sm" style={{ maxHeight: 160, overflow: "auto", margin: 0 }}>{prev.dump}{prev.truncated ? "… (preview cut off)" : ""}</pre>}
                <div className="row" style={{ flexWrap: "wrap" }}>
                  <Button small disabled={!sel.supported || busy} onClick={() => void extract(false)}>Extract a copy</Button>
                  <Button small variant="quiet" disabled={!sel.supported || busy || !hasWorkspace} title={hasWorkspace ? undefined : "Prepare the workspace first"} onClick={() => void extract(true)}>Extract into workspace</Button>
                </div>
                {done && <div className="banner">{done.placedInWorkspace ? "Placed in the workspace" : "Saved to ModForge's extraction folder"}: <span className="mono-sm">{done.dest}</span> · {bytes(done.size)} · checked <span className="mono-sm">{done.blake3.slice(0, 16)}…</span></div>}
              </div>
            )}
          </>
        )}
        {view && (
          <div>
            <a href="#" className="small" onClick={(e) => { e.preventDefault(); setStages(!stages); }}>{stages ? "Hide" : "Show"} what this archive tool can and cannot do</a>
            {stages && <table className="files"><tbody>{view.stages.map(([n, s, note]) => (
              <tr key={n}><td style={{ width: 100 }}><Pill tone={STAGE_TONE[s]}>{s}</Pill></td><td style={{ textAlign: "left", color: "var(--text)" }}>{n}<div className="faint small">{note}</div></td></tr>))}</tbody></table>}
          </div>
        )}
        <div className="faint small">The archive in the game folder is only ever read. Extracted copies go to ModForge's own folder, or to a ModForge folder inside the workspace. Replacing files inside archives is not available.</div>
      </div>
    </Dialog>
  );
}
