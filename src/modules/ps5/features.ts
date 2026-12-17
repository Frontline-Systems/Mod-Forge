/** The single list of PS5 Save Manager capabilities and their honest status. Docs mirror this table. */
export type Status = "supported" | "tested" | "experimental" | "research" | "unavailable";
export const statusLabel: Record<Status, string> = {
  supported: "Supported", tested: "Tested", experimental: "Experimental", research: "Research required", unavailable: "Unavailable",
};
export interface FeatureRow { label: string; status: Status; note: string }

export const features: FeatureRow[] = [
  { label: "Import a PS5 save package you already have", status: "tested", note: "Verified copy, original untouched. Automated tests on synthetic files only." },
  { label: "Export a copy", status: "tested", note: "Never overwrites, never writes into a game folder." },
  { label: "Backup, verify and restore (files on this PC)", status: "tested", note: "Shared backup engine. Restoring does not write to a console." },
  { label: "Identify GTA VI package by file name", status: "experimental", note: "Name pattern reported by third parties; not verified on real files." },
  { label: "Compare two saves by size and hash", status: "tested", note: "File level only." },
  { label: "My Consoles (local labels)", status: "supported", note: "Labels only. No connection or account details are stored." },
  { label: "Transfer history", status: "tested", note: "Records what ModForge itself did." },
  { label: "Cloud status and consent-gated upload", status: "experimental", note: "Tested locally with a test operation. No PS5 capability is offered." },
  { label: "Connect to a PS5 / discover a console", status: "research", note: "No PC-side interface for Data Transfer is documented by Sony. Not built." },
  { label: "Transfer a save to or from a console", status: "research", note: "Same blocker. Not built, never tested on hardware." },
  { label: "PS5 save decrypt, resign, re-encrypt", status: "unavailable", note: "Needs an authorised external service or a legitimate method. None exists in ModForge." },
  { label: "GTA VI Character Studio and Vehicle Studio", status: "unavailable", note: "No legitimate test data or verified structures. No invented identifiers." },
  { label: "Save editing", status: "unavailable", note: "No verified editable fields." },
  { label: "GTA V PS5", status: "research", note: "Later target, after GTA VI." },
];
