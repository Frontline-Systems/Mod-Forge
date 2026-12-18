import { useState } from "react";
import { Icon, type IconName } from "../../components/Icon";
import { Art } from "../games/shared";
import { Scene } from "../overview/Scenes";
import { useApp } from "../../app/AppContext";
import { PC_GAMES, artName, gameTitle, useStudio } from "./ctx";
import { SelectorBar } from "./Selector";

const TABS: { id: string; label: string; icon: IconName; what: string }[] = [
  { id: "selection", label: "Character Selection", icon: "profiles", what: "Choose a game and one of its characters." },
  { id: "clothing", label: "Clothing & Outfits", icon: "layers", what: "Clothing items and complete outfits stored in the save." },
  { id: "accessories", label: "Accessories", icon: "search", what: "Glasses, hats, watches and other accessories." },
  { id: "hair", label: "Hairstyles & Facial Hair", icon: "sliders", what: "Hairstyles, colours and facial hair." },
  { id: "tattoos", label: "Tattoos", icon: "studio", what: "Tattoos and their placement." },
  { id: "uniforms", label: "Uniforms", icon: "lock", what: "Job and uniform outfits." },
  { id: "presets", label: "Outfit Presets", icon: "backups", what: "Saved outfit presets you can apply to a character." },
  { id: "io", label: "Import / Export", icon: "tray", what: "Share outfits as files." },
];

const Dot = ({ children }: { children: string }) => <span className="ss2-pill"><i />{children}</span>;

function Silhouette() {
  return (
    <svg className="cs-figure" viewBox="0 0 120 300" aria-hidden="true"><g fill="currentColor"><ellipse cx="60" cy="26" rx="17" ry="20" /><path d="M42 52h36c18 4 26 14 28 40l4 64-12 2-6-50-4 0 4 80-4 70h-16l-6-80-6 80H44l-4-70 4-80h-4l-6 50-12-2 4-64c2-26 10-36 28-40z" /></g></svg>
  );
}

