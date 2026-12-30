import { useEffect, useMemo, useRef, useState, type KeyboardEvent } from "react";
import { useNavigate } from "react-router-dom";
import { Icon, type IconName } from "../components/Icon";
import { manage, type CardGame } from "../lib/api";
import { SECTIONS } from "../modules/settings/sections";
import { ALL, stageLabel } from "./nav";
import { match, type Command } from "./commandMatch";

type Cmd = Command & { run: () => void };

/** Ctrl+K: go to any page, settings section or recorded game. It only navigates; it never changes anything. */
export function Palette({ onClose }: { onClose: () => void }) {
  const nav = useNavigate();
  const [q, setQ] = useState("");
  const [at, setAt] = useState(0);
  const [games, setGames] = useState<CardGame[]>([]);
  const list = useRef<HTMLDivElement>(null);
  const back = useRef(document.activeElement as HTMLElement | null);
  useEffect(() => { manage.overview().then(setGames).catch(() => {}); const b = back.current; return () => b?.focus?.(); }, []);

  const all = useMemo<Cmd[]>(() => {
    const go = (to: string) => () => { onClose(); nav(to); };
    return [
      ...ALL.map((i) => ({ id: i.id, label: i.label, hint: i.stage === "planned" ? stageLabel(i)! : "Page", icon: i.icon, words: i.words, run: go(i.to) })),
      ...games.filter((g) => g.installations.length).map((g) => ({ id: "g-" + g.id, label: g.name, hint: "Game", icon: "gamepad", run: go(`/library?q=${encodeURIComponent(g.name)}`) })),
      ...SECTIONS.map((s) => ({ id: "s-" + s.id, label: s.label, hint: "Settings", icon: s.icon, words: s.words, run: go(`/settings?s=${s.id}`) })),
    ];
  }, [games, nav, onClose]);
  const shown = useMemo(() => match(all, q), [all, q]);
  const i = Math.min(at, Math.max(0, shown.length - 1));

  function keys(e: KeyboardEvent) {
    if (e.key === "Escape") { e.preventDefault(); onClose(); }
    else if (e.key === "Enter") { e.preventDefault(); shown[i]?.run(); }
    else if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const n = (i + (e.key === "ArrowDown" ? 1 : -1) + shown.length) % Math.max(1, shown.length);
      setAt(n); list.current?.children[n]?.scrollIntoView({ block: "nearest" });
    } else if (e.key === "Tab") e.preventDefault();
  }

  return (
    <div className="scrim top" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div className="palette" role="dialog" aria-modal="true" aria-label="Go to" onKeyDown={keys}>
        <label className="palette-in"><Icon name="search" size={18} />
          <input autoFocus role="combobox" aria-expanded="true" aria-controls="palette-list" aria-activedescendant={shown[i] ? `cmd-${shown[i].id}` : undefined} aria-label="Go to a page, game or setting" placeholder="Go to a page, game or setting" value={q} onChange={(e) => { setQ(e.target.value); setAt(0); }} />
          <kbd>Esc</kbd></label>
        <div className="palette-list" id="palette-list" role="listbox" ref={list}>
          {shown.map((c, n) => (
            <button key={c.id} id={`cmd-${c.id}`} role="option" aria-selected={n === i} tabIndex={-1} onMouseMove={() => setAt(n)} onClick={c.run}>
              <Icon name={c.icon as IconName} size={17} /><span>{c.label}</span><small>{c.hint}</small></button>))}
        </div>
        {shown.length === 0 && <p className="palette-none">Nothing matches “{q}”.</p>}
      </div>
    </div>
  );
}
