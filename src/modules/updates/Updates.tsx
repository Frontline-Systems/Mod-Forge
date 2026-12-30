import { useNavigate } from "react-router-dom";
import { useApp } from "../../app/AppContext";
import { useUpdates } from "../../app/UpdatesContext";
import { Icon, type IconName } from "../../components/Icon";
import { Button, PageHead, Panel, Pill, Progress, Segmented, Switch } from "../../components/ui";
import { platform, updates } from "../../lib/api";
import { bytes, when } from "../../lib/format";

export function Updates() {
  const { info, settings, setSetting, notify } = useApp();
  const { status, phase, check, install, reload } = useUpdates();
  const nav = useNavigate();
  const busy = phase.s === "checking" || phase.s === "downloading" || phase.s === "verifying" || phase.s === "installing";
  const can = status?.supported !== false;
  const fail = (e: unknown) => notify("error", e instanceof Error ? e.message : String(e));

  const view: { icon: IconName; tone: string; title: string; text: string } = (() => {
    if (!can) return { icon: "info", tone: "", title: `ModForge ${info.version}`, text: "Updates install through the Windows app. This copy is running on another system." };
    switch (phase.s) {
      case "checking": return { icon: "refresh", tone: "spin", title: "Checking for updates", text: "Asking the official ModForge release page." };
      case "current": return { icon: "check", tone: "ok", title: "ModForge is up to date", text: `${info.version} is the newest version on the ${status?.channel} channel.` };
      case "unpublished": return { icon: "info", tone: "", title: "No releases on this channel yet", text: `Nothing has been published on the ${status?.channel} channel, or GitHub could not serve it. You have ${info.version}.` };
      case "available": return { icon: "downloads", tone: "hot", title: `ModForge ${phase.release.version} is ready`, text: `You have ${info.version}.${phase.release.published ? ` Released ${when(phase.release.published)}.` : ""} Your settings, mods and backups stay as they are.` };
      case "downloading": return { icon: "downloads", tone: "hot", title: `Downloading ${phase.release.version}`, text: phase.total ? `${bytes(phase.done)} of ${bytes(phase.total)}` : phase.done ? bytes(phase.done) : "Starting the download." };
      case "verifying": return { icon: "shield", tone: "hot", title: `Checking ${phase.release.version}`, text: "Making sure the download is signed by Frontline Systems." };
      case "installing": return { icon: "shield", tone: "hot", title: `Installing ${phase.release.version}`, text: "The signature is valid. ModForge will close and reopen on the new version." };
      case "restart": return { icon: "check", tone: "ok", title: "Restart to finish", text: `${phase.release.version} is in place. It starts the next time ModForge opens.` };
      case "error": return { icon: "warn", tone: "bad", title: phase.during === "check" ? "Could not check for updates" : "The update was not installed", text: phase.message };
      default: return { icon: "refresh", tone: "", title: `ModForge ${info.version}`, text: status?.lastCheck ? `Last checked ${when(status.lastCheck)}.` : "Not checked yet." };
    }
  })();

  return (
    <div className="page">
      <PageHead title="Updates" lede="Updates to ModForge itself. Mod updates are in Mod Centre." actions={<Button onClick={() => nav("/mods/updates")}>Mod updates</Button>} />
      {status?.rehearsal && <div className="banner warn">This is an update test build. It reads updates from the test feed on this PC and uses a throwaway signing key. Install a normal build when you have finished testing.</div>}
      <section className="up-state" data-tone={view.tone} aria-live="polite">
        <span className="up-ico"><Icon name={view.icon} size={30} /></span>
        <div className="up-text"><h2>{view.title}</h2><p>{view.text}</p>
          {phase.s === "downloading" && <Progress done={phase.done} total={phase.total ?? 0} />}</div>
        {phase.s === "available" ? <div className="row"><Button variant="quiet" onClick={() => void check()}>Check again</Button><Button variant="primary" onClick={() => void install()}>Download and install</Button></div>
          : phase.s === "restart" ? <Button variant="primary" onClick={() => void updates.restart().catch(fail)}>Restart ModForge</Button>
          : <Button disabled={busy || !can} onClick={() => void check()}>{phase.s === "checking" ? "Checking…" : "Check for updates"}</Button>}
      </section>
      {"release" in phase && phase.release.notes && <Panel title={`What's new in ${phase.release.version}`}><div className="notes">{phase.release.notes}</div></Panel>}

      <div className="cols" style={{ marginTop: 18 }}>
        <Panel title="How updates arrive">
          <div className="list">
            <div className="list-row row-between"><div><b>Channel</b><div className="muted small">{settings.update_channel === "development" ? "Early builds for testing. Expect rough edges." : "Finished releases only. Recommended."}</div></div>
              <Segmented label="Update channel" value={settings.update_channel as "stable" | "development"} onChange={(v) => { if (!busy) void setSetting("update_channel", v).then(reload).then(() => (can ? check() : undefined)); }} options={[{ value: "stable", label: "Stable" }, { value: "development", label: "Development" }]} /></div>
            <div className="list-row row-between"><div><b>Check when ModForge starts</b><div className="muted small">Only looks. Nothing downloads until you choose to.</div></div>
              <Switch label="Check when ModForge starts" checked={settings.update_auto_check !== "false"} onChange={(v) => void setSetting("update_auto_check", String(v))} /></div>
          </div>
        </Panel>
        <Panel title="Before anything is installed">
          <ul className="ticks">
            <li>The download must come from the official ModForge repository.</li>
            <li>Its signature must match the key built into this copy.</li>
            <li>Your database is copied first, so your settings can be recovered.</li>
          </ul>
        </Panel>
      </div>

      <div style={{ marginTop: 18 }}>
        <Panel title="Update history" aside={<Button small variant="quiet" onClick={() => void platform.openLink("releases").catch(fail)}><Icon name="external" size={14} />All releases</Button>}>
          {!status?.history.length ? <p className="muted" style={{ margin: 0 }}>This copy has not updated itself yet.</p> : (
            <div className="list">{status.history.map((h) => (
              <div className="list-row row-between" key={h.id}><div><b>{h.fromVersion} to {h.toVersion}</b><div className="muted small">{h.detail}</div></div>
                <div className="row"><span className="faint small">{when(h.finishedAt ?? h.startedAt)}</span><Pill tone={h.state === "installed" ? "ok" : h.state === "failed" ? "bad" : "warn"}>{h.state === "installed" ? "Installed" : h.state === "failed" ? "Not installed" : "In progress"}</Pill></div></div>))}</div>)}
        </Panel>
      </div>
    </div>
  );
}
