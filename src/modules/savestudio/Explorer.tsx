import { useEffect, useState } from "react";
import { saves as api, type HexView, type SaveInspection, type SaveRecord } from "../../lib/api";
import { bytes } from "../../lib/format";
import { Button, Empty, Pill } from "../../components/ui";
import { gameTitle, integrity, msg, useStudio } from "./ctx";

const STATUS: Record<string, "ok" | "warn" | "bad" | "plain"> = { readable: "ok", editable: "ok", "read-only": "plain", protected: "warn", unsupported: "bad" };

export function Explorer() {
  const { saves, selected, select } = useStudio();
  const [data, setData] = useState<{ record: SaveRecord; inspection: SaveInspection } | null>(null);
  const [hex, setHex] = useState<HexView | null>(null);
  const [offset, setOffset] = useState(0);
  const [jump, setJump] = useState("");
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    setData(null); setHex(null); setErr(null); setOffset(0);
    if (selected) api.inspect(selected).then(setData).catch((e) => setErr(msg(e)));
  }, [selected]);
  useEffect(() => { if (selected && data) api.hex(selected, offset, 512).then(setHex).catch((e) => setErr(msg(e))); }, [selected, data, offset]);

  const groups: ["file" | "header" | "payload", string][] = [["file", "File information"], ["header", "Header inspection"], ["payload", "Structure"]];
  const go = () => { const v = jump.trim().replace(/^0x/i, ""); const n = parseInt(v, 16); if (Number.isFinite(n)) setOffset(n); };
  return (
    <div className="ss-page">
      <div className="ss-head"><h2>Save Explorer</h2><Pill>Read-only</Pill></div>
      <select className="select" aria-label="Save to inspect" value={selected ?? ""} onChange={(e) => select(e.target.value || null)} style={{ minWidth: 320 }}>
        <option value="">Choose a save…</option>{saves.filter((s) => !s.missing).map((s) => <option key={s.id} value={s.id}>{s.name} — {gameTitle(s.gameId)}</option>)}</select>
      {err && <div className="banner" role="alert">{err}</div>}
      {!selected && <Empty title="Choose a save to inspect">The Explorer only reads. It never changes the file.</Empty>}
      {data && (
        <>
          <div className="ss-box">
            <div className="row-between"><h3 className="ss-h" style={{ margin: 0 }}>{data.inspection.gameName}</h3><Pill tone={integrity(data.record).tone}>{integrity(data.record).label}</Pill></div>
            <p className="muted small">{data.inspection.reason}</p>
            <dl className="ss-kv wide">
              <dt>Path</dt><dd className="mono small">{data.record.path}</dd>
              <dt>Size</dt><dd>{bytes(data.record.size)} ({data.record.size.toLocaleString()} bytes)</dd>
              <dt>BLAKE3 hash</dt><dd className="mono small">{data.record.blake3}</dd>
              <dt>Format</dt><dd>{data.inspection.adapterId}</dd>
              <dt>Encryption</dt><dd>{data.inspection.sections.some((s) => s.status === "protected") ? "Game data is encrypted (not decrypted by ModForge)" : "Not identified"}</dd>
            </dl>
          </div>
          {groups.map(([g, title]) => {
            const rows = data.inspection.sections.filter((x) => x.group === g);
            return rows.length ? (
              <div key={g} className="ss-box"><h3 className="ss-h">{title}</h3>
                <table className="fx"><thead><tr><th>Field</th><th>Value</th><th>Status</th><th>Note</th></tr></thead>
                  <tbody>{rows.map((r) => <tr key={r.label}><td>{r.label}</td><td className="mono">{r.value ?? "—"}</td><td><Pill tone={STATUS[r.status]}>{r.status}</Pill></td><td className="muted small">{r.note}</td></tr>)}</tbody></table></div>
            ) : null;
          })}
          <div className="ss-box">
            <div className="row-between"><h3 className="ss-h" style={{ margin: 0 }}>Hex viewer</h3>
              <div className="row" style={{ gap: 6 }}>
                <Button small disabled={offset === 0} onClick={() => setOffset(Math.max(0, offset - 512))}>Previous</Button>
                <Button small disabled={!hex || offset + 512 >= hex.fileSize} onClick={() => setOffset(offset + 512)}>Next</Button>
                <input className="input" aria-label="Jump to offset (hex)" placeholder="Offset, hex" value={jump} onChange={(e) => setJump(e.target.value)} onKeyDown={(e) => e.key === "Enter" && go()} style={{ width: 120 }} />
                <Button small onClick={go}>Go</Button></div></div>
            {hex && (
              <pre className="ss-hex" aria-label="Hex dump">{hex.rows.map((r) => `${r.offset.toString(16).padStart(8, "0")}  ${r.hex.padEnd(47, " ")}  ${r.ascii}`).join("\n")}</pre>
            )}
            <p className="faint small">Showing bytes 0x{hex?.offset.toString(16) ?? "0"}–0x{hex ? (hex.offset + hex.rows.length * 16 - 1).toString(16) : "0"} of {hex?.fileSize.toLocaleString() ?? "…"}. Encrypted data looks random; that is expected.</p>
          </div>
        </>
      )}
    </div>
  );
}
