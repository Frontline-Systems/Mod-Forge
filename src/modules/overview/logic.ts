import type { BackupRecord, CardGame, Operation } from "../../lib/api";

/** Things on this PC that need the user, worked out from recorded facts only. An empty list means nothing was found. */
export interface Todo { id: string; tone: "bad" | "warn" | "info"; title: string; text: string; action: string; to: string }

export function todos(games: CardGame[], ops: Operation[], backups: BackupRecord[], update: string | null): Todo[] {
  const out: Todo[] = [];
  const stuck = ops.filter((o) => o.status === "interrupted").length;
  if (stuck) out.push({ id: "ops", tone: "bad", title: stuck === 1 ? "A file operation was interrupted" : `${stuck} file operations were interrupted`, text: "ModForge recorded every step, so it can be undone safely.", action: "Recover", to: "/mods/history" });
  for (const g of games) for (const i of g.installations) if (!i.valid) out.push({ id: `inst-${i.id}`, tone: "warn", title: `${g.name} was not found where it was recorded`, text: i.folderExists ? "The folder exists but the game's files are missing." : i.path, action: "Locate", to: "/library" });
  const bad = backups.filter((b) => !b.verified).length;
  if (bad) out.push({ id: "unverified", tone: "warn", title: bad === 1 ? "One backup has not passed its check" : `${bad} backups have not passed their check`, text: "Verify it before you rely on it.", action: "Verify", to: "/backups" });
  if (update) out.push({ id: "update", tone: "info", title: `ModForge ${update} is available`, text: "Nothing installs until you choose to.", action: "View", to: "/updates" });
  return out;
}

/** The newest backup the user asked for. Automatic safety copies are not counted as one. */
export function latestBackup(b: BackupRecord[]): BackupRecord | null {
  return b.filter((x) => x.kind === "backup").sort((x, y) => y.createdAt.localeCompare(x.createdAt))[0] ?? null;
}
