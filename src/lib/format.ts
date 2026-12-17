export function bytes(n: number): string {
  if (n < 1024) return `${n} B`;
  const units = ["KB", "MB", "GB", "TB"];
  let v = n / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) { v /= 1024; i++; }
  return `${v >= 100 ? v.toFixed(0) : v.toFixed(1)} ${units[i]}`;
}

export function when(iso: string | null | undefined): string {
  if (!iso) return "Never";
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}

export function plural(n: number, one: string, many = one + "s"): string {
  return `${n} ${n === 1 ? one : many}`;
}

export const originLabel: Record<string, string> = {
  steam: "Steam", epic: "Epic Games", rockstar: "Rockstar Games Launcher", fivem: "FiveM folder", common: "Common folder", manual: "Chosen by you",
};

export function unixTime(secs: number | null | undefined): string {
  if (!secs) return "Unknown";
  return new Date(secs * 1000).toLocaleString(undefined, { day: "numeric", month: "short", year: "numeric", hour: "2-digit", minute: "2-digit" });
}

export const opLabel: Record<string, string> = {
  mods_folder_prepare: "Prepare mods folder", mod_import: "Import mod", mod_install: "Install mod", mod_uninstall: "Uninstall mod", mod_repair: "Repair mod",
};

export function unixDate(secs: number | null | undefined): string {
  if (!secs) return "";
  return new Date(secs * 1000).toLocaleDateString(undefined, { day: "numeric", month: "short", year: "numeric" });
}
