import { useCallback, useEffect, useState, type ReactNode } from "react";
import { saves as savesApi, type SaveRecord } from "../../lib/api";
import { PageHead, ErrorBanner } from "../../components/ui";
import { Ctx, type SectionId } from "./shared";
import { Overview } from "./Overview";
import { MySaves, Explorer } from "./MySaves";
import { Ps5Manager, PcManager } from "./Managers";
import { Editor, CharacterStudio, VehicleStudio } from "./Editors";
import { Comparison } from "./Comparison";
import { BackupManager, RestoreCentre } from "./Backups";
import { ImportExport } from "./ImportExport";
import { StudioSettings } from "./StudioSettings";



export interface ShellProps {
  title: string; lede: string; platform?: "pc" | "ps5";
  sections: { id: SectionId; label: string }[];
  render: (s: SectionId) => ReactNode;
}

/** The shared frame for Save Studio and the PS5 Save Manager: section tabs plus the saves context. */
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

const studioSections: { id: SectionId; label: string }[] = [
  { id: "overview", label: "Overview" },
  { id: "my-saves", label: "My Saves" },
  { id: "ps5", label: "PS5 Save Manager" },
  { id: "pc", label: "PC Save Manager" },
  { id: "explorer", label: "Save Explorer" },
  { id: "editor", label: "Save Editor" },
  { id: "character", label: "Character Studio" },
  { id: "vehicle", label: "Vehicle Studio" },
  { id: "compare", label: "Save Comparison" },
  { id: "backups", label: "Backup Manager" },
  { id: "restore", label: "Restore Centre" },
  { id: "import-export", label: "Import & Export" },
  { id: "settings", label: "Settings" },
];

export function SaveStudio() {
  return (
    <StudioShell title="Save Studio" lede="Find, inspect, back up and compare game saves. Nothing is overwritten without a verified backup first."
      sections={studioSections}
      render={(id) => ({
        overview: <Overview />, "my-saves": <MySaves />, ps5: <Ps5Manager />, pc: <PcManager />, explorer: <Explorer />,
        editor: <Editor />, character: <CharacterStudio />, vehicle: <VehicleStudio />, compare: <Comparison />,
        backups: <BackupManager />, restore: <RestoreCentre />, "import-export": <ImportExport />, settings: <StudioSettings />,
      } as Partial<Record<SectionId, ReactNode>>)[id] ?? null} />
  );
}
