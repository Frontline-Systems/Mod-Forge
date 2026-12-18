import { useEffect, useState } from "react";
import { saves as api, type DecodeReport, type HexView, type SaveInspection, type SaveRecord } from "../../lib/api";
import { bytes } from "../../lib/format";
import { Button, Empty, Pill } from "../../components/ui";
import { integrity, msg, useStudio } from "./ctx";
import { SelectorBar } from "./Selector";

const STATUS: Record<string, "ok" | "warn" | "bad" | "plain"> = { readable: "ok", editable: "ok", "read-only": "plain", protected: "warn", unsupported: "bad" };

export function Explorer() {
  const { selected } = useStudio();
  const [data, setData] = useState<{ record: SaveRecord; inspection: SaveInspection } | null>(null);
  const [hex, setHex] = useState<HexView | null>(null);
  const [offset, setOffset] = useState(0);
  const [jump, setJump] = useState("");
  const [err, setErr] = useState<string | null>(null);
  const [dec, setDec] = useState<DecodeReport | null>(null);
  const [decErr, setDecErr] = useState<string | null>(null);

  useEffect(() => {
    setData(null); setHex(null); setErr(null); setOffset(0); setDec(null); setDecErr(null);
    if (selected) api.inspect(selected).then(setData).catch((e) => setErr(msg(e)));
  }, [selected]);
  useEffect(() => { if (selected && data) api.hex(selected, offset, 512).then(setHex).catch((e) => setErr(msg(e))); }, [selected, data, offset]);

  const groups: ["file" | "header" | "payload", string][] = [["file", "File information"], ["header", "Header inspection"], ["payload", "Structure"]];
  const go = () => { const v = jump.trim().replace(/^0x/i, ""); const n = parseInt(v, 16); if (Number.isFinite(n)) setOffset(n); };
  return (
    <div className="ss-page">
      <div className="ss-head"><h2>Save Explorer</h2><Pill>Read-only</Pill></div>
      <SelectorBar />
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
          {data.record.gameId === "gta5-legacy" && (
            <div className="ss-box">
              <div className="row-between"><h3 className="ss-h" style={{ margin: 0 }}>Decoded structure <Pill>Experimental · read-only</Pill></h3>
                <Button small onClick={() => { setDecErr(null); api.decode(data.record.id).then(setDec).catch((e) => { setDec(null); setDecErr(msg(e)); }); }}>Decode (read-only)</Button></div>
              <p className="faint small">Needs a key file added in Save Studio Settings. Shows block names, sizes and integrity checks only. No game values are read yet.</p>
              {decErr && <p className="small" role="alert">{decErr}</p>}
              {dec && (
                <>
                  <p className="small">{dec.verdict}</p>
                  <dl className="ss-kv wide">
                    <dt>Title hash</dt><dd>{dec.titleHashOk ? "Matches the title" : "Does not match"}</dd>
                    <dt>Length check</dt><dd>{dec.chks?.lengthOk == null ? "—" : dec.chks.lengthOk ? "Agrees" : "Does not agree"}</dd>
                    <dt>Checksum</dt><dd>{dec.chks?.checksumOk == null ? "—" : dec.chks.checksumOk ? "Agrees" : "Does not agree"}</dd>
                    <dt>Rebuild is identical</dt><dd>{dec.reserialiseIdentical == null ? "—" : dec.reserialiseIdentical ? "Yes (blocks)" : "No (blocks)"}; {dec.reencryptIdentical == null ? "—" : dec.reencryptIdentical ? "Yes (re-encrypted file)" : "No (re-encrypted file)"}</dd>
                  </dl>
                  {dec.blocks.length > 0 && <div className="wk-scroll"><table className="fx"><thead><tr><th>Block</th><th>Size</th></tr></thead><tbody>{dec.blocks.map((b, i) => <tr key={i}><td className="mono">{b.id}</td><td>{b.size.toLocaleString()} bytes</td></tr>)}</tbody></table></div>}
                </>
              )}
            </div>
          )}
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
