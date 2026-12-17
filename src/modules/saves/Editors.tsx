import { Empty, Panel } from "../../components/ui";
import { useStudio } from "./shared";

function NotSupported({ title, what }: { title: string; what: string }) {
  const { go } = useStudio();
  return (
    <Panel>
      <Empty title={`${title} is not supported yet`}>
        {what} ModForge will not edit a save until its format and checksums have been validated for that game, and it will always take a verified backup first.
        <p className="faint small" style={{ marginTop: 10 }}>
          For now you can <a href="#" onClick={(e) => { e.preventDefault(); go("explorer"); }}>inspect</a> and <a href="#" onClick={(e) => { e.preventDefault(); go("backups"); }}>back up</a> saves.
        </p>
      </Empty>
    </Panel>
  );
}
export const Editor = () => <NotSupported title="The Save Editor" what="No game has a validated edit path in this build, on PC or PS5. Any future edit workflow will be: back up, edit a copy, validate, then write." />;
export const CharacterStudio = () => <NotSupported title="Character Studio" what="Character data is inside encrypted save payloads that ModForge cannot read yet." />;
export const VehicleStudio = () => <NotSupported title="Vehicle Studio" what="Vehicle data is inside encrypted save payloads that ModForge cannot read yet." />;
