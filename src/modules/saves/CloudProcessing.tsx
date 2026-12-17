import { useEffect, useState } from "react";
import { cloud, type CloudConsent, type CloudJob, type CloudOperation } from "../../lib/api";
import { bytes } from "../../lib/format";
import { useApp } from "../../app/AppContext";
import { Button, Dialog, Panel, Pill } from "../../components/ui";
import { SavePicker, msg, useStudio } from "./shared";

/** Upload to the Save Cloud. Nothing is sent without the user confirming the exact summary shown here. */
export function CloudProcessing() {
  const { selected, select } = useStudio();
  const { notify } = useApp();
  const [ops, setOps] = useState<CloudOperation[] | null>(null);
  const [host, setHost] = useState("");
  const [loadErr, setLoadErr] = useState<string | null>(null);
  const [op, setOp] = useState<string>("");
  const [consent, setConsent] = useState<CloudConsent | null>(null);
  const [ack, setAck] = useState(false);
  const [busy, setBusy] = useState(false);
  const [job, setJob] = useState<CloudJob | null>(null);

  useEffect(() => {
    cloud.capabilities().then((c) => { setOps(c.operations); setHost(c.host); }).catch((e) => setLoadErr(msg(e)));
  }, []);
  const chosen = ops?.find((o) => o.id === op);

  async function review() {
    if (!selected || !op) return;
    try { setConsent(await cloud.consent(selected, op)); setAck(false); } catch (e) { notify("error", msg(e)); }
  }
  async function send() {
    if (!selected || !consent) return;
    setBusy(true);
    try { setJob(await cloud.submit(selected, consent.operation, consent.blake3)); setConsent(null); notify("ok", "Uploaded. You can delete the cloud copy at any time."); }
    catch (e) { notify("error", msg(e)); } finally { setBusy(false); }
  }
  async function refresh() { if (job) try { setJob(await cloud.job(job.id)); } catch (e) { notify("error", msg(e)); } }
  async function remove() { if (job) try { await cloud.deleteJob(job.id); setJob(null); notify("ok", "Deleted from the cloud."); } catch (e) { notify("error", msg(e)); } }

  return (
    <Panel title="Cloud processing" aside={<Pill tone="warn">Experimental</Pill>}>
      <p className="muted small">Local processing is always preferred. Cloud processing is used only when a capability needs it and the service reports it as operational. You will see exactly what is sent, and confirm, before anything leaves this PC.</p>
      {loadErr && <p className="muted small" style={{ marginTop: 8 }}>{loadErr}</p>}
      {ops && (
        <div className="stack" style={{ marginTop: 10 }}>
          <p className="faint small">Service: <span className="mono">{host}</span></p>
          <ul className="list">{ops.map((o) => (
            <li key={o.id} className="list-row"><span><span className="mono">{o.id}</span><div className="muted small">{o.note}</div></span>
              <Pill tone={o.available ? "ok" : "plain"}>{o.available ? "Operational" : o.state === "capability_unavailable" ? "Capability unavailable" : o.state}</Pill></li>
          ))}</ul>
          {!ops.some((o) => o.available) && <div className="banner warn">No processing capability is available right now, so nothing can be uploaded.</div>}
          <SavePicker value={selected} onChange={select} label="Save to process" />
          <div className="row">
            <select className="select" aria-label="Operation" value={op} onChange={(e) => setOp(e.target.value)}>
              <option value="">Choose an operation…</option>
              {ops.map((o) => <option key={o.id} value={o.id} disabled={!o.available}>{o.id}{o.available ? "" : " (unavailable)"}</option>)}
            </select>
            <Button variant="primary" disabled={!selected || !chosen?.available} onClick={review}>Review what will be sent…</Button>
          </div>
        </div>
      )}
      {job && (
        <div className="stack" style={{ marginTop: 14 }}>
          <p>Job <span className="mono small">{job.id}</span>: <strong>{job.state}</strong>{job.error && <> — {job.error}</>}</p>
          <div className="row"><Button onClick={refresh}>Refresh</Button><Button variant="danger" onClick={remove}>Delete from cloud</Button></div>
        </div>
      )}
      {consent && (
        <Dialog title="Send this save to the cloud?" onClose={() => setConsent(null)}
          actions={<><Button onClick={() => setConsent(null)}>Cancel</Button><Button variant="primary" disabled={!ack || busy} onClick={send}>{busy ? "Uploading…" : "Upload"}</Button></>}>
          <p>Destination: <strong className="mono">{consent.host}</strong> (encrypted in transit when the address is https).</p>
          <p style={{ marginTop: 8 }}><strong>Leaves this PC</strong></p>
          <ul className="list">{consent.leavesPc.map((x) => <li key={x} className="list-row small">{x}</li>)}</ul>
          <p style={{ marginTop: 8 }}><strong>Stays on this PC</strong></p>
          <ul className="list">{consent.staysOnPc.map((x) => <li key={x} className="list-row small">{x}</li>)}</ul>
          <p className="muted small" style={{ marginTop: 8 }}>
            {bytes(consent.bytes)}. {consent.retentionHours ? `The service deletes finished jobs after ${consent.retentionHours} h` : "Retention period not stated by the service"}; you can delete it sooner from here. {consent.maxUploadBytes ? `Upload limit ${bytes(consent.maxUploadBytes)}.` : ""}
          </p>
          <label className="row small" style={{ marginTop: 10, gap: 8 }}>
            <input type="checkbox" checked={ack} onChange={(e) => setAck(e.target.checked)} /> I understand and agree to upload this file to {consent.host}.
          </label>
        </Dialog>
      )}
    </Panel>
  );
}
