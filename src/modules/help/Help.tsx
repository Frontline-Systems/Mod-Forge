import type { ReactNode } from "react";
import { useNavigate } from "react-router-dom";
import { useApp } from "../../app/AppContext";
import { Icon } from "../../components/Icon";
import { Button, PageHead, Panel } from "../../components/ui";
import { api, platform } from "../../lib/api";

const Q: [string, ReactNode][] = [
  ["A game is missing from the library", "Open Games Library and choose Scan for Games. If it still does not appear, choose Add Game and pick the folder that holds the game's .exe file. ModForge checks the files, not the folder name."],
  ["Windows warns me about the installer", "ModForge is not yet signed with a Windows publisher certificate, so SmartScreen shows a warning for new versions. Only install copies from the official release page, and leave your antivirus on."],
  ["I want to undo a change", "Open Repair Centre to restore files a mod replaced, or Backup Centre to restore any backup. ModForge copies files before it replaces them."],
  ["Why can't I edit my GTA V saves?", "They are encrypted, and there is no authorised, verified way to change them yet. Finding, inspecting, comparing, backing up and restoring saves all work."],
  ["Does ModForge work with GTA Online or Red Dead Online?", "No. ModForge never changes GTA Online or Red Dead Online. FiveM is separate: it runs its own servers, and ModForge supports it for managing files and resources, never for cheating."],
];

export function Help() {
  const { info, notify } = useApp();
  const nav = useNavigate();
  const fail = (e: unknown) => notify("error", e instanceof Error ? e.message : String(e));

  async function copyReport() {
    try {
      const d = await api.diagnostics();
      const text = [`ModForge ${info.version}`, `System: ${info.os} ${info.arch}`, `Database: schema ${info.schemaVersion}, check ${d.dbCheck}`, "", "Latest log lines:", ...d.logTail].join("\n");
      await navigator.clipboard.writeText(text);
      notify("ok", "Report copied. Read it before you paste it anywhere.");
    } catch (e) { fail(e); }
  }

  return (
    <div className="page">
      <PageHead title="Help and Support" lede="Common answers, and how to report a problem." />
      <div className="cols wide-left">
        <Panel title="Common questions">
          {Q.map(([q, a], i) => <details className="faq" key={q} open={i === 0}><summary>{q}<Icon name="right" size={15} /></summary><p>{a}</p></details>)}
        </Panel>
        <div className="stack">
          <Panel title="Report a problem">
            <ol className="steps-list"><li>Copy the report. It has your version, Windows details and recent log lines, with your user folder name removed.</li><li>Open a new issue and paste it in, with what you were doing at the time.</li></ol>
            <div className="row" style={{ flexWrap: "wrap" }}>
              <Button variant="primary" onClick={() => void copyReport()}><Icon name="copy" size={15} />Copy report</Button>
              <Button onClick={() => void platform.openLink("issues").catch(fail)}><Icon name="external" size={15} />Open a new issue</Button>
              <Button variant="quiet" onClick={() => void api.openLocation("logs").catch(fail)}>Open log folder</Button>
            </div>
          </Panel>
          <Panel title="Keyboard">
            <dl className="keys"><dt><kbd>Ctrl</kbd> <kbd>K</kbd></dt><dd>Go to a page, game or setting</dd><dt><kbd>Ctrl</kbd> <kbd>B</kbd></dt><dd>Collapse or expand the sidebar</dd><dt><kbd>↑</kbd> <kbd>↓</kbd></dt><dd>Move through the sidebar</dd><dt><kbd>Esc</kbd></dt><dd>Close a dialog</dd></dl>
          </Panel>
          <Panel title="This copy">
            <p className="muted" style={{ margin: "0 0 12px" }}>ModForge {info.version} by Frontline Systems. Free, with no accounts and no usage tracking.</p>
            <div className="row"><Button small onClick={() => nav("/updates")}>Check for updates</Button><Button small variant="quiet" onClick={() => void platform.openLink("repository").catch(fail)}>Project page</Button></div>
          </Panel>
        </div>
      </div>
    </div>
  );
}
