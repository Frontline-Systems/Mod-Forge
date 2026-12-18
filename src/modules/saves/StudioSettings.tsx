import { useEffect, useState } from "react";
import { saves as api, cloud } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { useLoad } from "../../lib/useLoad";
import { Button, Panel } from "../../components/ui";
import { CloudCard } from "./CloudCard";
import { msg } from "./shared";

export function StudioSettings() {
  const { settings, setSetting, notify } = useApp();
  const { data: paths } = useLoad(api.paths);
  const { data: cs, reload } = useLoad(cloud.status);
  const [url, setUrl] = useState(settings.cloud_api_url ?? "");
  useEffect(() => setUrl(settings.cloud_api_url ?? ""), [settings.cloud_api_url]);
  async function save() {
    try { await setSetting("cloud_api_url", url.trim()); await reload(); notify("ok", url.trim() ? "Save Cloud address saved." : "Save Cloud address cleared."); }
    catch (e) { notify("error", msg(e)); }
  }
  return (
    <div className="stack">
      <Panel title="ModForge Save Cloud">
        <p className="muted small">Leave empty to use Save Studio entirely offline. Must be https:// (http:// only for localhost). Only this status is read; no saves are uploaded from here.</p>
        <div className="row" style={{ margin: "10px 0" }}>
          <input className="input" aria-label="Save Cloud API address" placeholder="https://…" value={url} onChange={(e) => setUrl(e.target.value)} style={{ flex: 1 }} />
          <Button variant="primary" onClick={save}>Save</Button><Button onClick={() => reload()}>Check now</Button>
        </div>
        <CloudCard s={cs} />
      </Panel>
      <Panel title="Storage">
        <dl className="kv"><dt>Imported copies</dt><dd className="mono small">{paths?.importsRoot ?? "…"}</dd><dt>Backups</dt><dd className="mono small">{paths?.backupRoot ?? "…"}</dd></dl>
        <p className="faint small">Change the backup location in the main Settings page.</p>
      </Panel>
    </div>
  );
}
