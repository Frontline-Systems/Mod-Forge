import { useNavigate } from "react-router-dom";
import { installer, type StudioContext } from "../../lib/api";
import { useLoad } from "../../lib/useLoad";
import { Button, Panel, Pill } from "../../components/ui";

const supportTone = { experimental: "warn", unavailable: "plain" } as const;

export function ModsSettings({ ctx }: { ctx: StudioContext }) {
  const nav = useNavigate();
  const adapters = useLoad(installer.adapters);
  return (
    <div className="stack">
      <Panel title="Protections">
        <p className="muted" style={{ margin: "0 0 10px", maxWidth: "74ch" }}>These are always on and cannot be switched off.</p>
        <div className="list">
          {["Every change is previewed, and you confirm it before anything is written.", "Files ModForge replaces are saved in a verified safety backup first.", "Every operation is recorded, so an unfinished one can be recovered.", "Your original game files are only read, never edited in place."].map((t) => <div className="list-row" key={t}>{t}</div>)}
        </div>
      </Panel>
      <Panel title="Game support">
        <p className="muted" style={{ margin: "0 0 10px", maxWidth: "74ch" }}>Each game has its own adapter. A game stays unavailable until its adapter has been written and verified. You are working with <strong>{ctx.game.name}</strong>.</p>
        <div className="list">{(adapters.data ?? []).map((a) => (
          <div className="list-row" key={a.gameId}><div className="row"><strong>{a.name}</strong><Pill tone={supportTone[a.status]}>{a.status === "experimental" ? "Experimental" : "Unavailable"}</Pill>{a.gameId === ctx.game.id && <Pill tone="ok">Selected</Pill>}</div>
            <div className="muted small">{a.reason}</div></div>))}</div>
      </Panel>
      <Panel title="Related settings">
        <div className="row" style={{ flexWrap: "wrap" }}>
          <Button small onClick={() => nav("/settings")}>Application settings</Button>
          <Button small variant="quiet" onClick={() => nav("/backups")}>Backup location and backups</Button>
          <Button small variant="quiet" onClick={() => nav("/runtime")}>Runtime Centre</Button>
        </div>
        <div className="faint small" style={{ marginTop: 8 }}>Mods Centre has no options of its own to store yet. Your mods, profiles, records and backups are unchanged from before this page existed.</div>
      </Panel>
    </div>
  );
}
