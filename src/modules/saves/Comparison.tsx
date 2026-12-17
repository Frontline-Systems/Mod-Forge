import { useState } from "react";
import { saves as api, type SaveComparison } from "../../lib/api";
import { bytes } from "../../lib/format";
import { Button, Panel, Pill } from "../../components/ui";
import { SavePicker, msg } from "./shared";

export function Comparison() {
  const [a, setA] = useState<string | null>(null);
  const [b, setB] = useState<string | null>(null);
  const [r, setR] = useState<SaveComparison | null>(null);
  const [err, setErr] = useState<string | null>(null);
  async function run() {
    if (!a || !b) return;
    setErr(null); setR(null);
    try { setR(await api.compare(a, b)); } catch (e) { setErr(msg(e)); }
  }
  return (
    <div className="stack">
      <Panel title="Compare two saves of the same game">
        <div className="row" style={{ alignItems: "flex-end", gap: 12 }}>
          <SavePicker label="Save A" value={a} onChange={setA} />
          <SavePicker label="Save B" value={b} onChange={setB} />
          <Button variant="primary" disabled={!a || !b || a === b} onClick={run}>Compare</Button>
        </div>
        <p className="faint small" style={{ marginTop: 8 }}>This is a file-level comparison. Encrypted contents are compared as bytes, not as game data.</p>
      </Panel>
      {err && <div className="banner" role="alert">{err}</div>}
      {r && (
        <>
          <Panel title={r.gameName} aside={<Pill tone={r.identical ? "ok" : "plain"}>{r.identical ? "Identical" : "Different"}</Pill>}>
            <dl className="kv">
              <dt>Size</dt><dd>{bytes(r.sizeA)} vs {bytes(r.sizeB)}</dd>
              <dt>Hash A</dt><dd className="mono small">{r.hashA}</dd>
              <dt>Hash B</dt><dd className="mono small">{r.hashB}</dd>
            </dl>
          </Panel>
          {r.header.length > 0 && (
            <Panel title="Header fields">
              <table className="fx"><thead><tr><th>Field</th><th>A</th><th>B</th><th></th></tr></thead>
                <tbody>{r.header.map((h) => <tr key={h.label}><td>{h.label}</td><td className="mono">{h.a ?? "—"}</td><td className="mono">{h.b ?? "—"}</td><td>{h.changed && <Pill tone="warn">Changed</Pill>}</td></tr>)}</tbody></table>
            </Panel>
          )}
          <Panel title="Payload">
            <p>{r.payload.differingBytes.toLocaleString()} of {r.payload.comparedBytes.toLocaleString()} compared bytes differ{r.payload.firstDifference !== null && <> (first at offset 0x{r.payload.firstDifference.toString(16)})</>}.</p>
            <p className="muted small">{r.payload.note}</p>
            {r.unreadable.map((u) => <p key={u} className="muted small">Not readable: {u}</p>)}
          </Panel>
        </>
      )}
    </div>
  );
}
