import { useEffect, useMemo, useState } from "react";
import { cloud, consoles as capi, pickFile, saves as api, type CloudStatus, type ConsoleModel, type ConsoleRecord, type SaveEvent } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, Panel, Pill } from "../../components/ui";
import { CloudCard } from "../saves/CloudCard";
import { CloudProcessing } from "../saves/CloudProcessing";
import { IdentPill, msg, useStudio } from "../saves/shared";
import { features, statusLabel, type Status } from "./features";

const tone = (s: Status) => (s === "supported" || s === "tested" ? "ok" : s === "experimental" ? "warn" : s === "research" ? "plain" : "bad") as "ok" | "warn" | "bad" | "plain";
export const FeaturePill = ({ s }: { s: Status }) => <Pill tone={tone(s)}>{statusLabel[s]}</Pill>;

export function FeatureTable() {
  return (
    <table className="fx"><thead><tr><th>Capability</th><th>Status</th><th>Note</th></tr></thead>
      <tbody>{features.map((f) => <tr key={f.label}><td>{f.label}</td><td><FeaturePill s={f.status} /></td><td className="muted small">{f.note}</td></tr>)}</tbody></table>
  );
}

export function Ps5Overview() {
  const { saves, go } = useStudio();
  const [cs, setCs] = useState<CloudStatus | null>(null);
  const [cons, setCons] = useState<ConsoleRecord[]>([]);
  const [events, setEvents] = useState<SaveEvent[]>([]);
  useEffect(() => { cloud.status().then(setCs).catch(() => setCs(null)); capi.list().then(setCons).catch(() => {}); api.history().then(setEvents).catch(() => {}); }, []);
  const ids = useMemo(() => new Set(saves.map((s) => s.id)), [saves]);
  const mine = events.filter((e) => e.saveId && ids.has(e.saveId)).slice(0, 6);
  return (
    <div className="stack">
      <div className="banner warn"><strong>Console connection and PS5 save processing are not available.</strong> You can import a save package you already have and manage, back up and compare it. Nothing on this page has been tested on a real console.</div>
      <div className="split">
        <Panel title="Connection"><div className="row"><Pill>Not connected</Pill></div>
          <p className="muted small" style={{ marginTop: 8 }}>There is no console connection in this build.</p>
          <div className="row" style={{ marginTop: 10 }}><Button onClick={() => go("connect")}>How connecting works</Button></div></Panel>
        <Panel title="Your PS5 data">
          <dl className="kv"><dt>Saves imported</dt><dd>{saves.length}</dd><dt>Consoles listed</dt><dd>{cons.length}</dd><dt>First target game</dt><dd>GTA VI (PS5)</dd></dl>
        </Panel>
      </div>
      <Panel title="ModForge Save Cloud"><CloudCard s={cs} /></Panel>
      <Panel title="Recent activity">{mine.length === 0 ? <p className="muted">Nothing yet.</p> : <ul className="list">{mine.map((e) => <li key={e.id} className="list-row"><span>{e.detail}</span><span className="faint small">{when(e.at)}</span></li>)}</ul>}</Panel>
      <Panel title="What works and what does not"><FeatureTable /></Panel>
    </div>
  );
}

const ladder: [string, boolean][] = [
  ["Not connected", true], ["Searching for console", false], ["Awaiting user action", false], ["Connected", false],
  ["Transfer available", false], ["Transfer in progress", false], ["Transfer completed", false], ["Connection failed", false],
];

