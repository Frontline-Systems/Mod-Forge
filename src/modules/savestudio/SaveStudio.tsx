import { useCallback, useEffect, useRef, useState, type ReactNode } from "react";
import { saves as api, type GameCapabilities, type SaveBackupEntry, type SaveLocation, type SaveRecord } from "../../lib/api";
import { useApp } from "../../app/AppContext";
import { ErrorBanner } from "../../components/ui";
import { Icon, type IconName } from "../../components/Icon";
import { Ctx, msg, type Section } from "./ctx";
import { Overview } from "./Overview";
import { Library } from "./Library";
import { MySaves } from "./MySaves";
import { Editor, Vehicle, World } from "./Workspaces";
import { CharacterStudio } from "./CharacterStudio";
import { Explorer } from "./Explorer";
import { Compare } from "./Compare";
import { BackupManager, RestoreCentre } from "./Backups";
import { ImportExport } from "./ImportExport";
import { StudioSettings } from "./Settings";

const NAV: { id: Section; label: string; icon: IconName }[] = [
  { id: "overview", label: "Overview", icon: "home" },
  { id: "library", label: "Game Library", icon: "gamepad" },
  { id: "saves", label: "My Saves", icon: "layers" },
  { id: "editor", label: "Save Editor", icon: "sliders" },
  { id: "character", label: "Character Studio", icon: "profiles" },
  { id: "vehicle", label: "Vehicle Studio", icon: "wrench" },
  { id: "world", label: "World & Progression", icon: "studio" },
  { id: "explorer", label: "Save Explorer", icon: "terminal" },
  { id: "compare", label: "Save Comparison", icon: "refresh" },
  { id: "backups", label: "Backup Manager", icon: "backups" },
  { id: "restore", label: "Restore Centre", icon: "clock" },
  { id: "import-export", label: "Import & Export", icon: "tray" },
  { id: "settings", label: "Settings", icon: "gear" },
];

