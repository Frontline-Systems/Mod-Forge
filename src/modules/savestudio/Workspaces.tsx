import type { ReactNode } from "react";
import { Empty, Pill } from "../../components/ui";
import { SupportPill, gameTitle, useStudio, PC_GAMES } from "./ctx";

/** What a game-specific workspace needs, and why it is switched off. Declared per game by the backend adapters. */
function Workspace({ title, lede, needs, ids }: { title: string; lede: string; needs: string[]; ids: string[] }): ReactNode {
  const { caps } = useStudio();
  return (
    <div className="ss-page">
      <div className="ss-head"><h2>{title}</h2><Pill tone="bad">Not available yet</Pill></div>
      <p className="muted" style={{ maxWidth: "70ch" }}>{lede}</p>
      <div className="ss-locked" aria-disabled="true">
        {needs.map((n) => <span key={n} className="ss-chip">{n}</span>)}
      </div>
      <h3 className="ss-h">Support by game</h3>
      <table className="fx">
        <thead><tr><th>Game</th><th>Reading values</th><th>Editing</th><th>Why</th></tr></thead>
        <tbody>{PC_GAMES.map((g) => {
          const c = caps.find((x) => x.gameId === g.id)?.capabilities ?? [];
          const read = c.find((x) => x.id === "read"), edit = c.find((x) => x.id === "edit");
          return <tr key={g.id}><td>{gameTitle(g.id)}</td><td>{read ? <SupportPill s={read.support} /> : "—"}</td><td>{edit ? <SupportPill s={edit.support} /> : "—"}</td><td className="muted small">{read?.note}</td></tr>;
        })}</tbody>
      </table>
      <p className="faint small" style={{ marginTop: 12 }}>
        ModForge does not invent save offsets, encryption methods, character, vehicle or progression IDs. A control on this page is enabled only after the game's format is validated and an edit has been tested on authorised save copies. {ids.length > 0 && `Research notes: ${ids.join(", ")}.`}
      </p>
    </div>
  );
}

export const Editor = () => (
  <div className="ss-page">
    <div className="ss-head"><h2>Save Editor</h2><Pill tone="bad">Not available yet</Pill></div>
    <p className="muted" style={{ maxWidth: "70ch" }}>The editing workspace (money, statistics, health, weapons, inventory, skills, progression, unlockables) has not been enabled, because no game's PC save format has been validated for writing. When it is, edits will go: verified backup, edit a copy, validate, then write.</p>
    <Capabilities />
  </div>
);

function Capabilities() {
  const { caps } = useStudio();
  return (
    <>
      <h3 className="ss-h">Declared capabilities</h3>
      <div className="ss-caps">{caps.map((g) => (
        <section key={g.gameId} className="ss-box">
          <h4>{g.name}{g.edition === "PC" ? "" : ` ${g.edition}`}</h4>
          <table className="fx"><tbody>{g.capabilities.map((c) => (
            <tr key={c.id}><td>{c.label}</td><td><SupportPill s={c.support} /></td><td className="muted small">{c.note}</td></tr>
          ))}</tbody></table>
        </section>
      ))}</div>
      <div className="ss-locked" aria-disabled="true" style={{ marginTop: 14 }}>
        {["Undo", "Redo", "Reset changes", "Save as", "Apply changes"].map((n) => <button key={n} type="button" className="btn small" disabled title="No editable game in this build">{n}</button>)}
      </div>
    </>
  );
}

export const Character = () => (
  <Workspace title="Character Studio" ids={["Michael, Franklin and Trevor (GTA V)", "Arthur Morgan and John Marston (RDR2)"]}
    lede="Clothing, outfits, accessories, hairstyles, tattoos, uniforms and outfit presets live inside each game's encrypted save data. ModForge has not validated how any of it is stored, so it will not guess at clothing IDs or combinations, and no character preview is shown."
    needs={["Character selection", "Clothing & outfits", "Accessories", "Hairstyles & facial hair", "Tattoos", "Uniforms", "Outfit presets", "Import / export outfits"]} />
);
export const Vehicle = () => (
  <Workspace title="Vehicle Studio" ids={[]}
    lede="Saved vehicles, garages, colours, wheels, upgrades, plates and liveries are stored inside encrypted save data. No verified vehicle data source is connected, so nothing is listed or changed."
    needs={["Vehicle selection", "Garage management", "Colours", "Wheels", "Performance upgrades", "Visual modifications", "Number plates", "Extras & liveries", "Presets"]} />
);
export const World = () => (
  <Workspace title="World & Progression" ids={[]}
    lede="Missions, activities, properties, collectibles, statistics, story progress and map discovery depend on values inside encrypted saves. Changing one value can break others, so ModForge will only offer these once the dependencies between them are validated."
    needs={["Missions", "Side activities", "Properties", "Collectibles", "Achievements & statistics", "Unlockables", "Story progression", "Game completion", "Map discovery"]} />
);
void Empty;
