import { useState } from "react";
import { installer, studio, type ModRecord, type ProfileApplied, type ProfilePlan, type ProfileView, type StudioContext } from "../../lib/api";
import { plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill, Progress as Bar } from "../../components/ui";
import { msg, useProgress } from "../studio/shared";

const stateTone = { installed: "ok", "in-library": "plain", missing: "bad" } as const;
const stateText = { installed: "Installed", "in-library": "In library", missing: "Removed from library" } as const;

/** Named sets of mods for one game. Switching uses the normal install/uninstall engine, one mod at a time, each with its own backup and rollback. */
export function ModProfiles({ ctx, refresh }: { ctx: StudioContext; refresh: () => Promise<void> }) {
  const { notify } = useApp();
  const id = ctx.installation.id;
  const profiles = useLoad(() => installer.profiles(id));
  const mods = useLoad(studio.modList);
  const [edit, setEdit] = useState<{ profile: ProfileView | null } | null>(null);
  const [plan, setPlan] = useState<{ view: ProfileView; plan: ProfilePlan } | null>(null);
  const [result, setResult] = useState<ProfileApplied | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const { p, track } = useProgress();
  const library = (mods.data ?? []).filter((m) => m.gameId === ctx.game.id);
  const enabled = ctx.capabilities.find((c) => c.id === "mod_install")?.support === "experimental";
  const all = profiles.data ?? [];
  const manual = all.filter((x) => !x.automatic), auto = all.filter((x) => x.automatic);

  async function reload() { await profiles.reload(); await mods.reload(); await refresh(); }
  async function preview(v: ProfileView) {
    setAck(false); setResult(null);
    try { setPlan({ view: v, plan: await installer.profilePlan(v.id) }); } catch (e) { notify("error", msg(e)); }
  }
  async function apply() {
    if (!plan) return;
    setBusy(true);
    try { setResult(await track(() => installer.profileApply(id, plan.plan.planId))); } catch (e) { notify("error", msg(e)); setPlan(null); } finally { setBusy(false); await reload(); }
  }
  async function remove(v: ProfileView) {
    try { await installer.profileDelete(v.id); await reload(); notify("ok", `Deleted the profile "${v.name}". Installed mods were not changed.`); } catch (e) { notify("error", msg(e)); }
  }

  const row = (v: ProfileView) => (
    <div className="list-row row-between" key={v.id} style={{ alignItems: "flex-start" }}>
      <div style={{ minWidth: 0 }}>
        <div className="row" style={{ flexWrap: "wrap" }}><span style={{ fontWeight: 600 }}>{v.name}</span>{v.active && <Pill tone="ok">Active</Pill>}{v.automatic && <Pill>Saved automatically</Pill>}<span className="faint small">{plural(v.mods.length, "mod")}</span></div>
        {v.note && <div className="muted small">{v.note}</div>}
        <div className="row" style={{ flexWrap: "wrap", gap: 6, marginTop: 6 }}>{v.mods.length === 0 ? <span className="faint small">No mods: the game is left unmodded.</span> : v.mods.map((m) => (
          <span key={m.modId} className="row" style={{ gap: 4 }}><span className="small">{m.name}{m.version ? ` ${m.version}` : ""}</span><Pill tone={stateTone[m.state]}>{stateText[m.state]}</Pill></span>))}</div>
        <div className="faint small" style={{ marginTop: 4 }}>Created {when(v.createdAt)}.{v.lastAppliedAt && ` Last switched to ${when(v.lastAppliedAt)}.`}</div>
      </div>
      <div className="row" style={{ flexWrap: "wrap" }}>
        <Button small variant="primary" disabled={!enabled || v.active} onClick={() => preview(v)}>{v.active ? "In use" : "Switch to this"}</Button>
        {!v.automatic && <Button small onClick={() => setEdit({ profile: v })}>Edit</Button>}
        <Button small variant="quiet" onClick={() => remove(v)}>Delete</Button>
      </div>
    </div>
  );

  return (
    <div className="stack">
      {profiles.error && <ErrorBanner message={profiles.error} />}
      <Panel title="Mod profiles" aside={<Button variant="primary" onClick={() => setEdit({ profile: null })}>New profile</Button>}>
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "76ch" }}>
          A profile is a saved set of mods from your library for this game, such as "Vanilla" or "Police pack". Switching installs and removes mods one at a time using the normal installer, so every step is backed up, verified and can roll back.
          A switch is not one single all-or-nothing change: if a step fails, the steps already finished stay, the failed step is undone, and the rest are skipped. Before each switch the current set is saved so you can go back.
        </p>
        {manual.length === 0 ? <Empty title="No profiles yet">Create one from what is installed now, or pick mods from your library.</Empty> : <div className="list">{manual.map(row)}</div>}
      </Panel>
      {auto.length > 0 && <Panel title="Saved before switching"><div className="list">{auto.map(row)}</div></Panel>}
      {edit && <ProfileEditor ctx={ctx} profile={edit.profile} library={library} onClose={() => setEdit(null)} onSaved={async () => { setEdit(null); await reload(); }} />}
      {plan && (
        <Dialog title={result ? "Switch finished" : `Switch to "${plan.view.name}"`} onClose={busy ? () => undefined : () => setPlan(null)}
          actions={result ? <Button variant="primary" onClick={() => setPlan(null)}>Close</Button> : <><Button variant="quiet" disabled={busy} onClick={() => setPlan(null)}>Cancel</Button>
            <Button variant="primary" disabled={!ack || busy || plan.plan.blockers.length > 0 || plan.plan.steps.length === 0} onClick={apply}>{busy ? "Switching…" : "Switch profile"}</Button></>}>
          <div className="stack" style={{ gap: 12 }}>
            {!result && (
              <>
                {plan.plan.blockers.map((b, i) => <div key={i} className="banner warn">{b}</div>)}
                {plan.plan.steps.length === 0 ? <div className="muted">Nothing to change: the installed mods already match this profile.</div> : (
                  <table className="files"><tbody>{plan.plan.steps.map((s) => (
                    <tr key={s.kind + s.modId}><td style={{ width: 90 }}><Pill tone={s.kind === "install" ? "ok" : "warn"}>{s.kind === "install" ? "Install" : "Uninstall"}</Pill></td>
                      <td style={{ textAlign: "left", color: "var(--text)" }}>{s.name}{s.version ? ` ${s.version}` : ""}</td></tr>))}</tbody></table>
                )}
                {plan.plan.unchanged > 0 && <div className="faint small">{plural(plan.plan.unchanged, "mod")} already installed and kept.</div>}
                <div className="faint small">Each install is checked again when it runs (compatibility, requirements, conflicts, free space). Uninstalls put original files back. The current set is saved first as an automatic profile.</div>
                <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to switch.</span></label>
                {busy && p && <Bar done={p.doneBytes} total={p.totalBytes} />}
              </>
            )}
            {result && (
              <>
                <div className={`banner ${result.completed ? "" : "warn"}`}>{result.message}</div>
                <table className="files"><tbody>{result.steps.map((s, i) => (
                  <tr key={i}><td style={{ width: 90 }}><Pill tone={s.outcome === "done" ? "ok" : s.outcome === "failed" ? "bad" : "plain"}>{s.outcome === "done" ? "Done" : s.outcome === "failed" ? "Failed" : "Skipped"}</Pill></td>
                    <td style={{ textAlign: "left", color: "var(--text)" }}>{s.kind === "install" ? "Install" : "Uninstall"} {s.name}<div className="faint small">{s.detail}</div></td></tr>))}</tbody></table>
              </>
            )}
          </div>
        </Dialog>
      )}
    </div>
  );
}

