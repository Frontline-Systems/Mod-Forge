import { pickFolder } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { Button } from "../../components/ui";
import { PC_GAMES, gameTitle, msg, useStudio } from "./ctx";
import { useNavigate } from "react-router-dom";

export function StudioSettings() {
  const { settings, setSetting, notify, info } = useApp();
  const { locations, reload } = useStudio();
  const nav = useNavigate();
  const on = (k: string, dflt = true) => (settings[k] ?? String(dflt)) !== "false";
  const set = async (k: string, v: string) => { try { await setSetting(k, v); await reload(); } catch (e) { notify("error", msg(e)); } };
  const choose = async (k: string) => { const d = await pickFolder(); if (d) await set(k, d); };

  return (
    <div className="ss-page">
      <div className="ss-head"><h2>Save Studio Settings</h2></div>
      <div className="ss-box">
        <h3 className="ss-h">Detection</h3>
        <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={on("ss_autoscan")} onChange={(e) => set("ss_autoscan", String(e.target.checked))} />
          <span>Scan for saves automatically when Save Studio opens (read-only)</span></label>
        <h4 style={{ margin: "16px 0 8px" }}>Save folders</h4>
        <table className="fx"><thead><tr><th>Game</th><th>Default folder</th><th>Your folder</th><th></th></tr></thead>
          <tbody>{PC_GAMES.map((g) => {
            const d = locations.find((l) => l.gameId === g.id && !l.custom), c = settings[`ss_dir_${g.id}`];
            return <tr key={g.id}><td>{gameTitle(g.id)}</td><td className="mono small">{d?.path ?? "—"} {d && !d.exists && <span className="faint">(not found)</span>}</td><td className="mono small">{c || "—"}</td>
              <td style={{ whiteSpace: "nowrap" }}><Button small onClick={() => choose(`ss_dir_${g.id}`)}>Choose…</Button>{c && <> <Button small variant="quiet" onClick={() => set(`ss_dir_${g.id}`, "")}>Clear</Button></>}</td></tr>;
          })}</tbody></table>
        <p className="faint small" style={{ marginTop: 8 }}>A folder you choose is scanned in addition to the default one. Scanning never changes files.</p>
      </div>
      <div className="ss-box">
        <h3 className="ss-h">Backups and export</h3>
        <dl className="ss-kv wide"><dt>Backup location</dt><dd className="mono small">{info.backupRoot} <Button small variant="quiet" onClick={() => nav("/settings?s=backups")}>Change in Settings</Button></dd></dl>
        <dl className="ss-kv wide"><dt>Default export folder</dt><dd className="mono small">{settings.ss_export_dir || "Ask every time"} <Button small onClick={() => choose("ss_export_dir")}>Choose…</Button>{settings.ss_export_dir && <> <Button small variant="quiet" onClick={() => set("ss_export_dir", "")}>Clear</Button></>}</dd></dl>
        <p className="faint small" style={{ marginTop: 8 }}>Every backup is verified when it is made, and a safety backup is always taken before a restore. These are always on, not options.</p>
      </div>
      <div className="ss-box">
        <h3 className="ss-h">Not available yet</h3>
        <ul className="muted small" style={{ margin: 0, paddingLeft: 18 }}>
          <li>Automatic backups before editing: there is no editing yet, so nothing triggers it.</li>
          <li>Backup retention limits and exporting backup packages.</li>
          <li>Editing confirmation preferences: every future write will ask for confirmation.</li>
        </ul>
        <p className="faint small" style={{ marginTop: 10 }}>Diagnostic logging follows the main ModForge setting: Settings → Advanced.</p>
      </div>
    </div>
  );
}
