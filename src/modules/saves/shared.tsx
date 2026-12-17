import { createContext, useContext, type ReactNode } from "react";
import type { DataStatus, Identified, SaveRecord, SaveSupportLevel } from "../../lib/api";
import { Pill } from "../../components/ui";

export type SectionId =
  | "overview" | "my-saves" | "ps5" | "pc" | "explorer" | "editor" | "character" | "vehicle"
  | "compare" | "backups" | "restore" | "import-export" | "settings"
  | "connect" | "consoles" | "library" | "history" | "cloud";

export interface StudioCtx {
  saves: SaveRecord[];
  reload: () => Promise<void>;
  selected: string | null;
  select: (id: string | null) => void;
  go: (s: SectionId) => void;
}
export const Ctx = createContext<StudioCtx | null>(null);
export function useStudio(): StudioCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error("Save Studio context missing");
  return c;
}

export const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

export const statusText: Record<DataStatus, string> = {
  readable: "Readable", editable: "Editable", "read-only": "Read-only", protected: "Protected", unsupported: "Unsupported",
};
export const statusTone: Record<DataStatus, "ok" | "warn" | "bad" | "plain"> = {
  readable: "ok", editable: "ok", "read-only": "plain", protected: "warn", unsupported: "bad",
};
export const supportText: Record<SaveSupportLevel, string> = {
  experimental: "Experimental", "read-only": "Read-only", "not-supported": "Not yet supported",
};
export const identText: Record<Identified, string> = {
  matches: "Consistent with reported layout", unverified: "Unverified", no_match: "Not recognised",
};
export const gameLabel: Record<string, string> = {
  "gta5-legacy": "GTA V Legacy", "gta5-enhanced": "GTA V Enhanced", rdr2: "Red Dead Redemption 2",
  "gta6-ps5": "GTA VI (PS5)", "ps5-unknown": "Unrecognised PS5 package",
};

export function StatusPill({ s }: { s: DataStatus }) {
  return <Pill tone={statusTone[s]}>{statusText[s]}</Pill>;
}
export function IdentPill({ i }: { i: Identified }) {
  return <Pill tone={i === "matches" ? "ok" : i === "unverified" ? "warn" : "bad"}>{identText[i]}</Pill>;
}
export function SupportPill({ s }: { s: SaveSupportLevel }) {
  return <Pill tone={s === "experimental" ? "warn" : s === "read-only" ? "plain" : "bad"}>{supportText[s]}</Pill>;
}

export function SavePicker({ value, onChange, filter, label = "Save" }:
  { value: string | null; onChange: (id: string | null) => void; filter?: (s: SaveRecord) => boolean; label?: string }): ReactNode {
  const { saves } = useStudio();
  const list = saves.filter((s) => !s.missing && (!filter || filter(s)));
  return (
    <div>
      <label htmlFor={`pick-${label}`}>{label}</label>
      <select id={`pick-${label}`} className="select" value={value ?? ""} onChange={(e) => onChange(e.target.value || null)} disabled={list.length === 0}>
        <option value="">{list.length ? "Choose a save…" : "No saves yet"}</option>
        {list.map((s) => <option key={s.id} value={s.id}>{s.name} — {gameLabel[s.gameId] ?? s.gameId}{s.origin === "import" ? " (imported)" : ""}</option>)}
      </select>
    </div>
  );
}