function ProfileEditor({ ctx, profile, library, onClose, onSaved }: { ctx: StudioContext; profile: ProfileView | null; library: ModRecord[]; onClose: () => void; onSaved: () => Promise<void> }) {
  const { notify } = useApp();
  const [name, setName] = useState(profile?.name ?? "");
  const [note, setNote] = useState(profile?.note ?? "");
  const [picked, setPicked] = useState<Set<string>>(new Set(profile?.mods.filter((m) => m.state !== "missing").map((m) => m.modId) ?? []));
  const [busy, setBusy] = useState(false);
  const toggle = (id: string) => setPicked((s) => { const n = new Set(s); if (n.has(id)) n.delete(id); else n.add(id); return n; });
  async function save(fromInstalled: boolean) {
    setBusy(true);
    try {
      if (profile) await installer.profileEdit(profile.id, name, note, [...picked]);
      else await installer.profileCreate(ctx.installation.id, name, note, [...picked], fromInstalled);
      await onSaved();
    } catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  return (
    <Dialog title={profile ? `Edit "${profile.name}"` : "New profile"} onClose={busy ? () => undefined : onClose}
      actions={<><Button variant="quiet" disabled={busy} onClick={onClose}>Cancel</Button>
        {!profile && <Button disabled={busy || !name.trim()} onClick={() => save(true)} title="Saves exactly the mods installed right now">Save what is installed now</Button>}
        <Button variant="primary" disabled={busy || !name.trim()} onClick={() => save(false)}>{profile ? "Save changes" : "Create from selection"}</Button></>}>
      <div className="stack" style={{ gap: 12 }}>
        <div className="field"><label htmlFor="pf-name">Name</label><input id="pf-name" className="input" maxLength={60} value={name} onChange={(e) => setName(e.target.value)} /></div>
        <div className="field"><label htmlFor="pf-note">Note (optional)</label><input id="pf-note" className="input" maxLength={300} value={note} onChange={(e) => setNote(e.target.value)} /></div>
        <div><div style={{ fontWeight: 600, marginBottom: 6 }}>Mods in this profile</div>
          {library.length === 0 ? <div className="muted">Your library has no mods for this game yet. Import some first, or save an empty profile for a clean game.</div> : (
            <div className="list" style={{ maxHeight: "30vh", overflow: "auto" }}>{library.map((m) => (
              <label key={m.id} className="list-row row" style={{ cursor: "pointer" }}><input type="checkbox" checked={picked.has(m.id)} onChange={() => toggle(m.id)} />
                <span>{m.name}{m.version ? ` ${m.version}` : ""}</span>{m.installed && <Pill tone="ok">Installed</Pill>}</label>))}</div>)}</div>
      </div>
    </Dialog>
  );
}