/** Save Studio V3: PC games only. */
export function SaveStudio() {
  const { settings, setSetting, notify, setCrumb } = useApp();
  const [section, setSection] = useState<Section>("overview");
  const [saves, setSaves] = useState<SaveRecord[]>([]);
  const [locations, setLocations] = useState<SaveLocation[]>([]);
  const [backups, setBackups] = useState<SaveBackupEntry[]>([]);
  const [caps, setCaps] = useState<GameCapabilities[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [selected, setSelected] = useState<string | null>(null);
  const [openedTick, setOpenedTick] = useState(0);
  // Selecting a save is "opening" it: record that in ModForge's own history (never touches the save file).
  const [pending, setPendingAll] = useState<Record<string, { field: string; value: string }[]>>({});
  const [switchTo, setSwitchTo] = useState<string | null | undefined>(undefined);
  const setPending = (saveId: string, c: { field: string; value: string }[]) => setPendingAll((p) => { const n = { ...p }; if (c.length) n[saveId] = c; else delete n[saveId]; return n; });
  const commitSelect = (id: string | null) => {
    setSelected(id);
    const g = id ? saves.find((s) => s.id === id)?.gameId ?? "" : "";
    void setSetting("ss_last_save", id ?? "");
    if (id) void setSetting("ss_last_game", g);
    if (id) api.touch(id).then(() => setOpenedTick((n) => n + 1)).catch(() => {});
  };
  // Switching away from a save with unsaved changes asks first.
  const select = (id: string | null) => {
    if (id === selected) return;
    if (selected && (pending[selected]?.length ?? 0) > 0) setSwitchTo(id); else commitSelect(id);
  };
  const [error, setError] = useState<string | null>(null);
  const did = useRef(false);

  const reload = useCallback(async () => {
    try {
      const [s, l, b] = await Promise.all([api.list(), api.locations(), api.backupIndex()]);
      setSaves(s); setLocations(l); setBackups(b); setError(null);
    } catch (e) { setError(msg(e)); } finally { setLoaded(true); }
  }, []);

  const scan = useCallback(async (gameId?: string, silent = false) => {
    setScanning(true);
    try {
      const r = gameId ? await api.scanGame(gameId) : await api.scan();
      // Folders the user chose are scanned too.
      for (const l of (await api.locations()).filter((x) => x.custom && x.exists && (!gameId || x.gameId === gameId))) await api.scan({ gameId: l.gameId, path: l.path });
      if (!silent) notify("ok", `${r.newSaves} new, ${r.updated} already known, ${r.nowMissing} no longer on disk.`);
      await reload();
    } catch (e) { if (!silent) notify("error", msg(e)); } finally { setScanning(false); }
  }, [notify, reload]);

  useEffect(() => { void reload(); api.pcCapabilities().then(setCaps).catch(() => {}); }, [reload]);
  useEffect(() => {
    // Detect new saves when Save Studio opens (read-only), unless switched off in Settings.
    if (did.current || !loaded) return;
    did.current = true;
    if (settings.ss_autoscan !== "false") void scan();
  }, [loaded, settings.ss_autoscan, scan]);

  // Restore the last-used save once the list is known (no "opened" record: restoring is not opening).
  const restored = useRef(false);
  useEffect(() => {
    if (restored.current || !loaded) return;
    restored.current = true;
    const id = settings.ss_last_save;
    if (id && saves.some((s) => s.id === id && !s.missing)) setSelected(id);
  }, [loaded, saves, settings.ss_last_save]);

  // Background refresh while Save Studio is open: re-read the list every minute and run a quiet read-only scan every 5 minutes.
  const scanRef = useRef(scan); scanRef.current = scan;
  useEffect(() => {
    if (settings.ss_bg_refresh === "false") return;
    let n = 0;
    const t = window.setInterval(() => { n++; if (n % 5 === 0) void scanRef.current(undefined, true); else void reload(); }, 60_000);
    return () => window.clearInterval(t);
  }, [settings.ss_bg_refresh, reload]);

  useEffect(() => { setCrumb(section === "overview" ? null : NAV.find((n) => n.id === section)?.label ?? null); }, [section, setCrumb]);
  useEffect(() => () => setCrumb(null), [setCrumb]);

  const body: Record<Section, ReactNode> = {
    overview: <Overview />, library: <Library />, saves: <MySaves />, editor: <Editor />, character: <CharacterStudio />, vehicle: <Vehicle />,
    world: <World />, explorer: <Explorer />, compare: <Compare />, backups: <BackupManager />, restore: <RestoreCentre />,
    "import-export": <ImportExport />, settings: <StudioSettings />,
  };
  return (
    <Ctx.Provider value={{ saves, locations, backups, caps, loaded, reload, scan, scanning, selected, select, openedTick, pending, setPending, go: setSection }}>
      <div className="page ss-wrap"><div className="ss">
        <nav className="ss-nav" aria-label="Save Studio">
          <div className="ss-nav-title"><span className="ss-nav-ico"><Icon name="file" size={26} /></span><div>Save Studio<span>PC game save management</span></div></div>
          {NAV.map((n) => (
            <button key={n.id} type="button" className={`ss-link ${section === n.id ? "on" : ""}`} aria-current={section === n.id ? "page" : undefined} onClick={() => setSection(n.id)}>
              <span className="ss-link-ico"><Icon name={n.icon} size={17} /></span><span>{n.label}</span>
            </button>
          ))}
        </nav>
        <div className="ss-body" key={section}>
          {error && <ErrorBanner message={error} />}
          {body[section]}
        </div>
        {switchTo !== undefined && (
          <div className="ss-modal" role="dialog" aria-modal="true" aria-label="Unsaved changes">
            <div className="ss-modal-box">
              <h3>Unsaved changes</h3>
              <p className="muted">You have staged changes on this save. Switching saves will not apply them.</p>
              <div className="row" style={{ gap: 8, justifyContent: "flex-end" }}>
                <button type="button" className="btn" onClick={() => setSwitchTo(undefined)}>Cancel</button>
                <button type="button" className="btn" disabled title="Writing is not available in this build">Apply changes</button>
                <button type="button" className="btn primary" onClick={() => { if (selected) setPending(selected, []); commitSelect(switchTo ?? null); setSwitchTo(undefined); }}>Discard and switch</button>
              </div>
            </div>
          </div>
        )}
      </div></div>
    </Ctx.Provider>
  );
}
