import { useState } from "react";
import { installer, studio, type ModRecord, type ProfileApplied, type ProfilePlan, type ProfileView, type StudioContext } from "../../lib/api";
import { plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Empty, ErrorBanner, Panel, Pill, Progress as Bar } from "../../components/ui";
import { msg, useProgress } from "../studio/shared";
import { buildManifest, compareSets, matchManifest, parseManifest } from "../mods/logic";

const stateTone = { installed: "ok", "in-library": "plain", missing: "bad" } as const;
const stateText = { installed: "Installed", "in-library": "In library", missing: "Removed from library" } as const;

/** Named sets of mods for one game. Switching uses the normal install/uninstall engine, one mod at a time, each with its own backup and rollback. */
export function ModProfiles({ ctx, refresh }: { ctx: StudioContext; refresh: () => Promise<void> }) {
  const { notify } = useApp();
  const id = ctx.installation.id;
  const profiles = useLoad(() => installer.profiles(id));
  const mods = useLoad(studio.modList);
  const txns = useLoad(() => installer.profileTxns(id));
  const [edit, setEdit] = useState<{ profile: ProfileView | null; preset?: string } | null>(null);
  const [tool, setTool] = useState<{ kind: "export"; v: ProfileView } | { kind: "import" } | { kind: "compare" } | null>(null);
  const [plan, setPlan] = useState<{ view: ProfileView; plan: ProfilePlan } | null>(null);
  const [result, setResult] = useState<ProfileApplied | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const { p, track } = useProgress();
  const library = (mods.data ?? []).filter((m) => m.gameId === ctx.game.id);
  const enabled = ctx.capabilities.find((c) => c.id === "mod_install")?.support === "experimental";
  const all = profiles.data ?? [];
  const manual = all.filter((x) => !x.automatic), auto = all.filter((x) => x.automatic);

  async function reload() { await profiles.reload(); await mods.reload(); await txns.reload(); await refresh(); }
  async function preview(v: ProfileView) {
    setAck(false); setResult(null);
    try { setPlan({ view: v, plan: await installer.profilePlan(id, v.id) }); } catch (e) { notify("error", msg(e)); }
  }
  async function apply() {
    if (!plan) return;
    setBusy(true);
    try { setResult(await track(() => installer.profileApply(id, plan.plan.planId))); } catch (e) { notify("error", msg(e)); setPlan(null); } finally { setBusy(false); await reload(); }
  }
  async function duplicate(v: ProfileView) {
    try {
      await installer.profileCreate(id, `${v.name} copy`.slice(0, 60), v.note, v.mods.filter((m) => m.state !== "missing").map((m) => m.modId), false);
      await reload(); notify("ok", `Duplicated "${v.name}". Installed mods were not changed.`);
    } catch (e) { notify("error", msg(e)); }
  }
  async function remove(v: ProfileView) {
    try { await installer.profileDelete(v.id); await reload(); notify("ok", `Deleted the profile "${v.name}". Installed mods were not changed.`); } catch (e) { notify("error", msg(e)); }
  }

  const row = (v: ProfileView) => (
    <div className="list-row row-between" key={v.id} style={{ alignItems: "flex-start" }}>
      <div style={{ minWidth: 0 }}>
        <div className="row" style={{ flexWrap: "wrap" }}><span style={{ fontWeight: 600 }}>{v.name}</span>{v.active && <Pill tone="ok">Active</Pill>}{v.automatic && <Pill>Saved automatically: switch to it to go back</Pill>}<span className="faint small">{plural(v.mods.length, "mod")}</span></div>
        {v.note && <div className="muted small">{v.note}</div>}
        <div className="row" style={{ flexWrap: "wrap", gap: 6, marginTop: 6 }}>{v.mods.length === 0 ? <span className="faint small">No mods: the game is left unmodded.</span> : v.mods.map((m) => (
          <span key={m.modId} className="row" style={{ gap: 4 }}><span className="small">{m.name}{m.version ? ` ${m.version}` : ""}</span><Pill tone={stateTone[m.state]}>{stateText[m.state]}</Pill></span>))}</div>
        <div className="faint small" style={{ marginTop: 4 }}>Created {when(v.createdAt)}.{v.lastAppliedAt && ` Last switched to ${when(v.lastAppliedAt)}.`}</div>
      </div>
      <div className="row" style={{ flexWrap: "wrap" }}>
        <Button small variant="primary" disabled={!enabled || v.active} onClick={() => preview(v)}>{v.active ? "In use" : "Switch to this"}</Button>
        {!v.automatic && <Button small onClick={() => setEdit({ profile: v })}>Rename / edit</Button>}
        {!v.automatic && <Button small variant="quiet" onClick={() => duplicate(v)}>Duplicate</Button>}
        <Button small variant="quiet" onClick={() => setTool({ kind: "export", v })}>Export</Button>
        <Button small variant="quiet" onClick={() => remove(v)}>Delete</Button>
      </div>
    </div>
  );

  return (
    <div className="stack">
      {profiles.error && <ErrorBanner message={profiles.error} />}
      <Panel title="Mod profiles" aside={<div className="row"><Button small variant="quiet" onClick={() => setTool({ kind: "compare" })} disabled={manual.length < 2}>Compare</Button><Button small variant="quiet" onClick={() => setTool({ kind: "import" })}>Import manifest</Button><Button variant="primary" onClick={() => setEdit({ profile: null })}>New profile</Button></div>}>
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "76ch" }}>
          A profile is a saved set of mods from your library for this game, such as "Vanilla" or "Police pack". Switching installs and removes mods using the normal installer, so every step is backed up and recorded.
          A switch is all or nothing: ModForge checks everything first, records the current set, applies the changes, verifies the result, and if anything fails it undoes every change and verifies that too. Before each switch the current set is saved so you can go back.
        </p>
        <div className="row" style={{ flexWrap: "wrap", gap: 6, marginBottom: 12 }}><span className="faint small">Start from a name:</span>
          {["Vanilla", "British Police", "American Police", "Realistic Graphics", "Vehicle Packs", "Emergency Response"].map((n) => <Button key={n} small variant="quiet" onClick={() => setEdit({ profile: null, preset: n })}>{n}</Button>)}</div>
        {manual.length === 0 ? <Empty title="No profiles yet">Create one from what is installed now, or pick mods from your library.</Empty> : <div className="list">{manual.map(row)}</div>}
      </Panel>
      {(txns.data ?? []).some((x) => x.state === "rollback_incomplete") && <div className="banner warn"><b>A previous switch could not be fully undone.</b> Review installed mods under Dependencies and the Repair Centre.</div>}
      {(txns.data ?? []).length > 0 && (
        <Panel title="Recent switches">
          <div className="list">{(txns.data ?? []).slice(0, 6).map((x) => (
            <div key={x.id} className="row" style={{ justifyContent: "space-between" }}>
              <span>{x.profileName}<span className="faint small"> · {x.startedAt.replace("T", " ").slice(0, 16)}</span></span>
              <Pill tone={x.state === "committed" ? "ok" : x.state === "rolled_back" ? "plain" : "bad"}>{({ running: "Interrupted", committed: "Completed", rolled_back: "Rolled back", rollback_incomplete: "Recovery incomplete" } as Record<string, string>)[x.state]}</Pill>
            </div>))}</div>
        </Panel>
      )}
      {auto.length > 0 && <Panel title="Saved before switching"><div className="list">{auto.map(row)}</div></Panel>}
      {tool && <ProfileTools ctx={ctx} tool={tool} profiles={manual} library={library} onClose={() => setTool(null)} onImported={async () => { setTool(null); await reload(); }} />}
      {edit && <ProfileEditor ctx={ctx} profile={edit.profile} preset={edit.preset} library={library} onClose={() => setEdit(null)} onSaved={async () => { setEdit(null); await reload(); }} />}
      {plan && (
        <Dialog title={result ? "Switch finished" : `Switch to "${plan.view.name}"`} onClose={busy ? () => undefined : () => setPlan(null)}
          actions={result ? <Button variant="primary" onClick={() => setPlan(null)}>Close</Button> : <><Button variant="quiet" disabled={busy} onClick={() => setPlan(null)}>Cancel</Button>
            <Button variant="primary" disabled={!ack || busy || plan.plan.blockers.length > 0 || plan.plan.steps.length === 0} onClick={apply}>{busy ? "Switching…" : "Switch profile"}</Button></>}>
          <div className="stack" style={{ gap: 12 }}>
            {!result && (
              <>
                <table className="files"><tbody>{plan.plan.checks.map((c) => (
                  <tr key={c.name}><td style={{ width: 70 }}><Pill tone={c.ok ? "ok" : "bad"}>{c.ok ? "Pass" : "Blocked"}</Pill></td>
                    <td style={{ textAlign: "left", color: "var(--text)" }}>{c.name}<div className="faint small">{c.detail}</div></td></tr>))}</tbody></table>
                {plan.plan.blockers.map((b, i) => <div key={i} className="banner warn">{b}</div>)}
                {plan.plan.steps.length === 0 ? <div className="muted">Nothing to change: the installed mods already match this profile.</div> : (
                  <table className="files"><tbody>{plan.plan.steps.map((s) => (
                    <tr key={s.kind + s.modId}><td style={{ width: 90 }}><Pill tone={s.kind === "install" ? "ok" : "warn"}>{s.kind === "install" ? "Install" : "Uninstall"}</Pill></td>
                      <td style={{ textAlign: "left", color: "var(--text)" }}>{s.name}{s.version ? ` ${s.version}` : ""}</td></tr>))}</tbody></table>
                )}
                {plan.plan.unchanged > 0 && <div className="faint small">{plural(plan.plan.unchanged, "mod")} already installed and kept.</div>}
                <div className="faint small">The switch is all or nothing. ModForge records the current set first, applies the changes, then verifies the result. If any step fails it undoes everything it changed and verifies that too. The active profile only changes after the whole switch has succeeded. The current set is also saved as an automatic profile.</div>
                <label className="row" style={{ cursor: "pointer" }}><input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /><span>I have reviewed this and want to switch.</span></label>
                {busy && p && <Bar done={p.doneBytes} total={p.totalBytes} />}
              </>
            )}
            {result && (
              <>
                <div className={`banner ${result.completed ? "" : "warn"}`}>{result.message}</div>
                {!result.completed && !result.recoveryComplete && <div className="banner warn"><b>Recovery is incomplete.</b> Some changes could not be undone. Open Mod Dependencies / Repair and review what is installed before launching the game.</div>}
                {result.verification.length > 0 && <ul className="small faint">{result.verification.map((v, i) => <li key={i}>{v}</li>)}</ul>}
                <table className="files"><tbody>{result.steps.map((s, i) => (
                  <tr key={i}><td style={{ width: 90 }}><Pill tone={s.outcome === "done" ? "ok" : s.outcome === "failed" || s.outcome === "rollback_failed" ? "bad" : "plain"}>{({ done: "Done", failed: "Failed", skipped: "Skipped", rolled_back: "Undone", rollback_failed: "Not undone" } as Record<string, string>)[s.outcome]}</Pill></td>
                    <td style={{ textAlign: "left", color: "var(--text)" }}>{s.kind === "install" ? "Install" : "Uninstall"} {s.name}<div className="faint small">{s.detail}</div></td></tr>))}</tbody></table>
              </>
            )}
          </div>
        </Dialog>
      )}
    </div>
  );
}