export function CharacterStudio() {
  const { caps, go } = useStudio();
  const { season } = useApp();
  const [tab, setTab] = useState("selection");
  const cur = TABS.find((t) => t.id === tab)!;
  const supported = caps.filter((g) => g.capabilities.some((c) => c.id === "read" && c.support !== "not-supported")).length;
  const locked = (label: string, icon: IconName) => <button type="button" className="cs-q" disabled title="Not available yet"><Icon name={icon} size={16} />{label}</button>;

  return (
    <div className="ss-page ss2">
      <section className="ss2-hero cs-hero">
        <div className="ss2-hero-art" aria-hidden="true"><Scene kind={season ?? "original"} posX={80} /></div>
        <div className="ss2-hero-text">
          <svg className="ss2-logo" viewBox="0 0 64 56" fill="none" strokeLinejoin="round" aria-hidden="true"><path d="M4 52 14 6l18 22L50 6l10 46" stroke="#f2f2f2" strokeWidth="5" /><path d="M16 52 22 30l10 12 10-12 6 22" style={{ stroke: "var(--ember)" }} strokeWidth="5" /></svg>
          <div><h2 className="cs-title">CHARACTER<span>STUDIO</span></h2><div className="ss2-tag">CLOTHING · OUTFITS · ACCESSORIES · PRESETS</div></div>
        </div>
      </section>

      <section className="ss2-panel cs-intro">
        <div className="cs-intro-ico"><Icon name="profiles" size={44} /></div>
        <div style={{ flex: 1 }}>
          <h3>Character Studio</h3>
          <p>Planned: manage character clothing, outfits, accessories, hairstyles, tattoos, uniforms and outfit presets inside your game saves, with a live preview. None of it is enabled yet, because ModForge has not validated how any game stores this data.</p>
        </div>
        <div className="cs-badges"><span className="ss2-pill ok"><i />Supported Games: {supported}</span><Dot>Not available yet</Dot></div>
      </section>

      <SelectorBar showCapability="edit" />

      <div className="cs-tabs" role="tablist" aria-label="Character Studio sections">
        {TABS.map((t) => <button key={t.id} role="tab" aria-selected={tab === t.id} className={tab === t.id ? "on" : ""} onClick={() => setTab(t.id)}><Icon name={t.icon} size={22} />{t.label}</button>)}
      </div>

      <div className="ss2-row cs-mid">
        <div className="cs-col">
          <section className="ss2-panel">
            <div className="ss2-head"><span><Icon name="file" size={22} /></span><h3>{tab === "selection" ? "Game & Character" : cur.label}</h3></div>
            {tab === "selection" ? (<>
              <p className="muted small">The game and save are chosen in the bar above and kept while you move between workspaces.</p>
              <label className="cs-field">Select Character<select className="select" disabled aria-label="Select character"><option>Characters are read from the save (not available yet)</option></select></label>
              <p className="faint small" style={{ marginTop: 8 }}>No game's character data is validated yet, so no character can be chosen.</p>
            </>) : <p className="muted">{cur.what} This section is not available yet: it needs a validated save format for the game first.</p>}
          </section>
          <section className="ss2-panel">
            <div className="ss2-head"><span><svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinejoin="round"><path d="M13 2 4 14h7l-1 8 9-12h-7z" /></svg></span><h3>Quick Actions</h3></div>
            <div className="cs-quick">{locked("Load from Save", "folder")}{locked("Apply Outfit", "layers")}{locked("Save Outfit", "file")}{locked("Export Outfit", "up")}{locked("Import Outfit", "tray")}{locked("Reset to Default", "refresh")}</div>
          </section>
        </div>
        <section className="ss2-panel cs-preview">
          <div className="ss2-head"><span><Icon name="file" size={22} /></span><h3>Character Preview</h3><Dot>Not available yet</Dot></div>
          <div className="cs-stage"><Silhouette /><div className="cs-ring" /><div className="cs-stage-note">No preview. ModForge has no verified character data to draw.</div>
            <div className="cs-tools">{(["search", "refresh", "plus", "x", "file"] as IconName[]).map((i) => <button key={i} type="button" disabled aria-label="Preview control (not available)"><Icon name={i} size={18} /></button>)}</div></div>
        </section>
      </div>

      <div className="ss2-row cs-low">
        <section className="ss2-panel">
          <div className="ss2-head"><span><Icon name="gamepad" size={22} /></span><h3>Supported Games</h3></div>
          <div className="wk-scroll"><table className="cs-table"><thead><tr><th>Game</th><th>Reading Values</th><th>Editing</th><th>Why</th></tr></thead>
            <tbody>{PC_GAMES.map((g) => {
              const c = caps.find((x) => x.gameId === g.id)?.capabilities ?? [];
              const read = c.find((x) => x.id === "read"), edit = c.find((x) => x.id === "edit");
              const lab = (s?: string) => (s === "experimental" ? "Experimental" : s === "read-only" ? "Read-only" : "Not supported yet");
              return <tr key={g.id}><td><span className="cs-game"><span className="ss2-thumb sm"><Art gameId={g.id} name={artName(g.id)} /></span>{gameTitle(g.id)}</span></td><td><Dot>{lab(read?.support)}</Dot></td><td><Dot>{lab(edit?.support)}</Dot></td><td className="muted small">{read?.note}</td></tr>;
            })}</tbody></table></div>
        </section>
        <section className="ss2-panel">
          <div className="ss2-head"><span><Icon name="layers" size={22} /></span><h3>Outfit Presets</h3><span className="ss2-pill gold">0 Presets</span></div>
          <p>Create, save and manage custom outfit presets for your characters.</p>
          <div className="cs-empty"><svg width="54" height="44" viewBox="0 0 54 44" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round"><path d="M27 12V9a4 4 0 1 1 4 4" /><path d="M27 12 3 34c-2 2-1 5 2 5h44c3 0 4-3 2-5z" /></svg><span>No outfit presets yet</span>
            <button type="button" className="ss2-btn hot" disabled title="Not available yet"><Icon name="plus" size={16} />Create New Preset</button></div>
        </section>
      </div>

      <section className="ss2-panel cs-info">
        <span className="cs-info-ico"><Icon name="info" size={26} /></span>
        <div><h3>Important Information</h3>
          <p>ModForge does not invent save offsets, encryption methods, character, vehicle or progression IDs. A control on this page is enabled only after the game's format is validated and an edit has been tested on authorised save copies. Research notes: Michael, Franklin and Trevor (GTA V), Arthur Morgan and John Marston (RDR2).</p></div>
      </section>
      <button type="button" className="ss2-link" style={{ alignSelf: "flex-start" }} onClick={() => go("overview")}>← Back to Save Studio overview</button>
    </div>
  );
}
