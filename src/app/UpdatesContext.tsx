import { createContext, useCallback, useContext, useEffect, useMemo, useState, type ReactNode } from "react";
import { updates, type AppRelease, type UpdateStatus } from "../lib/api";
import { useApp } from "./AppContext";

/** One place holds the state of ModForge's own updates, so the title bar, sidebar, Overview and Updates page can never disagree. */
export type Phase =
  | { s: "idle" } | { s: "checking" } | { s: "current" } | { s: "unpublished" }
  | { s: "available"; release: AppRelease }
  | { s: "downloading"; release: AppRelease; done: number; total: number | null }
  | { s: "verifying"; release: AppRelease } | { s: "installing"; release: AppRelease } | { s: "restart"; release: AppRelease }
  | { s: "error"; message: string; during: "check" | "install" };

interface Ctx { status: UpdateStatus | null; phase: Phase; check: () => Promise<void>; install: () => Promise<void>; reload: () => Promise<void> }
const C = createContext<Ctx | null>(null);
export const useUpdates = () => {
  const c = useContext(C);
  if (!c) throw new Error("useUpdates must be used inside UpdatesProvider");
  return c;
};
const text = (e: unknown) => (e instanceof Error ? e.message : String(e));

export function UpdatesProvider({ children }: { children: ReactNode }) {
  const { settings } = useApp();
  const [status, setStatus] = useState<UpdateStatus | null>(null);
  const [phase, setPhase] = useState<Phase>({ s: "idle" });
  const reload = useCallback(async () => { try { setStatus(await updates.status()); } catch { /* the Updates page reports this itself */ } }, []);

  const check = useCallback(async () => {
    setPhase({ s: "checking" });
    try {
      const r = await updates.check();
      setPhase(r.state === "available" && r.release ? { s: "available", release: r.release } : { s: r.state === "unpublished" ? "unpublished" : "current" });
    } catch (e) { setPhase({ s: "error", message: text(e), during: "check" }); }
    await reload();
  }, [reload]);

  const install = useCallback(async () => {
    if (phase.s !== "available") return;
    const release = phase.release;
    setPhase({ s: "downloading", release, done: 0, total: null });
    const off = await updates.onProgress((p) => setPhase(p.phase !== "downloading" ? { s: p.phase, release } : { s: "downloading", release, done: p.done, total: p.total }));
    try { await updates.install(); setPhase({ s: "restart", release }); }
    catch (e) { setPhase({ s: "error", message: text(e), during: "install" }); }
    finally { off(); await reload(); }
  }, [phase, reload]);

  useEffect(() => { void reload(); }, [reload]);
  // One quiet check shortly after start, if the user allows it. It only looks; it never downloads.
  const auto = settings.update_auto_check !== "false" && status?.supported === true;
  useEffect(() => {
    if (!auto) return;
    const t = setTimeout(() => { setPhase((p) => { if (p.s === "idle") void check(); return p; }); }, 3500);
    return () => clearTimeout(t);
  }, [auto]); // eslint-disable-line react-hooks/exhaustive-deps

  const value = useMemo(() => ({ status, phase, check, install, reload }), [status, phase, check, install, reload]);
  return <C.Provider value={value}>{children}</C.Provider>;
}
