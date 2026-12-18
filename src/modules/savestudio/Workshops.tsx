import { useState, type ReactNode } from "react";
import { Icon, type IconName } from "../../components/Icon";
import { useApp } from "../../app/AppContext";
import { Scene } from "../overview/Scenes";
import { SelectorBar } from "./Selector";
import { PC_GAMES, SupportPill, gameTitle, useStudio } from "./ctx";

/** Shared frame for the Save Editor, Vehicle Studio and World & Progression: banner, selector, honest status, edit bar. */
function Frame({ title, accent, tag, tabs, tab, setTab, children, edit = "edit" }: { title: string; accent: string; tag: string; tabs: string[]; tab: string; setTab: (t: string) => void; children: ReactNode; edit?: "read" | "edit" }) {
  const { season } = useApp();
  const { selected, pending } = useStudio();
  const n = selected ? pending[selected]?.length ?? 0 : 0;
  const off = "Editing is not available: no game's save format has been validated for writing.";
  return (
    <div className="ss-page ss2">
      <section className="ss2-hero cs-hero">
        <div className="ss2-hero-art" aria-hidden="true"><Scene kind={season ?? "original"} posX={75} /></div>
        <div className="ss2-hero-text">
          <svg className="ss2-logo" viewBox="0 0 64 56" fill="none" strokeLinejoin="round" aria-hidden="true"><path d="M4 52 14 6l18 22L50 6l10 46" stroke="#f2f2f2" strokeWidth="5" /><path d="M16 52 22 30l10 12 10-12 6 22" style={{ stroke: "var(--ember)" }} strokeWidth="5" /></svg>
          <div><h2 className="cs-title">{title}<span>{accent}</span></h2><div className="ss2-tag">{tag}</div></div>
        </div>
      </section>
      <div><span className="wk-badge"><i className="dot" />Design preview • Editing not yet available</span></div>
      <SelectorBar showCapability={edit} />
      <div className="wk-tabs" role="tablist" aria-label={`${title} ${accent} sections`}>
        {tabs.map((t) => <button key={t} role="tab" aria-selected={tab === t} className={tab === t ? "on" : ""} onClick={() => setTab(t)}>{t}</button>)}
      </div>
      {children}
      <section className="ss2-panel wk-bar" aria-label="Edit controls">
        <span className="muted small grow">Staged changes: {n}. {off} When it is, every write goes: verified backup, edit a copy, validate, then replace.</span>
        {["Undo", "Redo", "Reset changes", "Save as…", "Apply changes"].map((b) => <button key={b} type="button" className="btn small" disabled title={off}>{b}</button>)}
      </section>
    </div>
  );
}

const Field = ({ label, unit }: { label: string; unit?: string }) => (
  <label className="wk-field">{label}{unit ? ` (${unit})` : ""}<input className="input" disabled value="" placeholder="—" aria-label={`${label} (not available)`} readOnly /></label>
);
const Panel = ({ icon, title, note, children }: { icon: IconName; title: string; note?: string; children: ReactNode }) => (
  <section className="ss2-panel"><div className="ss2-head"><span><Icon name={icon} size={22} /></span><h3>{title}</h3></div>{note && <p className="muted small">{note}</p>}{children}</section>
);
const Checks = ({ items }: { items: string[] }) => <div className="wk-checks">{items.map((i) => <label key={i}><input type="checkbox" disabled aria-label={`${i} (not available)`} />{i}</label>)}</div>;
const Research = ({ children }: { children: ReactNode }) => <div className="wk-stage"><div><b>Research required</b><p className="small" style={{ margin: "6px 0 0" }}>{children}</p></div></div>;

