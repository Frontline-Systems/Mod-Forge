import { useNavigate } from "react-router-dom";
import { ALL } from "../../app/nav";
import { Icon, type IconName } from "../../components/Icon";
import { Button } from "../../components/ui";

type Id = "discover" | "graphics" | "performance" | "hardware" | "downloads";
const TEXT: Record<Id, { what: string; will: string[]; today?: { text: string; label: string; to: string } }> = {
  discover: { what: "A place to find games ModForge supports and see what it can do for each one before you install anything.", will: ["Supported games and what works for each", "New integrations as they are added", "Links to official sources only"],
    today: { text: "The Overview already lists what ModForge can do for each supported game.", label: "Open Overview", to: "/overview" } },
  graphics: { what: "Change a game's graphics settings without starting it, with a backup taken before anything is written.", will: ["Resolution, textures, shadows, reflections and draw distance", "Ray tracing, DLSS, FSR, XeSS and frame generation where the game has them", "Your own presets, and one-click return to the original settings", "Only options the selected game really supports"],
    today: { text: "GTA V Legacy settings can already be edited: open the game from the library, then Graphics Settings.", label: "Open Games Library", to: "/library" } },
  performance: { what: "Measure how a game really runs. No boost buttons and no invented FPS gains.", will: ["FPS and frame-time graphs", "CPU, GPU, RAM and VRAM use, and temperatures", "Recorded benchmarks you can compare over time", "Nothing that breaks a game's or an anti-cheat's rules"] },
  hardware: { what: "What is inside this PC, read from Windows and the graphics driver.", will: ["Processor, graphics card, motherboard and memory", "Drives, free space and displays", "Driver versions and supported features", "AMD, NVIDIA and Intel"] },
  downloads: { what: "One queue for the files ModForge fetches for you, such as mod updates from their official pages.", will: ["Progress, pause and retry", "Checks on every file before it is used", "Nothing downloaded without your say-so"],
    today: { text: "Updates to ModForge itself show their own progress on the Updates page.", label: "Open Updates", to: "/updates" } },
};

/** A module that does not exist yet. It says what is coming and when, and offers no controls that pretend to work. */
export function Planned({ id }: { id: Id }) {
  const nav = useNavigate();
  const it = ALL.find((x) => x.id === id)!;
  const t = TEXT[id];
  return (
    <div className="page planned">
      <div className="planned-ico"><Icon name={it.icon as IconName} size={34} /></div>
      <h1 className="title">{it.label}</h1>
      <p className="lede">{t.what}</p>
      <p className="planned-state"><Icon name="clock" size={16} />Not built yet. Planned for Phase {it.phase}.</p>
      <h2 className="section-title">What it will do</h2>
      <ul>{t.will.map((w) => <li key={w}>{w}</li>)}</ul>
      {t.today && <div className="planned-today"><p>{t.today.text}</p><Button onClick={() => nav(t.today!.to)}>{t.today.label}</Button></div>}
    </div>
  );
}