export function ConnectPs5() {
  const { reload } = useStudio();
  const { notify } = useApp();
  async function importFile() {
    try { const p = await pickFile(); if (!p) return; const r = await api.import(p, "ps5", null); notify("ok", `Imported ${r.name} as a copy.`); await reload(); }
    catch (e) { notify("error", msg(e)); }
  }
  return (
    <div className="stack">
      <Panel title="Status" aside={<Pill>Research required</Pill>}>
        <ul className="list">{ladder.map(([l, cur]) => (
          <li key={l} className="list-row small"><span>{l}</span>{cur ? <Pill tone="warn">Current</Pill> : <span className="faint">Not implemented</span>}</li>
        ))}</ul>
        <p className="muted small" style={{ marginTop: 8 }}>Only “Not connected” is real. ModForge has no code that finds, pairs with or talks to a console, so it never shows any other state.</p>
      </Panel>
      <Panel title="Why there is no Connect button">
        <p>Sony documents Data Transfer only between consoles and for whole-console USB backups. It publishes no interface that Windows software can use to pair with a PS5 and pull individual saves. ModForge will not invent or reverse an undocumented Sony interface.</p>
        <p className="muted small" style={{ marginTop: 8 }}>Community tools describe their own pairing through the PS5 Data Transfer screen and a remote service. ModForge has not implemented, verified or endorsed that process.</p>
      </Panel>
      <Panel title="Supported alternative today">
        <p>If you already have a PS5 save package (exported through a route you are entitled to use), import it here. ModForge keeps a verified copy, leaves your original alone, and lets you back it up, export it and compare it.</p>
        <div className="row" style={{ marginTop: 10 }}><Button variant="primary" onClick={importFile}>Import a save package…</Button></div>
      </Panel>
      <Panel title="Precautions reported by third-party tools (not verified by ModForge)">
        <ul className="list">
          {["Use a manual save slot rather than the autosave.", "Turn off PS Plus automatic cloud sync before experimenting.", "Do not press the console power button during a transfer.", "Only ever work on copies of saves you can replace.", "Platform terms may restrict modifying saves; account action is possible. You act at your own risk."].map((x) => <li key={x} className="list-row small">{x}</li>)}
        </ul>
      </Panel>
    </div>
  );
}

const models: ConsoleModel[] = ["PS5", "PS5 Digital", "PS5 Pro", "unspecified"];

export function MyConsoles() {
  const { notify } = useApp();
  const { saves } = useStudio();
  const [list, setList] = useState<ConsoleRecord[]>([]);
  const [links, setLinks] = useState<[string, string][]>([]);
  const [edit, setEdit] = useState<{ id: string | null; label: string; model: ConsoleModel; note: string } | null>(null);
  const [del, setDel] = useState<ConsoleRecord | null>(null);
  const load = () => { capi.list().then(setList).catch((e) => notify("error", msg(e))); capi.links().then(setLinks).catch(() => {}); };
  useEffect(load, []);  // eslint-disable-line react-hooks/exhaustive-deps
  async function save() {
    if (!edit) return;
    try { edit.id ? await capi.update(edit.id, edit.label, edit.model, edit.note) : await capi.add(edit.label, edit.model, edit.note); setEdit(null); load(); }
    catch (e) { notify("error", msg(e)); }
  }
  const count = (id: string) => links.filter(([s, c]) => c === id && saves.some((x) => x.id === s)).length;
  return (
    <div className="stack">
      <Panel title="My consoles" aside={<Button variant="primary" onClick={() => setEdit({ id: null, label: "", model: "PS5", note: "" })}>Add console</Button>}>
        <p className="muted small">A private list so you can say which console a save came from. It stores only the label, model and note you type. No connection, serial number or account details.</p>
        {list.length === 0 ? <Empty title="No consoles listed">Add one to organise your imported saves.</Empty> : (
          <ul className="list" style={{ marginTop: 10 }}>{list.map((c) => (
            <li key={c.id} className="list-row"><span><strong>{c.label}</strong> <span className="faint small">{c.model} · {plural(count(c.id), "save")}</span>{c.note && <div className="muted small">{c.note}</div>}</span>
              <span><Button small onClick={() => setEdit({ id: c.id, label: c.label, model: c.model as ConsoleModel, note: c.note })}>Edit</Button>{" "}<Button small variant="quiet" onClick={() => setDel(c)}>Remove</Button></span></li>
          ))}</ul>
        )}
      </Panel>
      {edit && (
        <Dialog title={edit.id ? "Edit console" : "Add console"} onClose={() => setEdit(null)} actions={<><Button onClick={() => setEdit(null)}>Cancel</Button><Button variant="primary" onClick={save}>Save</Button></>}>
          <div className="stack">
            <div><label htmlFor="c-label">Name</label><input id="c-label" className="input" maxLength={60} value={edit.label} onChange={(e) => setEdit({ ...edit, label: e.target.value })} /></div>
            <div><label htmlFor="c-model">Model</label><select id="c-model" className="select" value={edit.model} onChange={(e) => setEdit({ ...edit, model: e.target.value as ConsoleModel })}>{models.map((m) => <option key={m}>{m}</option>)}</select></div>
            <div><label htmlFor="c-note">Note (optional)</label><input id="c-note" className="input" maxLength={300} value={edit.note} onChange={(e) => setEdit({ ...edit, note: e.target.value })} /></div>
          </div>
        </Dialog>
      )}
      {del && (
        <Dialog title="Remove this console?" onClose={() => setDel(null)} actions={<><Button onClick={() => setDel(null)}>Cancel</Button><Button variant="danger" onClick={async () => { try { await capi.remove(del.id); setDel(null); load(); } catch (e) { notify("error", msg(e)); } }}>Remove</Button></>}>
          <p>Only the label is removed. Your saves and backups are not touched.</p>
        </Dialog>
      )}
    </div>
  );
}