/** What the engine will offer, per game, from the declared capabilities (never from guessed data). */
function SupportTable() {
  const { caps } = useStudio();
  return (
    <Panel icon="gamepad" title="Support by game">
      <div className="wk-scroll"><table className="fx"><thead><tr><th>Game</th><th>Reading values</th><th>Editing</th><th>Why</th></tr></thead>
        <tbody>{PC_GAMES.map((g) => {
          const c = caps.find((x) => x.gameId === g.id)?.capabilities ?? [];
          const read = c.find((x) => x.id === "read"), edit = c.find((x) => x.id === "edit");
          return <tr key={g.id}><td>{gameTitle(g.id)}</td><td>{read ? <SupportPill s={read.support} /> : "—"}</td><td>{edit ? <SupportPill s={edit.support} /> : "—"}</td><td className="muted small">{read?.note}</td></tr>;
        })}</tbody></table></div>
    </Panel>
  );
}

const EDITOR_TABS = ["Player", "Money & Stats", "Health & Armour", "Weapons", "Inventory", "Skills", "Progression", "Unlockables"];
export function Editor() {
  const [tab, setTab] = useState(EDITOR_TABS[0]);
  return (
    <Frame title="SAVE" accent="EDITOR" tag="VIEW · STAGE · VALIDATE · SAVE SAFELY" tabs={EDITOR_TABS} tab={tab} setTab={setTab}>
      <div className="wk-grid main">
        <Panel icon="sliders" title={tab} note="Fields appear here only for values ModForge has read from a validated save layout. None exist yet, so every field is empty and locked.">
          <div className="wk-fields">
            {tab === "Player" && ["Character", "Name", "Playtime"].map((l) => <Field key={l} label={l} />)}
            {tab === "Money & Stats" && ["Cash", "Bank balance", "Statistic"].map((l) => <Field key={l} label={l} />)}
            {tab === "Health & Armour" && ["Health", "Armour"].map((l) => <Field key={l} label={l} />)}
            {tab === "Weapons" && ["Weapon", "Ammo", "Attachments"].map((l) => <Field key={l} label={l} />)}
            {tab === "Inventory" && ["Item", "Quantity"].map((l) => <Field key={l} label={l} />)}
            {tab === "Skills" && ["Stamina", "Shooting", "Strength", "Stealth", "Flying", "Driving", "Lung capacity"].map((l) => <Field key={l} label={l} />)}
            {tab === "Progression" && ["Story progress", "Completion"].map((l) => <Field key={l} label={l} />)}
            {tab === "Unlockables" && <Research>Unlockable flags live inside encrypted save data. No verified source is connected.</Research>}
          </div>
        </Panel>
        <Panel icon="info" title="Changes & validation" note="Every change is staged in memory first, diffed against the file, validated, and only then offered for saving.">
          <ul className="muted small wk-list">
            <li>Verified backup before any write (mandatory).</li>
            <li>Written to a temporary file, verified, then swapped in.</li>
            <li>Blocked if the game is running, or if the file changed after you loaded it.</li>
            <li>Save As never overwrites an existing file.</li>
          </ul>
          <div className="wk-stage" style={{ minHeight: 90, marginTop: 10 }}>No staged changes.</div>
        </Panel>
      </div>
      <SupportTable />
    </Frame>
  );
}

