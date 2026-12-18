import { useEffect, useState } from "react";
import { saves as api, type BackupRecord, type SaveComparison } from "../../lib/api";
import { bytes, when } from "../../lib/format";
import { Button, Pill } from "../../components/ui";
import { backupsFor, msg, useStudio } from "./ctx";
import { SelectorBar } from "./Selector";

export function Compare() {
  const { saves, backups, selected } = useStudio();
  const a = selected ?? "";
  const [b, setB] = useState<string>("");
  const [r, setR] = useState<SaveComparison | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const live = saves.filter((s) => !s.missing);
  const sa = saves.find((s) => s.id === a);
  const bks: BackupRecord[] = a ? backupsFor(backups, a) : [];
  useEffect(() => { setR(null); setErr(null); }, [a, b]);
  useEffect(() => { setB(""); }, [a]);

  async function run() {
    setErr(null); setR(null);
    try { setR(b.startsWith("bk:") ? await api.compareBackup(a, b.slice(3)) : await api.compare(a, b)); } catch (e) { setErr(msg(e)); }
  }
  return (
    <div className="ss-page">
      <div className="ss-head"><h2>Save Comparison</h2></div>
      <SelectorBar />
      <div className="ss-box">
        <p className="muted small" style={{ marginBottom: 8 }}>Save A is the save chosen above.</p>
        <div className="ss-compare-pick">
          <label>Compare with<select className="select" value={b} onChange={(e) => setB(e.target.value)} disabled={!a}><option value="">Choose…</option>
            <optgroup label="Other saves of the same game">{live.filter((s) => s.id !== a && sa && s.adapterId === sa.adapterId).map((s) => <option key={s.id} value={s.id}>{s.name}{s.origin === "import" ? " (copy)" : ""}</option>)}</optgroup>
            <optgroup label="Backups of save A">{bks.map((k) => <option key={k.id} value={`bk:${k.id}`}>Backup {when(k.createdAt)}</option>)}</optgroup></select></label>
          <Button variant="primary" disabled={!a || !b} onClick={run}>Compare</Button>
        </div>
        <p className="faint small" style={{ marginTop: 8 }}>This is a file-level comparison. Game data is encrypted, so it is compared as bytes, and ModForge does not claim to know which game values changed. Original versus modified, slot versus slot, current versus backup and version versus version all work this way.</p>
      </div>
      {err && <div className="banner" role="alert">{err}</div>}
      {r && (
        <>
          <div className="ss-box">
            <div className="row-between"><h3 className="ss-h" style={{ margin: 0 }}>{r.gameName}</h3><Pill tone={r.identical ? "ok" : "plain"}>{r.identical ? "Identical" : "Different"}</Pill></div>
            <dl className="ss-kv wide"><dt>Size</dt><dd>{bytes(r.sizeA)} vs {bytes(r.sizeB)}</dd><dt>Hash A</dt><dd className="mono small">{r.hashA}</dd><dt>Hash B</dt><dd className="mono small">{r.hashB}</dd></dl>
          </div>
          {r.header.length > 0 && (
            <div className="ss-box"><h3 className="ss-h">Header fields</h3>
              <table className="fx"><thead><tr><th>Field</th><th>A</th><th>B</th><th></th></tr></thead>
                <tbody>{r.header.map((h) => <tr key={h.label}><td>{h.label}</td><td className="mono">{h.a ?? "—"}</td><td className="mono">{h.b ?? "—"}</td><td>{h.changed && <Pill tone="warn">Changed</Pill>}</td></tr>)}</tbody></table></div>
          )}
          <div className="ss-box"><h3 className="ss-h">Data</h3>
            <p>{r.payload.differingBytes.toLocaleString()} of {r.payload.comparedBytes.toLocaleString()} compared bytes differ{r.payload.firstDifference !== null && <> (first at offset 0x{r.payload.firstDifference.toString(16)})</>}.</p>
            <p className="muted small">{r.payload.note}</p></div>
        </>
      )}
    </div>
  );
}
