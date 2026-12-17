import { Empty, PageHead, Panel, Pill } from "../../components/ui";

export function Store() {
  return (
    <div className="page">
      <PageHead title="ModForge Store" lede="A future home for verified mods. Nothing here is available yet." />
      <Panel title="Status" aside={<Pill>Unavailable</Pill>}>
        <Empty title="Not built yet">There is no store, no catalogue and no downloads. Mods are imported from files you choose, in the Mod Installer inside each game.</Empty>
      </Panel>
    </div>
  );
}