export function GameLibrary() {
  const { saves, select, go } = useStudio();
  const [q, setQ] = useState("");
  const rows = [
    { id: "gta6-ps5", name: "Grand Theft Auto VI (PS5)", state: "Adapter present, unverified on real saves", status: "experimental" as Status },
    { id: "gta5-ps5", name: "Grand Theft Auto V (PS5)", state: "Later target, after GTA VI is established", status: "research" as Status },
  ];
  const shown = rows.filter((r) => r.name.toLowerCase().includes(q.toLowerCase()));
  const other = saves.filter((s) => s.gameId !== "gta6-ps5");
  return (
    <div className="stack">
      <Panel><input className="input" aria-label="Search games" placeholder="Search games…" value={q} onChange={(e) => setQ(e.target.value)} /></Panel>
      {shown.map((r) => {
        const mine = saves.filter((s) => s.gameId === r.id);
        return (
          <Panel key={r.id} title={r.name} aside={<FeaturePill s={r.status} />}>
            <p className="muted small">{r.state}. Processing: <Pill tone="bad">Unavailable</Pill></p>
            {mine.length === 0 ? <p className="muted" style={{ marginTop: 8 }}>No saves imported.</p> : (
              <ul className="list" style={{ marginTop: 8 }}>{mine.map((s) => <li key={s.id} className="list-row"><span><span className="mono">{s.name}</span> <span className="faint small">{bytes(s.size)}</span></span><Button small onClick={() => { select(s.id); go("explorer"); }}>Inspect</Button></li>)}</ul>
            )}
          </Panel>
        );
      })}
      {other.length > 0 && !q && <Panel title="Unrecognised packages"><ul className="list">{other.map((s) => <li key={s.id} className="list-row"><span className="mono">{s.name}</span><IdentPill i={s.identified} /></li>)}</ul></Panel>}
    </div>
  );
}

