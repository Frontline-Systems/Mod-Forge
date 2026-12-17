import { Empty, PageHead, Panel } from "../../components/ui";

export function Downloads() {
  return (
    <div className="page">
      <PageHead title="Downloads" lede="A place for the downloads of future modules." />
      <Panel>
        <Empty title="Downloads are not available yet">
          This page is only a foundation so later modules have somewhere to plug in. This version does not download,
          store or install anything.
        </Empty>
      </Panel>
    </div>
  );
}
