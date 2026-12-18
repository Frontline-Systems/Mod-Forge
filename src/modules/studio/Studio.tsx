import { useCallback, useEffect, useState } from "react";
import { Link, useLocation } from "react-router-dom";
import { api, studio, type StudioContext } from "../../lib/api";
import { useLoad } from "../../lib/useLoad";
import { Empty, ErrorBanner, PageHead, Panel, Pill } from "../../components/ui";
import { Explorer } from "./Explorer";
import { msg, supportText } from "./shared";



export function Studio() {
  const { data: games, error } = useLoad(api.listGames);
  // Mods Centre can open the explorer at a place (its Workspace page opens the mods folder).
  const from = (useLocation().state ?? {}) as { inst?: number; startRel?: string };
  const [instId, setInstId] = useState<number | null>(from.inst ?? null);
  const [ctx, setCtx] = useState<StudioContext | null>(null);
  const [ctxError, setCtxError] = useState<string | null>(null);

  const options = (games ?? []).flatMap((g) => g.installations.map((i) => ({ i, name: g.name })));
  useEffect(() => {
    if (instId === null && options.length) setInstId((options.find((o) => o.i.validated) ?? options[0]).i.id);
  }, [options, instId]);

  const refresh = useCallback(async () => {
    if (instId === null) return;
    try { setCtx(await studio.context(instId)); setCtxError(null); } catch (e) { setCtx(null); setCtxError(msg(e)); }
  }, [instId]);
  useEffect(() => { void refresh(); }, [refresh]);

  const head = <PageHead title="Game File Studio" lede="Explore game files, inspect archives and text files, compare a file with its original, and back up or restore single files. Browsing is read-only." />;
  if (error) return <div className="page">{head}<ErrorBanner message={error} /></div>;
  if (!games) return <div className="page">{head}</div>;
  if (options.length === 0) {
    return (
      <div className="page">{head}
        <Panel><Empty title="No game folders recorded">Game File Studio works on games ModForge has found. Scan for games or locate a folder in the <Link to="/library" style={{ color: "var(--ember-hot)" }}>Game Library</Link>.</Empty></Panel>
      </div>
    );
  }

  return (
    <div className="page">
      {head}
      <Panel>
        <div className="row" style={{ flexWrap: "wrap", gap: 14, alignItems: "flex-end" }}>
          <div className="field" style={{ flex: "1 1 360px", maxWidth: 560 }}>
            <label htmlFor="inst">Game installation</label>
            <select id="inst" className="select" value={instId ?? ""} onChange={(e) => { setInstId(Number(e.target.value)); setCtx(null); }}>
              {options.map((o) => <option key={o.i.id} value={o.i.id}>{o.name}  ({o.i.path})</option>)}
            </select>
          </div>
          {ctx && (
            <div className="row" style={{ flexWrap: "wrap", paddingBottom: 4 }}>
              {ctx.validation.valid ? <Pill tone="ok">Folder validated</Pill> : <Pill tone="bad">Folder not valid</Pill>}
              <Pill>{ctx.installation.source === "manual" ? "Chosen by you" : "Detected"}</Pill>
            </div>
          )}
        </div>
        {ctx && (
          <div className="caps">
            {ctx.capabilities.map((c) => (
              <div className="cap" key={c.id} title={c.note}>
                <span className="name">{c.label}</span>
                <span className={`tag ${c.support === "experimental" ? "exp" : c.support === "not-supported" ? "off" : ""}`}>{supportText[c.support]}</span>
              </div>
            ))}
          </div>
        )}
        {ctxError && <div style={{ marginTop: 12 }}><ErrorBanner message={ctxError} /></div>}
        {ctx && !ctx.validation.valid && (
          <div className="banner warn" style={{ marginTop: 12 }}>
            This folder no longer matches {ctx.game.name}. It may have moved or been uninstalled. Re-check it in the Game Library. Nothing here can be used until it validates.
          </div>
        )}
      </Panel>

      <div className="banner" style={{ marginTop: 14 }}>Installing mods, the mods folder, profiles, updates and conflicts now live in <Link to="/mods/overview" style={{ color: "var(--ember-hot)" }}>Mods Centre</Link>
        {" "}(<Link to="/mods/install" style={{ color: "var(--ember-hot)" }}>Install</Link>, <Link to="/mods/workspace" style={{ color: "var(--ember-hot)" }}>Workspace</Link>, <Link to="/mods/history" style={{ color: "var(--ember-hot)" }}>History</Link>).</div>

      {ctx && instId !== null && (
        !ctx.validation.valid ? <Panel><Empty title="Unavailable">Fix the game folder first.</Empty></Panel> :
        <Explorer key={instId} ctx={ctx} startRel={from.startRel ?? ""} />
      )}
    </div>
  );
}
