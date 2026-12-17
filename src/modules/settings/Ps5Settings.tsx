import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { cloud, consoles as capi, type CloudStatus, type ConsoleModel, type ConsoleRecord } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, Dialog, Empty, Panel, Pill } from "../../components/ui";
import { CloudCard } from "../saves/Overview";
import { msg } from "../studio/shared";

const models: ConsoleModel[] = ["PS5", "PS5 Digital", "PS5 Pro", "unspecified"];
type Tab = "console" | "cloud" | "tools";

function LinkRow({ icon, label, onClick, danger, disabled, note }: { icon: "clock" | "refresh" | "trash" | "saves" | "external"; label: string; onClick: () => void; danger?: boolean; disabled?: boolean; note?: string }) {
  return (
    <button className="ps5-link" onClick={onClick} disabled={disabled} style={danger ? { color: "var(--ember-hot)" } : undefined}>
      <Icon name={icon} size={18} /><span style={{ flex: 1, textAlign: "left" }}>{label}{note && <span className="faint small" style={{ marginLeft: 8 }}>{note}</span>}</span><Icon name="up" size={14} />
    </button>
  );
}

export function Ps5Settings() {
  const nav = useNavigate();
  const { notify, settings, setSetting } = useApp();
  const [tab, setTab] = useState<Tab>("console");
  const [list, setList] = useState<ConsoleRecord[]>([]);
  const [form, setForm] = useState<{ label: string; model: ConsoleModel; note: string }>({ label: "", model: "PS5", note: "" });
  const [del, setDel] = useState<ConsoleRecord | null>(null);
  const [cs, setCs] = useState<CloudStatus | null>(null);
  const [url, setUrl] = useState(settings.cloud_api_url ?? "");
  const load = () => { capi.list().then(setList).catch((e) => notify("error", msg(e))); };
  const check = () => { cloud.status().then(setCs).catch(() => setCs(null)); };
  useEffect(() => { load(); check(); }, []);  // eslint-disable-line react-hooks/exhaustive-deps
  useEffect(() => setUrl(settings.cloud_api_url ?? ""), [settings.cloud_api_url]);

  async function add() {
    try { await capi.add(form.label, form.model, form.note); setForm({ label: "", model: "PS5", note: "" }); load(); notify("ok", "Console saved."); }
    catch (e) { notify("error", msg(e)); }
  }
  async function saveUrl() {
    try { await setSetting("cloud_api_url", url.trim()); check(); notify("ok", url.trim() ? "Save Cloud address saved." : "Save Cloud address cleared."); }
    catch (e) { notify("error", msg(e)); }
  }

  return (
    <div className="stack" style={{ gap: 16 }}>
      <section className="ps5-hero">
        <h2>PS5 &amp; Save Cloud</h2>
        <p>Manage your PS5 console list and ModForge Save Cloud.</p>
      </section>
      <div className="ps5-tabs" role="tablist" aria-label="PS5 and Save Cloud">
        {([["console", "controller", "Console Connection"], ["cloud", "cloud", "Save Cloud"], ["tools", "sliders", "Settings & Tools"]] as const).map(([id, icon, label]) => (
          <button key={id} role="tab" aria-selected={tab === id} className={`ps5-tab ${tab === id ? "on" : ""}`} onClick={() => setTab(id)}><Icon name={icon} size={18} />{label}</button>
        ))}
      </div>

      {tab === "console" && (
        <div className="ps5-grid">
          <Panel title="Console Connection" aside={<Pill>Not connected</Pill>}>
            <p className="muted small" style={{ marginTop: 0 }}>ModForge does not connect to consoles yet, so there is no IP address or port to set. Keep a private list of your consoles here to say which one a save came from. Only the name, model and note you type are stored.</p>
            <div className="stack ps5-form">
              <div><label htmlFor="ps5-nick">Console nickname</label><input id="ps5-nick" className="input" maxLength={60} placeholder="My PS5" value={form.label} onChange={(e) => setForm({ ...form, label: e.target.value })} /></div>
              <div><label htmlFor="ps5-model">Model</label><select id="ps5-model" className="select" value={form.model} onChange={(e) => setForm({ ...form, model: e.target.value as ConsoleModel })}>{models.map((m) => <option key={m}>{m}</option>)}</select></div>
              <div><label htmlFor="ps5-note">Note (optional)</label><input id="ps5-note" className="input" maxLength={300} value={form.note} onChange={(e) => setForm({ ...form, note: e.target.value })} /></div>
              <div><Button variant="primary" disabled={!form.label.trim()} onClick={add}>Save console</Button></div>
            </div>
          </Panel>
          <Panel title="Saved Consoles">
            {list.length === 0 ? <Empty title="No consoles saved">Add one to organise your imported saves.</Empty> : (
              <ul className="list" style={{ margin: 0 }}>{list.map((c) => (
                <li key={c.id} className="list-row row-between"><span><strong>{c.label}</strong><div className="faint small">{c.model}{c.note ? ` · ${c.note}` : ""}</div></span>
                  <Button small variant="quiet" onClick={() => setDel(c)}>Forget</Button></li>
              ))}</ul>
            )}
          </Panel>
        </div>
      )}

      {tab === "cloud" && (
        <div className="ps5-grid">
          <Panel title="ModForge Save Cloud" aside={<Button small onClick={check}>Check Service Status</Button>}>
            <p className="muted small" style={{ marginTop: 0 }}>Cloud processing for PS5 saves. PS5 save processing is not available yet; this only shows whether the service is reachable.</p>
            <CloudCard s={cs} />
          </Panel>
          <Panel title="Service address">
            <p className="muted small" style={{ marginTop: 0 }}>Leave empty to use Save Studio entirely offline. Must be https:// (http:// only for localhost). Only the status is read; no saves are uploaded from here.</p>
            <div className="row" style={{ gap: 8, flexWrap: "wrap" }}>
              <input className="input" aria-label="Save Cloud address" placeholder="https://…" value={url} onChange={(e) => setUrl(e.target.value)} style={{ maxWidth: 360 }} />
              <Button variant="primary" onClick={saveUrl}>Save</Button>
            </div>
          </Panel>
        </div>
      )}

      {tab === "tools" && (
        <Panel title="Connection Management">
          <div className="ps5-links">
            <LinkRow icon="saves" label="Open PS5 Save Manager" onClick={() => nav("/ps5")} />
            <LinkRow icon="clock" label="Transfer history" onClick={() => nav("/ps5")} />
            <LinkRow icon="external" label="Open Save Studio settings" onClick={() => nav("/saves")} />
          </div>
        </Panel>
      )}

      {del && (
        <Dialog title="Forget this console?" onClose={() => setDel(null)} actions={<><Button onClick={() => setDel(null)}>Cancel</Button><Button variant="danger" onClick={async () => { try { await capi.remove(del.id); setDel(null); load(); } catch (e) { notify("error", msg(e)); } }}>Forget</Button></>}>
          <p>Only the label is removed. Your saves and backups are not touched.</p>
        </Dialog>)}
    </div>
  );
}
