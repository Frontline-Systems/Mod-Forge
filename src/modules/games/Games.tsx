import { useEffect, useMemo, useState } from "react";
import { useSearchParams } from "react-router-dom";
import { artwork, manage, pickFolder, pickImage, type CardGame, type CardInstall, type Discovery, type FolderIdentity } from "../../lib/api";
import { originLabel, plural } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { useArtwork } from "../../lib/artwork";
import { Icon } from "../../components/Icon";
import { Button, Dialog, Empty, ErrorBanner, PageHead, Pill } from "../../components/ui";
import { msg } from "../studio/shared";
import { Art } from "./shared";
import { Dashboard } from "./Dashboard";

type Filter = "all" | "found" | "attention" | "none";
type Sort = "name" | "mods" | "status";

export function Games() {
  const { notify } = useApp();
  const { data, error, reload } = useLoad(manage.overview);
  const { reload: reloadArt } = useArtwork();
  const [managing, setManaging] = useState<number | null>(null);
  const [params] = useSearchParams();
  // The Overview opens a game's own page directly.
  const open = Number(params.get("open"));
  useEffect(() => { if (open > 0) setManaging(open); }, [open]);
  const [q, setQ] = useState(params.get("q") ?? "");
  useEffect(() => setQ(params.get("q") ?? ""), [params]);
  const [filter, setFilter] = useState<Filter>("all");
  const [sort, setSort] = useState<Sort>("name");
  const [scan, setScan] = useState<{ busy: boolean; found: Discovery[] | null; picked: Set<string> } | null>(null);
  const [add, setAdd] = useState<FolderIdentity | null>(null);
  const [addGameId, setAddGameId] = useState("");
  const [locate, setLocate] = useState<{ target: CardInstall | CardGame; path: string; id: FolderIdentity } | null>(null);

  const cards = useMemo(() => {
    const rows: { game: CardGame; inst: CardInstall | null }[] = [];
    for (const g of data ?? []) {
      if (g.installations.length === 0) rows.push({ game: g, inst: null });
      for (const i of g.installations) rows.push({ game: g, inst: i });
    }
    let r = rows.filter(({ game, inst }) => {
      if (q.trim() && !`${game.name} ${inst?.path ?? ""}`.toLowerCase().includes(q.trim().toLowerCase())) return false;
      if (filter === "found") return !!inst?.valid;
      if (filter === "attention") return !!inst && !inst.valid;
      if (filter === "none") return !inst;
      return true;
    });
    r = [...r].sort((a, b) => sort === "mods" ? (b.inst?.installedMods ?? -1) - (a.inst?.installedMods ?? -1)
      : sort === "status" ? Number(!!b.inst?.valid) - Number(!!a.inst?.valid) : a.game.name.localeCompare(b.game.name));
    return r;
  }, [data, q, filter, sort]);

  async function setCover(gameId: string) {
    try {
      const p = await pickImage();
      if (!p) return;
      await manage.coverSet(gameId, p);
      reloadArt();
      notify("ok", "Cover image saved.");
    } catch (e) { notify("error", msg(e)); }
  }
  async function clearCover(gameId: string) {
    try { await artwork.restore(gameId); notify("ok", "Back to automatic artwork."); } catch (e) { notify("error", msg(e)); }
  }

  async function startScan() {
    setScan({ busy: true, found: null, picked: new Set() });
    try {
      const found = await manage.scanPreview();
      setScan({ busy: false, found, picked: new Set(found.filter((f) => !f.alreadyAdded).map((f) => f.gameId + "|" + f.path)) });
    } catch (e) { notify("error", msg(e)); setScan(null); }
  }
  async function addScanned() {
    if (!scan?.found) return;
    const items = scan.found.filter((f) => scan.picked.has(f.gameId + "|" + f.path)).map((f) => ({ gameId: f.gameId, path: f.path, origin: f.origin }));
    try { const n = await manage.scanAdd(items); notify("ok", `${plural(n, "game")} added.`); setScan(null); await reload(); } catch (e) { notify("error", msg(e)); }
  }
  async function pickAndIdentify() {
    try {
      const p = await pickFolder();
      if (!p) return null;
      return await manage.identify(p);
    } catch (e) { notify("error", msg(e)); return null; }
  }
  async function startAdd() { const id = await pickAndIdentify(); if (id) { setAddGameId(id.matches[0]?.[0] ?? ""); setAdd(id); } }
  async function confirmAdd() {
    if (!add || !addGameId) return;
    try { await manage.addGame(addGameId, add.path); notify("ok", "Game added."); setAdd(null); await reload(); } catch (e) { notify("error", msg(e)); }
  }
  async function startLocate(target: CardInstall | CardGame) {
    const id = await pickAndIdentify();
    if (id) setLocate({ target, path: id.path, id });
  }
  async function confirmLocate() {
    if (!locate) return;
    try {
      if ("installations" in locate.target) await manage.addGame(locate.target.id, locate.path);
      else await manage.locate(locate.target.id, locate.path);
      notify("ok", "Game folder saved. No game files were changed.");
      setLocate(null); await reload();
    } catch (e) { notify("error", msg(e)); setLocate(null); }
  }

  if (managing !== null) return <Dashboard installationId={managing} onBack={() => { setManaging(null); void reload(); }} />;

  const locateGameId = locate ? ("installations" in locate.target ? locate.target.id : locate.target.gameId) : "";
  const locateOk = locate?.id.matches.some((m) => m[0] === locateGameId) && !locate.id.alreadyAdded;

  return (
    <div className="page">
      <PageHead title="Games Library" lede="Find your games, point ModForge at their folders, and manage everything for each game in one place. Scanning only reads; it never changes game files."
        actions={<div className="row">
          <Button variant="primary" onClick={startScan} disabled={scan?.busy}><Icon name="refresh" size={16} />{scan?.busy ? "Scanning…" : "Scan for Games"}</Button>
          <Button onClick={startAdd}><Icon name="plus" size={16} />Add Game</Button>
        </div>} />
      {error && <ErrorBanner message={error} />}
      <div className="row" style={{ flexWrap: "wrap", margin: "4px 0 18px" }}>
        <input className="input" placeholder="Search games" aria-label="Search games" value={q} onChange={(e) => setQ(e.target.value)} style={{ maxWidth: 260 }} />
        <select className="select" aria-label="Filter" value={filter} onChange={(e) => setFilter(e.target.value as Filter)} style={{ maxWidth: 200 }}>
          <option value="all">All games</option><option value="found">Installed and valid</option><option value="attention">Needs attention</option><option value="none">No folder recorded</option></select>
        <select className="select" aria-label="Sort" value={sort} onChange={(e) => setSort(e.target.value as Sort)} style={{ maxWidth: 200 }}>
          <option value="name">Sort: name</option><option value="mods">Sort: installed mods</option><option value="status">Sort: status</option></select>
      </div>
      {cards.length === 0 && data && <Empty title="No games match">Change the filter, or use Scan for Games or Add Game.</Empty>}
      <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fill, minmax(300px, 1fr))", gap: 18 }}>
        {cards.map(({ game, inst }) => (
          <article key={game.id + (inst?.id ?? "none")} style={{ background: "var(--panel, #161618)", border: "1px solid var(--line, #2a2a2e)", borderRadius: 10, overflow: "hidden", display: "flex", flexDirection: "column" }}>
            <Art gameId={game.id} name={game.name.replace("Grand Theft Auto", "GTA")} />
            <div style={{ padding: 16, display: "flex", flexDirection: "column", gap: 10, flex: 1 }}>
              <div className="row" style={{ flexWrap: "wrap" }}>
                <strong>{game.name}</strong>
              </div>
              <div className="row" style={{ flexWrap: "wrap", gap: 6 }}>
                <Pill>{game.id === "gta5-legacy" ? "Legacy edition" : game.id === "gta5-enhanced" ? "Enhanced edition" : game.id === "rdr2" ? "PC" : "Client"}</Pill>
                {!inst ? <Pill>Not recorded</Pill> : inst.valid ? <Pill tone="ok">Installed</Pill> : <Pill tone="bad">{inst.folderExists ? "Folder invalid" : "Folder missing"}</Pill>}
                {inst && <Pill tone={inst.installedMods ? "ok" : "plain"}>{plural(inst.installedMods, "mod")} installed</Pill>}
              </div>
              {inst ? (
                <div>
                  <div className="mono-sm" style={{ wordBreak: "break-all" }}>{inst.path}</div>
                  <div className="faint small">{inst.source === "manual" ? "Chosen by you" : `Detected · ${originLabel[inst.origin] ?? inst.origin}`}</div>
                  {!inst.valid && <div className="banner warn" style={{ marginTop: 8 }}>{inst.problems.length ? `Problem: ${inst.problems.join("; ").replace(/\.$/, "")}.` : "This folder needs attention."} Use Locate Folder to point to the right one.</div>}
                </div>
              ) : <div className="muted small">No folder recorded for this game. Scan for games, or locate its folder.</div>}
              <div className="row" style={{ marginTop: "auto", paddingTop: 6, flexWrap: "wrap" }}>
                <Button small onClick={() => startLocate(inst ?? game)}><Icon name="folder" size={14} />Locate Folder</Button>
                <Button small variant="quiet" title="Optional: use your own image instead of the automatic artwork (PNG, JPEG or WebP)" onClick={() => setCover(game.id)}><Icon name="plus" size={14} />Custom image</Button>
                <Button small variant="quiet" title="Drop any custom or chosen artwork and use the automatic artwork" onClick={() => clearCover(game.id)}>Restore default</Button>
                <Button small variant="primary" disabled={!inst} title={inst ? "" : "Record a folder first"} onClick={() => inst && setManaging(inst.id)}>Manage Game</Button>
              </div>
            </div>
          </article>
        ))}
      </div>

      {scan && !scan.busy && scan.found && (
        <Dialog title="Games found" onClose={() => setScan(null)} actions={<><Button variant="quiet" onClick={() => setScan(null)}>Cancel</Button>
          <Button variant="primary" disabled={scan.picked.size === 0} onClick={addScanned}>Add {scan.picked.size} selected</Button></>}>
          {scan.found.length === 0 ? <div className="banner">Nothing was found in Steam, Epic or Rockstar locations. You can still use Add Game to choose a folder yourself.</div> : (
            <div className="stack" style={{ gap: 10 }}>
              <div className="muted">Nothing has been added yet. Choose which games to add. Scanning did not change any files.</div>
              {scan.found.map((f) => {
                const k = f.gameId + "|" + f.path;
                return (
                  <label key={k} className="row" style={{ alignItems: "flex-start", cursor: f.alreadyAdded ? "default" : "pointer" }}>
                    <input type="checkbox" disabled={f.alreadyAdded} checked={scan.picked.has(k)} onChange={(e) => { const n = new Set(scan.picked); e.target.checked ? n.add(k) : n.delete(k); setScan({ ...scan, picked: n }); }} />
                    <span><strong>{f.name}</strong> {f.alreadyAdded && <Pill>Already added</Pill>} <Pill>{originLabel[f.origin] ?? f.origin}</Pill><div className="mono-sm">{f.path}</div></span>
                  </label>
                );
              })}
            </div>)}
        </Dialog>)}

      {add && (
        <Dialog title="Add game" onClose={() => setAdd(null)} actions={<><Button variant="quiet" onClick={() => setAdd(null)}>Cancel</Button>
          <Button variant="primary" disabled={!addGameId || add.alreadyAdded} onClick={confirmAdd}>Add game</Button></>}>
          <div className="mono-sm" style={{ marginBottom: 12 }}>{add.path}</div>
          {add.matches.length === 0 ? (
            <div className="banner">This folder does not look like any supported game. ModForge does not go by the folder name; it needs the game's own files.
              <ul style={{ margin: "8px 0 0 18px" }}>{add.checks.map(([id, v]) => <li key={id}>{id}: missing {v.checks.filter((c) => c.required && !c.passed).map((c) => c.label).join(", ") || "nothing"}</li>)}</ul></div>
          ) : add.alreadyAdded ? <div className="banner warn">This folder is already in your library.</div> : (
            <div className="stack" style={{ gap: 10 }}>
              <div className="banner ok">Identified as: {add.matches.map((m) => m[1]).join(" / ")}.</div>
              {add.matches.length > 1 && <select className="select" aria-label="Game" value={addGameId} onChange={(e) => setAddGameId(e.target.value)}>{add.matches.map((m) => <option key={m[0]} value={m[0]}>{m[1]}</option>)}</select>}
              <div className="muted small">ModForge will only record this location.</div>
            </div>)}
        </Dialog>)}

      {locate && (
        <Dialog title="Locate folder" onClose={() => setLocate(null)} actions={<><Button variant="quiet" onClick={() => setLocate(null)}>Cancel</Button>
          <Button variant="primary" disabled={!locateOk} onClick={confirmLocate}>Save folder</Button></>}>
          <div className="mono-sm" style={{ marginBottom: 12 }}>{locate.path}</div>
          {locateOk ? <div className="banner ok">This folder validates as {locate.id.matches.find((m) => m[0] === locateGameId)?.[1]}. Saving only changes the recorded location. No game files are moved, deleted or modified.</div>
            : locate.id.alreadyAdded ? <div className="banner warn">This folder is already in your library.</div>
            : locate.id.matches.length ? <div className="banner">This folder is {locate.id.matches.map((m) => m[1]).join(" / ")}, not the game you are locating. Add it as that game with Add Game instead.</div>
            : <div className="banner">This folder does not contain the files this game needs, so it will not be saved.</div>}
        </Dialog>)}
    </div>
  );
}