export function Ps5MySaves() {
  const { saves, reload, select, go } = useStudio();
  const { notify } = useApp();
  const [cons, setCons] = useState<ConsoleRecord[]>([]);
  const [links, setLinks] = useState<Record<string, string>>({});
  useEffect(() => { capi.list().then(setCons).catch(() => {}); capi.links().then((l) => setLinks(Object.fromEntries(l))).catch(() => {}); }, []);
  async function assign(id: string, c: string) { try { await capi.link(id, c || null); setLinks({ ...links, [id]: c }); } catch (e) { notify("error", msg(e)); } }
  async function remove(id: string) { try { await api.remove(id); notify("ok", "Removed ModForge’s copy. Your original was not touched."); await reload(); } catch (e) { notify("error", msg(e)); } }
  if (saves.length === 0) return <Empty title="No PS5 saves yet">Import a save package from Connect PS5.</Empty>;
  return (
    <Panel>
      <table className="fx"><thead><tr><th>Name</th><th>Game</th><th>Size</th><th>Check</th><th>Processing</th><th>Console</th><th></th></tr></thead>
        <tbody>{saves.map((s) => (
          <tr key={s.id}><td className="mono">{s.name}</td><td>{s.gameId === "gta6-ps5" ? "GTA VI" : "Unrecognised"}</td><td>{bytes(s.size)}</td>
            <td><IdentPill i={s.identified} /></td><td><Pill tone="bad">Unavailable</Pill></td>
            <td><select className="select" aria-label={`Console for ${s.name}`} value={links[s.id] ?? ""} onChange={(e) => assign(s.id, e.target.value)}><option value="">—</option>{cons.map((c) => <option key={c.id} value={c.id}>{c.label}</option>)}</select></td>
            <td style={{ whiteSpace: "nowrap" }}><Button small onClick={() => { select(s.id); go("explorer"); }}>Inspect</Button> <Button small variant="quiet" onClick={() => remove(s.id)}>Remove</Button></td></tr>
        ))}</tbody></table>
    </Panel>
  );
}

const kindLabel: Record<string, string> = { import: "Import", export: "Export / upload", backup: "Backup", restore: "Restore", remove: "Removed", scan: "Scan" };

export function TransferHistory() {
  const { saves } = useStudio();
  const [events, setEvents] = useState<SaveEvent[]>([]);
  const [kind, setKind] = useState("");
  const [err, setErr] = useState<string | null>(null);
  useEffect(() => { api.history().then(setEvents).catch((e) => setErr(msg(e))); }, []);
  const names = useMemo(() => new Map(saves.map((s) => [s.id, s.name])), [saves]);
  const rows = events.filter((e) => e.saveId && names.has(e.saveId) && (!kind || e.kind === kind));
  return (
    <Panel title="Transfer history" aside={<select className="select" aria-label="Filter" value={kind} onChange={(e) => setKind(e.target.value)}><option value="">All</option>{["import", "export", "backup", "restore", "remove"].map((k) => <option key={k} value={k}>{kindLabel[k]}</option>)}</select>}>
      <p className="muted small">Operations ModForge performed on your PS5 saves. There are no console transfers because console transfer is not implemented.</p>
      {err && <p className="muted">{err}</p>}
      {rows.length === 0 ? <p className="muted" style={{ marginTop: 8 }}>Nothing recorded yet.</p> : (
        <table className="fx" style={{ marginTop: 8 }}><thead><tr><th>When</th><th>Operation</th><th>Save</th><th>Detail</th></tr></thead>
          <tbody>{rows.map((e) => <tr key={e.id}><td>{when(e.at)}</td><td>{kindLabel[e.kind] ?? e.kind}</td><td className="mono">{names.get(e.saveId!)}</td><td className="muted small">{e.detail}</td></tr>)}</tbody></table>
      )}
    </Panel>
  );
}

export function SaveCloudSection() {
  const [cs, setCs] = useState<CloudStatus | null>(null);
  useEffect(() => { cloud.status().then(setCs).catch(() => setCs(null)); }, []);
  return (
    <div className="stack">
      <Panel title="Service status"><CloudCard s={cs} /><p className="faint small" style={{ marginTop: 8 }}>The same /api/v1/status the website uses. Set the address in Settings.</p></Panel>
      <CloudProcessing />
    </div>
  );
}
