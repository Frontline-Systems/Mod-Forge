import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { cloud, consoles as capi, manage, pickImage, type CloudStatus, type ConsoleModel, type ConsoleRecord } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { useArtwork } from "../../lib/artwork";
import { Icon } from "../../components/Icon";
import { Button, Dialog, Empty, Panel, Pill } from "../../components/ui";
import { CloudCard } from "../saves/Overview";
import { msg } from "../studio/shared";

const models: ConsoleModel[] = ["PS5", "PS5 Digital", "PS5 Pro", "unspecified"];
type Tab = "console" | "cloud" | "tools";

const cloudLabel: Record<string, string> = { operational: "Online", degraded: "Degraded", offline: "Offline", maintenance: "Maintenance", not_configured: "Not configured", capability_unavailable: "Unavailable" };
function CloudPill({ s }: { s: string }) {
  return <Pill tone={s === "operational" ? "ok" : s === "degraded" || s === "maintenance" ? "warn" : "plain"}>{cloudLabel[s] ?? s}</Pill>;
}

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
  const { art, reload: reloadArt } = useArtwork();
  const banner = art["ps5-banner"]?.hero;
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
  async function setBanner() {
    try { const p = await pickImage(); if (!p) return; await manage.coverSet("ps5-banner", p); reloadArt(); } catch (e) { notify("error", msg(e)); }
  }
  async function clearBanner() { try { await manage.coverClear("ps5-banner"); reloadArt(); } catch (e) { notify("error", msg(e)); } }
  async function saveUrl() {
    try { await setSetting("cloud_api_url", url.trim()); check(); notify("ok", url.trim() ? "Save Cloud address saved." : "Save Cloud address cleared."); }
    catch (e) { notify("error", msg(e)); }
  }

  return (
    <div className="stack" style={{ gap: 16 }}>
      <section className="ps5-hero" style={banner ? { backgroundImage: `linear-gradient(90deg, rgba(8,14,30,.92) 30%, rgba(8,14,30,.2)), url(${banner})`, backgroundSize: "cover", backgroundPosition: "right center" } : undefined}>
        <span className="ps5-hero-icon"><Icon name="controller" size={54} /></span>
        <div><h2>PS5 &amp; Save Cloud</h2><p>Manage your PS5 console list and ModForge Save Cloud.</p></div>
        {!banner && <svg className="ps5-hero-art" viewBox="0 0 240 120" aria-hidden="true">
          <path d="M60 30h120a40 40 0 0 1 39 31l8 38a22 22 0 0 1-38 18l-16-20H67l-16 20a22 22 0 0 1-38-18l8-38a40 40 0 0 1 39-31z" fill="none" stroke="rgba(120,170,255,.45)" strokeWidth="2.5" />
          <circle cx="86" cy="68" r="12" fill="none" stroke="rgba(120,170,255,.35)" strokeWidth="2" />
          <circle cx="154" cy="68" r="12" fill="none" stroke="rgba(120,170,255,.35)" strokeWidth="2" />
          <path d="M120 48v20M110 58h20" stroke="rgba(120,170,255,.35)" strokeWidth="2" strokeLinecap="round" />
        </svg>}
        <div className="ps5-hero-actions"><Button small variant="quiet" onClick={setBanner}>{banner ? "Change banner image" : "Set banner image"}</Button>{banner && <Button small variant="quiet" onClick={clearBanner}>Remove</Button>}</div>
      </section>
      <div className="ps5-tabs" role="tablist" aria-label="PS5 and Save Cloud">
        {([["console", "controller", "Console Connection"], ["cloud", "cloud", "Save Cloud"], ["tools", "sliders", "Settings & Tools"]] as const).map(([id, icon, label]) => (
          <button key={id} role="tab" aria-selected={tab === id} className={`ps5-tab ${tab === id ? "on" : ""}`} onClick={() => setTab(id)}><Icon name={icon} size={18} />{label}</button>
        ))}
      </div>

      {tab === "console" && (
        <div className="ps5-2x2">
          <Panel icon="controller" title="Console Connection" aside={<Pill>Not connected</Pill>}>
            <p className="muted small" style={{ marginTop: 0 }}>ModForge cannot connect to a console yet, so the address and connection options below are switched off. Keep a private list of your consoles to say which one a save came from.</p>
            <div className="stack ps5-form">
              <div><label htmlFor="ps5-nick">Console nickname</label><input id="ps5-nick" className="input" maxLength={60} placeholder="My PS5" value={form.label} onChange={(e) => setForm({ ...form, label: e.target.value })} /></div>
              <div className="ps5-two">
                <div><label htmlFor="ps5-ip">PS5 IP address</label><input id="ps5-ip" className="input" disabled placeholder="Not used yet" title="Console connection is not available yet" /></div>
                <div><label htmlFor="ps5-port">Connection port</label><input id="ps5-port" className="input" disabled placeholder="Not used yet" title="Console connection is not available yet" /></div>
              </div>
              <div><label htmlFor="ps5-model">Model</label><select id="ps5-model" className="select" value={form.model} onChange={(e) => setForm({ ...form, model: e.target.value as ConsoleModel })}>{models.map((m) => <option key={m}>{m}</option>)}</select></div>
              <div><label htmlFor="ps5-note">Note (optional)</label><input id="ps5-note" className="input" maxLength={300} value={form.note} onChange={(e) => setForm({ ...form, note: e.target.value })} /></div>
              <label className="ps5-check off"><input type="checkbox" disabled />Remember console settings <span className="faint small">(needs connection support)</span></label>
              <label className="ps5-check off"><input type="checkbox" disabled />Automatically reconnect when supported</label>
              <div className="row" style={{ gap: 10 }}>
                <Button disabled title="Console connection is not available yet">Test Connection</Button>
                <Button variant="primary" disabled={!form.label.trim()} onClick={add}>Save Settings</Button>
              </div>
            </div>
          </Panel>
          <Panel icon="layers" title="Saved Consoles" aside={<span className="faint small">Your saved PS5 consoles</span>}>
            {list.length === 0 ? <Empty title="No consoles saved">Fill in a nickname and press Save Settings.</Empty> : (
              <ul className="list" style={{ margin: 0 }}>{list.map((c) => (
                <li key={c.id} className="list-row row-between"><span><strong>{c.label}</strong><div className="faint small">{c.model}{c.note ? ` · ${c.note}` : ""}</div><div className="faint small">● Not connected</div></span>
                  <Button small variant="quiet" onClick={() => setDel(c)}>Forget</Button></li>
              ))}</ul>
            )}
            <div style={{ marginTop: 12 }}><Button onClick={() => document.getElementById("ps5-nick")?.focus()}><Icon name="plus" size={16} />Add Console</Button></div>
          </Panel>
          <Panel icon="cloud" title="ModForge Save Cloud" aside={<span className="faint small">Cloud processing for PS5 saves</span>}>
            <div className="list">
              <div className="list-row row-between"><span>API Status</span>{cs ? <CloudPill s={cs.state} /> : <span className="muted">Checking…</span>}</div>
              <div className="list-row row-between"><span>Processing Service</span>{cs?.status?.components?.processing ? <CloudPill s={cs.status.components.processing} /> : <span className="muted">Not reported</span>}</div>
              <div className="list-row row-between"><span>Workers Online</span>{cs?.status?.workers?.total != null ? <span>{cs.status.workers.online ?? 0} / {cs.status.workers.total}</span> : <span className="muted">Not reported</span>}</div>
            </div>
            {cs?.message && <p className="muted small">{cs.message}</p>}
            <div style={{ marginTop: 10 }}><Button onClick={check}><Icon name="refresh" size={16} />Check Service Status</Button></div>
          </Panel>
          <Panel icon="wrench" title="Connection Management" aside={<span className="faint small">Diagnostics and other options</span>}>
            <div className="ps5-links">
              <LinkRow icon="clock" label="Connection History" note="Not available yet" disabled onClick={() => {}} />
              <LinkRow icon="refresh" label="Connection Diagnostics" note="Not available yet" disabled onClick={() => {}} />
              <LinkRow icon="refresh" label="Reset Connection Settings" onClick={() => setForm({ label: "", model: "PS5", note: "" })} />
              <LinkRow icon="trash" label="Forget Saved Console" danger disabled={list.length === 0} onClick={() => list[0] && setDel(list[0])} />
            </div>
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
        <Panel icon="wrench" title="Connection Management">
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
