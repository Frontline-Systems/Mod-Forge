import { useCallback, useEffect, useState, type ReactNode } from "react";
import { saves as savesApi, type SaveRecord } from "../../lib/api";
import { PageHead, ErrorBanner } from "../../components/ui";
import { Ctx, type SectionId } from "./shared";



export interface ShellProps {
  title: string; lede: string; platform?: "pc" | "ps5";
  sections: { id: SectionId; label: string }[];
  render: (s: SectionId) => ReactNode;
}

/** The frame the PS5 Save Manager uses (Save Studio V3 for PC has its own in modules/savestudio): section tabs plus the saves context. */
export function StudioShell({ title, lede, platform, sections, render }: ShellProps) {
  const [section, setSection] = useState<SectionId>(sections[0].id);
  const [saves, setSaves] = useState<SaveRecord[]>([]);
  const [selected, setSelected] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const reload = useCallback(async () => {
    try { const all = await savesApi.list(); setSaves(platform ? all.filter((x) => x.platform === platform) : all); setError(null); }
    catch (e) { setError(e instanceof Error ? e.message : String(e)); }
  }, [platform]);
  useEffect(() => { void reload(); }, [reload]);

  return (
    <Ctx.Provider value={{ saves, reload, selected, select: setSelected, go: setSection }}>
      <PageHead title={title} lede={lede} />
      {error && <ErrorBanner message={error} />}
      <div className="tabs" role="tablist" aria-label={`${title} sections`} style={{ flexWrap: "wrap" }}>
        {sections.map((s) => (
          <button key={s.id} role="tab" aria-selected={section === s.id} className="tab" onClick={() => setSection(s.id)}>{s.label}</button>
        ))}
      </div>
      <div role="tabpanel">{render(section)}</div>
    </Ctx.Provider>
  );
}
