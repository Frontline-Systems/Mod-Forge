import type { ReactNode } from "react";
import { StudioShell } from "../saves/SaveStudio";
import type { SectionId } from "../saves/shared";
import { Explorer } from "../saves/MySaves";
import { Editor, CharacterStudio, VehicleStudio } from "../saves/Editors";
import { BackupManager, RestoreCentre } from "../saves/Backups";
import { StudioSettings } from "../saves/StudioSettings";
import { ConnectPs5, GameLibrary, MyConsoles, Ps5MySaves, Ps5Overview, SaveCloudSection, TransferHistory } from "./Parts";

const sections: { id: SectionId; label: string }[] = [
  { id: "overview", label: "Overview" }, { id: "connect", label: "Connect PS5" }, { id: "consoles", label: "My Consoles" },
  { id: "library", label: "Game Library" }, { id: "my-saves", label: "My Saves" }, { id: "explorer", label: "Save Explorer" },
  { id: "editor", label: "Save Studio" }, { id: "character", label: "Character Studio" }, { id: "vehicle", label: "Vehicle Studio" },
  { id: "cloud", label: "Save Cloud" }, { id: "backups", label: "Backup Manager" }, { id: "restore", label: "Restore Centre" },
  { id: "history", label: "Transfer History" }, { id: "settings", label: "Settings" },
];

export function Ps5SaveManager() {
  return (
    <StudioShell title="PS5 Save Manager" platform="ps5" sections={sections}
      lede="Manage PS5 save packages you have imported. Console connection and PS5 save processing are not available yet."
      render={(id) => ({
        overview: <Ps5Overview />, connect: <ConnectPs5 />, consoles: <MyConsoles />, library: <GameLibrary />, "my-saves": <Ps5MySaves />,
        explorer: <Explorer />, editor: <Editor />, character: <CharacterStudio />, vehicle: <VehicleStudio />, cloud: <SaveCloudSection />,
        backups: <BackupManager />, restore: <RestoreCentre />, history: <TransferHistory />, settings: <StudioSettings />,
      } as Partial<Record<SectionId, ReactNode>>)[id] ?? null} />
  );
}
