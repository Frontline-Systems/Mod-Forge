import { useState } from "react";
import { onProgress, type Capability, type Progress } from "../../lib/api";

export const phaseText: Record<Progress["phase"], string> = {
  copy: "Copying files", verify: "Verifying copies", restore: "Restoring files", safety: "Saving a safety backup first",
};

/** Run an async job while showing live progress events from the native side. */
export function useProgress() {
  const [p, setP] = useState<Progress | null>(null);
  async function track<T>(fn: () => Promise<T>): Promise<T> {
    const un = await onProgress(setP);
    try { return await fn(); } finally { un(); setP(null); }
  }
  return { p, track };
}

export const msg = (e: unknown) => (e instanceof Error ? e.message : String(e));

export const supportText: Record<Capability["support"], string> = {
  experimental: "Experimental", "read-only": "Read-only", "not-supported": "Not yet supported",
};

export const WORKFLOW = ["Select game", "Inspect files", "Choose operation", "Preview", "Back up", "Confirm", "Execute", "Validate"];
