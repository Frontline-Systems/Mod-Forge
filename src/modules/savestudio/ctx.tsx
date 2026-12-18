import { createContext, useContext, type ReactNode } from "react";
import type { GameCapabilities, SaveBackupEntry, SaveLocation, SaveRecord, SaveSupportLevel } from "../../lib/api";
import { Pill } from "../../components/ui";

export type Section =
  | "overview" | "library" | "saves" | "editor" | "character" | "vehicle" | "world"
  | "explorer" | "compare" | "backups" | "restore" | "import-export" | "settings";

export interface StudioCtx {
  saves: SaveRecord[];
  locations: SaveLocation[];
  backups: SaveBackupEntry[];
  caps: GameCapabilities[];
  loaded: boolean;
  reload: () => Promise<void>;
  scan: (gameId?: string, silent?: boolean) => Promise<void>;
  scanning: boolean;
  selected: string | null;
  select: (id: string | null) => void;
  /** Bumps whenever the user opens a save, so lists of recently opened saves refresh. */
  openedTick: number;
  /** Changes staged but not yet written, per save id. Kept when switching workspaces. Empty until a game's format can be edited. */
  pending: Record<string, { field: string; value: string }[]>;
  setPending: (saveId: string, changes: { field: string; value: string }[]) => void;
  go: (s: Section) => void;
}
export const Ctx = createContext<StudioCtx | null>(null);
export function useStudio(): StudioCtx {
  const c = useContext(Ctx);
  if (!c) throw new Error("Save Studio context missing");
  return c;
}

export const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

/** The PC games Save Studio covers. Editions stay separate. */
export const PC_GAMES: { id: string; name: string; edition: string }[] = [
  { id: "gta5-legacy", name: "Grand Theft Auto V", edition: "Legacy" },
  { id: "gta5-enhanced", name: "Grand Theft Auto V", edition: "Enhanced" },
  { id: "rdr2", name: "Red Dead Redemption 2", edition: "PC" },
];
export const gameTitle = (id: string) => { const g = PC_GAMES.find((x) => x.id === id); return g ? `${g.name}${g.edition === "PC" ? "" : " " + g.edition}` : id; };
export const artName = (id: string) => (id === "rdr2" ? "Red Dead Redemption 2" : id === "gta5-enhanced" ? "Grand Theft Auto V Enhanced" : "Grand Theft Auto V Legacy");

export const supportText: Record<SaveSupportLevel, string> = { experimental: "Experimental", "read-only": "Read-only", "not-supported": "Not supported yet" };
export function SupportPill({ s }: { s: SaveSupportLevel }): ReactNode {
  return <Pill tone={s === "experimental" ? "warn" : s === "read-only" ? "plain" : "bad"}>{supportText[s]}</Pill>;
}

export const slotOf = (name: string) => { const m = /(\d{4})$/.exec(name); return m ? Number(m[1]) + 1 : null; };

export function backupsFor(backups: SaveBackupEntry[], saveId: string) {
  return backups.filter((b) => b.saveId === saveId && b.backup.kind === "backup").map((b) => b.backup).sort((a, b) => b.createdAt.localeCompare(a.createdAt));
}

/** Integrity from what ModForge actually checked: the header/length check and whether the file is still there. */
export function integrity(s: SaveRecord): { tone: "ok" | "warn" | "bad"; label: string } {
  if (s.missing) return { tone: "bad", label: "File missing" };
  if (s.identified === "matches") return { tone: "ok", label: "Layout consistent" };
  if (s.identified === "unverified") return { tone: "warn", label: "Unverified" };
  return { tone: "bad", label: "Not recognised" };
}

/** Profile = the folder the save sits in (Rockstar names it by account/profile id). Shown as-is, not interpreted. */
export const profileOf = (path: string) => { const p = path.split(/[\\/]/).filter(Boolean); return p.length >= 2 ? p[p.length - 2] : ""; };
/** Newest-modified save that is present and recognised, for a "suggested" pick. Never selected automatically. */
export function suggestSave(saves: SaveRecord[], gameId?: string): SaveRecord | null {
  const ok = saves.filter((s) => !s.missing && s.identified !== "no_match" && (!gameId || s.gameId === gameId));
  return ok.sort((a, b) => (b.modified ?? 0) - (a.modified ?? 0))[0] ?? null;
}
