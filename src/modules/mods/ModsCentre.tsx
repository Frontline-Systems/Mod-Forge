import { useEffect, useState } from "react";
import { Link, Navigate, useNavigate, useParams } from "react-router-dom";
import { installer, studio, type StudioContext } from "../../lib/api";
import { bytes, plural, when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { Icon, type IconName } from "../../components/Icon";
import { Button, Empty, ErrorBanner, Panel, Pill } from "../../components/ui";
import { CompatChecker, Conflicts, ImportPanel, Library, Updates } from "../installer/ModInstaller";
import { ModProfiles } from "../installer/ModProfiles";
import { InstallationFrame } from "../installer/shared";
import { ModHistory } from "./History";
import { useDepScan, isProblem } from "./data";
import { Workspace } from "./Workspace";
import { ModsSettings } from "./ModsSettings";
import { opCategory } from "./logic";
import "./mods.css";

export const SECTIONS: { id: string; label: string; icon: IconName }[] = [
  { id: "overview", label: "Overview", icon: "home" },
  { id: "my-mods", label: "My Mods", icon: "layers" },
  { id: "install", label: "Install Mods", icon: "plus" },
  { id: "workspace", label: "Mod Workspace", icon: "folder" },
  { id: "profiles", label: "Mod Profiles", icon: "profiles" },
  { id: "dependencies", label: "Dependencies", icon: "wrench" },
  { id: "conflicts", label: "Conflicts", icon: "info" },
  { id: "updates", label: "Updates", icon: "refresh" },
  { id: "history", label: "Installation History", icon: "clock" },
  { id: "settings", label: "Settings", icon: "gear" },
];

/** One place for everything about mods. Each section reuses the component that already did the job; there is a single install engine. */
export function ModsCentre() {
  const { section } = useParams();
  const nav = useNavigate();
  const known = SECTIONS.some((s) => s.id === section);
  if (!known) return <Navigate to="/mods/overview" replace />;
  return (
    <InstallationFrame title="Mods Centre" lede="Install, organise, update and repair mods for each game in one place. Every change is previewed, confirmed, backed up and recorded.">
      {(ctx, refresh) => (
        <div className="mc">
          <nav className="mc-nav" aria-label="Mods Centre">
            {SECTIONS.map((s) => (
              <button key={s.id} className={`mc-item ${s.id === section ? "on" : ""}`} aria-current={s.id === section ? "page" : undefined} onClick={() => nav(`/mods/${s.id}`)}>
                <Icon name={s.icon} size={16} /><span>{s.label}</span>
              </button>))}
          </nav>
          <div className="mc-body stack">
            <Section id={section!} ctx={ctx} refresh={refresh} go={(s) => nav(`/mods/${s}`)} />
          </div>
        </div>
      )}
    </InstallationFrame>
  );
}

function Section({ id, ctx, refresh, go }: { id: string; ctx: StudioContext; refresh: () => Promise<void>; go: (s: string) => void }) {
  switch (id) {
    case "overview": return <Overview ctx={ctx} go={go} />;
    case "my-mods": return <Library ctx={ctx} refresh={refresh} installedOnly={false} />;
    case "install": return <ImportPanel ctx={ctx} go={() => go("my-mods")} />;
    case "workspace": return <Workspace ctx={ctx} refresh={refresh} />;
    case "profiles": return <ModProfiles ctx={ctx} refresh={refresh} />;
    case "dependencies": return <Dependencies ctx={ctx} />;
    case "conflicts": return <Conflicts ctx={ctx} />;
    case "updates": return <Updates ctx={ctx} />;
    case "history": return <ModHistory ctx={ctx} />;
    default: return <ModsSettings ctx={ctx} />;
  }
}

// ------------------------------------------------------------------ overview
function Stat({ label, value, sub, tone, onClick }: { label: string; value: string; sub?: string; tone?: "ok" | "warn" | "bad"; onClick?: () => void }) {
  return (
    <button className={`mc-stat ${tone ?? ""}`} onClick={onClick} disabled={!onClick}>
      <span className="v">{value}</span><span className="l">{label}</span>{sub && <span className="s">{sub}</span>}
    </button>
  );
}

function Overview({ ctx, go }: { ctx: StudioContext; go: (s: string) => void }) {
  const id = ctx.installation.id;
  const mods = useLoad(studio.modList);
  const profiles = useLoad(() => installer.profiles(id));
  const updates = useLoad(() => installer.updates(id));
  const conflicts = useLoad(() => installer.conflicts(id));
  const ops = useLoad(() => studio.operations(100));
  const { scan } = useDepScan(ctx);
  const mine = (mods.data ?? []).filter((m) => m.gameId === ctx.game.id);
  const installed = mine.filter((m) => m.installed);
  const library = mine.filter((m) => !m.installed);
  const active = (profiles.data ?? []).find((p) => p.active && !p.automatic);
  const ws = ctx.modsFolder;
  const wsCap = ctx.capabilities.find((c) => c.id === "mods_folder");
  const missing = scan ? scan.rows.filter(isProblem) : null;
  const storage = mine.reduce((n, m) => n + m.totalBytes, 0) + (ws?.managedBytes ?? 0);
  const recent = (ops.data ?? []).filter((o) => o.gameId === ctx.game.id && opCategory(o.kind)).slice(0, 5);
  const adapters = useLoad(installer.adapters);
  const adapter = adapters.data?.find((a) => a.gameId === ctx.game.id);
  const blocking = (conflicts.data ?? []).filter((c) => c.severity === "blocking").length;
  const err = mods.error ?? profiles.error ?? updates.error ?? conflicts.error;

  return (
    <div className="stack">
      {err && <ErrorBanner message={err} />}
      {adapter && adapter.status === "unavailable" && <div className="banner warn"><strong>{ctx.game.name}: installing is not available yet.</strong> {adapter.reason}</div>}
      <div className="mc-stats">
        <Stat label="Installed mods" value={String(installed.length)} sub={`for ${ctx.game.name}`} onClick={() => go("my-mods")} />
        <Stat label="Downloaded, not installed" value={String(library.length)} sub="in your library" onClick={() => go("my-mods")} />
        <Stat label="Active profile" value={active?.name ?? "None"} sub={active ? plural(active.mods.length, "mod") : "no profile in use"} onClick={() => go("profiles")} />
        <Stat label="Mod workspace" value={ws?.exists ? "Ready" : wsCap?.support === "experimental" ? "Not created" : "Unavailable"} sub={ws?.exists ? `${plural(ws.managedFiles, "file")}, ${bytes(ws.managedBytes)}` : undefined} tone={ws?.exists ? "ok" : undefined} onClick={() => go("workspace")} />
        <Stat label="Updates available" value={updates.data ? String(updates.data.length) : "…"} sub="newer versions in your library" tone={updates.data?.length ? "warn" : undefined} onClick={() => go("updates")} />
        <Stat label="Conflicts" value={conflicts.data ? String(conflicts.data.length) : "…"} sub={blocking ? `${blocking} blocking` : "none blocking"} tone={blocking ? "bad" : conflicts.data?.length ? "warn" : undefined} onClick={() => go("conflicts")} />
        <Stat label="Missing dependencies" value={missing ? String(missing.length) : "…"} sub={scan?.failed ? `${scan.failed} mod(s) unreadable` : "required, not met"} tone={missing?.length ? "bad" : undefined} onClick={() => go("dependencies")} />
        <Stat label="Storage used" value={bytes(storage)} sub="library plus workspace copies" />
      </div>
      <div className="mc-cols">
        <Panel title="Quick actions">
          <div className="mc-actions">
            <Button variant="primary" onClick={() => go("install")}><Icon name="plus" size={16} /> Install Mod</Button>
            <Button onClick={() => go("workspace")} disabled={wsCap?.support !== "experimental"} title={wsCap?.support !== "experimental" ? wsCap?.note : undefined}><Icon name="folder" size={16} /> Create Mods Folder</Button>
            <Button onClick={() => go("profiles")}><Icon name="profiles" size={16} /> Create Profile</Button>
            <Button onClick={() => go("conflicts")}><Icon name="info" size={16} /> Check Conflicts</Button>
            <Button onClick={() => go("workspace")}><Icon name="folder" size={16} /> Open Mod Workspace</Button>
          </div>
        </Panel>
        <Panel title="Recent activity" aside={<Button small variant="quiet" onClick={() => go("history")}>All history</Button>}>
          {recent.length === 0 ? <Empty title="Nothing yet">Installs, uninstalls, repairs and workspace changes show up here.</Empty> : (
            <div className="list">{recent.map((o) => (
              <div className="list-row" key={o.id}><div className="row" style={{ flexWrap: "wrap" }}><strong>{o.summary}</strong><Pill tone={o.status === "succeeded" ? "ok" : o.status === "failed" ? "bad" : "warn"}>{o.status.replace("_", " ")}</Pill></div>
                <div className="faint small">{when(o.startedAt)}</div></div>))}</div>)}
        </Panel>
      </div>
      <div className="faint small">Every figure above is read from this installation's recorded state. Nothing is estimated.</div>
    </div>
  );
}

// ------------------------------------------------------------------ dependencies
const stateText = { satisfied: "Met", "too-old": "Version too old", "not-installed": "In library, not installed", missing: "Missing" } as const;
const runtimeLike = /asi|loader|runtime|dinput8|modforge/i;

function Dependencies({ ctx }: { ctx: StudioContext }) {
  const { scan, busy, reload } = useDepScan(ctx);
  const [open, setOpen] = useState<string | null>(null);
  useEffect(() => { setOpen(null); }, [ctx.installation.id]);
  return (
    <div className="stack">
      <Panel title="Dependencies" aside={<Button small variant="quiet" onClick={() => void reload()}>{busy ? "Scanning…" : "Scan again"}</Button>}>
        <p className="muted" style={{ margin: "0 0 12px", maxWidth: "74ch" }}>Requirements that your mods declare for {ctx.game.name}, matched against what is installed. Requirements come from each package's own metadata: they are the author's claims, and ModForge only compares names and versions.</p>
        {!scan ? <div className="muted">Reading mod requirements…</div> : scan.rows.length === 0 ? <Empty title="No requirements declared">None of your {ctx.game.name} mods declare a dependency.</Empty> : (
          <div className="list">{scan.rows.map((r) => (
            <div className="list-row" key={r.name} style={{ display: "block" }}>
              <div className="row-between" style={{ alignItems: "flex-start" }}>
                <div className="row" style={{ flexWrap: "wrap" }}>
                  <Pill tone={r.state === "satisfied" ? "ok" : r.optional ? "plain" : "bad"}>{stateText[r.state]}</Pill>
                  <strong>{r.name}{r.minVersion && ` ${r.minVersion}+`}</strong>{r.optional && <span className="faint small">optional</span>}
                  <span className="faint small">needed by {plural(r.requiredBy.length, "mod")}</span>
                </div>
                <Button small variant="quiet" onClick={() => setOpen(open === r.name ? null : r.name)}>{open === r.name ? "Hide" : "Details"}</Button>
              </div>
              {open === r.name && (
                <div className="stack" style={{ gap: 8, marginTop: 10 }}>
                  <div><span className="faint small">Required by: </span>{r.requiredBy.map((m) => <span key={m.id} className="mc-chip">{m.name}{m.installed ? "" : " (not installed)"}</span>)}</div>
                  {r.found && <div className="small">Found: {r.found.name} {r.found.version ?? ""}</div>}
                  <div className="small"><strong>How to resolve: </strong>{r.state === "satisfied" ? "Nothing to do." : r.state === "not-installed" ? "It is in your library. Install it from My Mods." : r.state === "too-old" ? "Install a newer version. If you have one in your library, check Updates." : "Import a package that provides it, then install it from Install Mods."}</div>
                  {r.notes.map((n) => <div key={n} className="banner">Package author's note: {n}</div>)}
                  <div className="faint small">Official source link: not recorded. Packages do not carry a verified source, and ModForge does not guess one.</div>
                  {runtimeLike.test(r.name) && <div className="small">This looks like a runtime component. <Link to="/runtime" style={{ color: "var(--ember-hot)" }}>Runtime Centre</Link> manages the ASI loader and the ModForge Runtime.</div>}
                </div>)}
            </div>))}</div>)}
        {scan && scan.failed > 0 && <div className="banner warn" style={{ marginTop: 10 }}>{plural(scan.failed, "mod")} could not be read, so their requirements are not shown.</div>}
      </Panel>
      <CompatChecker ctx={ctx} />
    </div>
  );
}