const VEH_TABS = ["Vehicles", "Garages", "Colours", "Wheels", "Performance", "Visual", "Plates", "Extras & Liveries", "Presets"];
export function Vehicle() {
  const [tab, setTab] = useState(VEH_TABS[0]);
  return (
    <Frame title="VEHICLE" accent="STUDIO" tag="VEHICLES · GARAGES · CUSTOMISATION · PRESETS" tabs={VEH_TABS} tab={tab} setTab={setTab}>
      <div className="wk-grid main">
        <Panel icon="gamepad" title="Garage">
          <div className="wk-slots" aria-label="Garage slots (empty)">{Array.from({ length: 10 }, (_, i) => <div key={i}>Slot {i + 1}<br />Empty</div>)}</div>
          <p className="faint small" style={{ marginTop: 8 }}>Slot count here is a placeholder grid, not read from a save. Each game's real garage capacity needs research.</p>
          <div className="wk-bar" style={{ marginTop: 8 }}>
            {["Send to Garage", "Move", "Remove from Garage"].map((b) => <button key={b} type="button" className="btn small" disabled title="Garage management is not available yet">{b}</button>)}
          </div>
        </Panel>
        <Panel icon="layers" title={tab}>
          {tab === "Vehicles" && <Research>The saved vehicle list is stored in encrypted save data. There is no verified vehicle catalogue or model data, so nothing is listed and no vehicle images are shown.</Research>}
          {tab === "Garages" && <Research>Garage ownership and slot data depend on the save layout, which has not been validated.</Research>}
          {tab === "Presets" && <Research>Vehicle presets will be versioned, validated ModForge files (format documented in docs/SAVE_FORMAT_RESEARCH.md). They cannot be applied until vehicle data can be read and written.</Research>}
          {!["Vehicles", "Garages", "Presets"].includes(tab) && <div className="wk-fields">{(tab === "Colours" ? ["Primary", "Secondary", "Pearlescent", "Wheel colour"] : tab === "Wheels" ? ["Wheel type", "Wheel", "Tyres"] : tab === "Performance" ? ["Engine", "Brakes", "Transmission", "Suspension", "Armour", "Turbo"] : tab === "Visual" ? ["Spoiler", "Bumpers", "Skirts", "Exhaust", "Hood", "Window tint"] : tab === "Plates" ? ["Plate text", "Plate style"] : ["Extras", "Livery"]).map((l) => <Field key={l} label={l} />)}</div>}
        </Panel>
      </div>
      <SupportTable />
    </Frame>
  );
}

const WORLD_TABS = ["Missions", "Activities", "Properties", "Collectibles", "Statistics", "Wardrobe Unlocks", "Story Progression", "Map"];
const CLOTHING = ["Tops", "Undershirts", "Jackets", "Legs", "Shoes", "Hats", "Glasses", "Masks", "Gloves", "Watches", "Bracelets", "Ears", "Hair", "Tattoos", "Outfits"];
export function World() {
  const [tab, setTab] = useState(WORLD_TABS[0]);
  const [who, setWho] = useState("Michael");
  return (
    <Frame title="WORLD &" accent="PROGRESSION" tag="MISSIONS · COLLECTIBLES · WARDROBE · STORY" tabs={WORLD_TABS} tab={tab} setTab={setTab}>
      <div className="wk-grid main">
        {tab === "Wardrobe Unlocks" ? (
          <Panel icon="layers" title="Wardrobe Unlocks" note="Checkboxes are shown so the layout is visible. They are locked: which clothing items exist and how a save records them has not been validated, and no item list is invented.">
            <div className="wk-tabs" style={{ marginBottom: 10 }}>{["Michael", "Franklin", "Trevor"].map((c) => <button key={c} className={who === c ? "on" : ""} onClick={() => setWho(c)}>{c}</button>)}</div>
            <p className="small muted">Character: {who} (GTA V only)</p>
            <Checks items={CLOTHING} />
            <div className="wk-bar" style={{ marginTop: 12 }}>
              <button type="button" className="btn" disabled title="Not available: clothing unlock data is not validated">Unlock all supported clothing</button>
              <span className="faint small">“Supported” will mean items whose save representation is validated. Today that is none.</span>
            </div>
          </Panel>
        ) : (
          <Panel icon="file" title={tab}>
            <Research>{tab === "Story Progression" ? "Story progress is spread across many linked values. ModForge will only offer it once their dependencies are validated, because changing one value can break others." : `${tab} depend on values inside encrypted saves. No verified data source is connected, so nothing is listed.`}</Research>
          </Panel>
        )}
        <Panel icon="info" title="Story progression" note="Summary only. Nothing is read from the save yet.">
          <dl className="ss-kv wide"><dt>Missions completed</dt><dd>—</dd><dt>Completion</dt><dd>—</dd><dt>Collectibles</dt><dd>—</dd><dt>Properties owned</dt><dd>—</dd></dl>
        </Panel>
      </div>
      <SupportTable />
    </Frame>
  );
}