function ProfileEditor({ ctx, profile, preset, library, onClose, onSaved }: { ctx: StudioContext; profile: ProfileView | null; preset?: string; library: ModRecord[]; onClose: () => void; onSaved: () => Promise<void> }) {
  const { notify } = useApp();
  const [name, setName] = useState(profile?.name ?? preset ?? "");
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

type Tool = { kind: "export"; v: ProfileView } | { kind: "import" } | { kind: "compare" };

/** Export, import and compare. Built on the existing profile commands: a manifest is plain JSON and importing only ever creates a profile from mods already in your library. */
function ProfileTools({ ctx, tool, profiles, library, onClose, onImported }: { ctx: StudioContext; tool: Tool; profiles: ProfileView[]; library: ModRecord[]; onClose: () => void; onImported: () => Promise<void> }) {
  const { notify } = useApp();
  const [text, setText] = useState("");
  const [a, setA] = useState(profiles[0]?.id ?? "");
  const [b, setB] = useState(profiles[1]?.id ?? "");
  if (tool.kind === "export") {
    const json = JSON.stringify(buildManifest(tool.v.name, tool.v.note, ctx.game.id, tool.v.mods), null, 2);
    return (
      <Dialog title={`Export "${tool.v.name}"`} onClose={onClose} actions={<><Button variant="quiet" onClick={onClose}>Close</Button>
        <Button variant="primary" onClick={() => { void navigator.clipboard?.writeText(json).then(() => notify("ok", "Manifest copied.")).catch(() => notify("error", "Copy was blocked. Select the text and copy it yourself.")); }}>Copy manifest</Button></>}>
        <p className="muted" style={{ marginTop: 0 }}>A manifest lists the profile's mods by name and version. It does not contain the mods themselves, so whoever imports it needs the same mods in their library.</p>
        <textarea className="input" readOnly rows={10} value={json} aria-label="Profile manifest" style={{ width: "100%", fontFamily: "var(--mono, monospace)", fontSize: 12 }} />
      </Dialog>
    );
  }
  if (tool.kind === "compare") {
    const pa = profiles.find((x) => x.id === a), pb = profiles.find((x) => x.id === b);
    const names = (p?: ProfileView) => new Map((p?.mods ?? []).map((m) => [m.modId, `${m.name}${m.version ? ` ${m.version}` : ""}`]));
    const na = names(pa), nb = names(pb);
    const c = compareSets([...na.keys()], [...nb.keys()]);
    const sel = (v: string, set: (s: string) => void, label: string) => <select className="select" aria-label={label} value={v} onChange={(e) => set(e.target.value)}>{profiles.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}</select>;
    return (
      <Dialog title="Compare profiles" onClose={onClose} actions={<Button variant="primary" onClick={onClose}>Close</Button>}>
        <div className="row" style={{ flexWrap: "wrap", marginBottom: 12 }}>{sel(a, setA, "First profile")}<span className="muted">against</span>{sel(b, setB, "Second profile")}</div>
        <div className="stack" style={{ gap: 10 }}>
          <div><strong>Only in {pa?.name}</strong> ({c.onlyA.length}){c.onlyA.length ? <ul style={{ margin: "4px 0" }}>{c.onlyA.map((i) => <li key={i}>{na.get(i)}</li>)}</ul> : <div className="faint small">Nothing.</div>}</div>
          <div><strong>Only in {pb?.name}</strong> ({c.onlyB.length}){c.onlyB.length ? <ul style={{ margin: "4px 0" }}>{c.onlyB.map((i) => <li key={i}>{nb.get(i)}</li>)}</ul> : <div className="faint small">Nothing.</div>}</div>
          <div><strong>In both</strong> ({c.both.length}){c.both.length > 0 && <div className="muted small">{c.both.map((i) => na.get(i)).join(", ")}</div>}</div>
        </div>
      </Dialog>
    );
  }
  const parsed = text.trim() ? parseManifest(text) : null;
  const match = parsed?.ok ? matchManifest(parsed.m, library) : null;
  const wrongGame = parsed?.ok && parsed.m.gameId !== ctx.game.id;
  async function create() {
    if (!parsed?.ok || !match) return;
    try { await installer.profileCreate(ctx.installation.id, parsed.m.name, parsed.m.note, match.present.map((x) => x.id), false); notify("ok", `Imported "${parsed.m.name}".`); await onImported(); } catch (e) { notify("error", msg(e)); }
  }
  return (
    <Dialog title="Import profile manifest" onClose={onClose} actions={<><Button variant="quiet" onClick={onClose}>Cancel</Button>
      <Button variant="primary" disabled={!parsed?.ok || !!wrongGame} onClick={create}>Create profile</Button></>}>
      <p className="muted" style={{ marginTop: 0 }}>Paste a manifest exported from ModForge. Importing creates a profile only; it never installs anything. Mods the manifest lists that are not in your library are left out and listed below.</p>
      <textarea className="input" rows={8} value={text} onChange={(e) => setText(e.target.value)} aria-label="Manifest text" placeholder="Paste manifest JSON" style={{ width: "100%", fontFamily: "var(--mono, monospace)", fontSize: 12 }} />
      {parsed && !parsed.ok && <div className="banner warn" style={{ marginTop: 8 }}>{parsed.reason}</div>}
      {wrongGame && <div className="banner warn" style={{ marginTop: 8 }}>This manifest is for a different game ({parsed.ok ? parsed.m.gameId : ""}). Open Mods Centre for that game to import it.</div>}
      {match && !wrongGame && <div className="stack" style={{ gap: 6, marginTop: 8 }}>
        <div><Pill tone="ok">{plural(match.present.length, "mod")} found in your library</Pill></div>
        {match.absent.length > 0 && <div className="banner warn">Not in your library, so left out: {match.absent.map((x) => `${x.name}${x.version ? ` ${x.version}` : ""}`).join(", ")}. Import them first and edit the profile to add them.</div>}
      </div>}
    </Dialog>
  );
}
