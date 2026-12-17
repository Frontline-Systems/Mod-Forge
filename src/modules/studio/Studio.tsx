import { useCallback, useEffect, useState } from "react";
import { Link } from "react-router-dom";
import { api, studio, type StudioContext } from "../../lib/api";
import { useLoad } from "../../lib/useLoad";
import { Empty, ErrorBanner, PageHead, Panel, Pill } from "../../components/ui";
import { Explorer } from "./Explorer";
import { ModsFolder } from "./ModsFolder";
import { Mods } from "./Mods";
import { History } from "./History";
import { msg, supportText } from "./shared";

type Tab = "explorer" | "folder" | "mods" | "history";
const tabs: { id: Tab; label: string }[] = [
  { id: "explorer", label: "Explorer" }, { id: "folder", label: "Mods folder" }, { id: "mods", label: "Mods" }, { id: "history", label: "History" },
];

export function Studio() {
  const { data: games, error } = useLoad(api.listGames);
  const [instId, setInstId] = useState<number | null>(null);
  const [tab, setTab] = useState<Tab>("explorer");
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

  const head = <PageHead title="Game File Studio" lede="Browse game files and manage modifications. Browsing is read-only. Every change is previewed, confirmed and recorded." />;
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

      <div className="tabs" role="tablist">
        {tabs.map((t) => <button key={t.id} role="tab" className="tab" aria-selected={tab === t.id} onClick={() => setTab(t.id)}>{t.label}</button>)}
      </div>

      {ctx && instId !== null && (
        tab === "history" ? <History /> :
        !ctx.validation.valid ? <Panel><Empty title="Unavailable">Fix the game folder first.</Empty></Panel> :
        tab === "explorer" ? <Explorer key={instId} ctx={ctx} /> :
        tab === "folder" ? <ModsFolder ctx={ctx} refresh={refresh} /> :
        <Mods ctx={ctx} />
      )}
    </div>
  );
}
