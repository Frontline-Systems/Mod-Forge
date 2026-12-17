import { useState } from "react";
import { api } from "../../lib/api";
import { when } from "../../lib/format";
import { useLoad } from "../../lib/useLoad";
import { useApp } from "../../app/AppContext";
import { Button, Empty, ErrorBanner, PageHead, Panel } from "../../components/ui";

export function Profiles() {
  const { notify } = useApp();
  const { data, error, reload } = useLoad(() => Promise.all([api.listProfiles(), api.listGames()]));
  const [name, setName] = useState("");
  const [gameId, setGameId] = useState("");
  const fail = (e: unknown) => notify("error", e instanceof Error ? e.message : String(e));

  async function create() {
    try {
      await api.createProfile(name, gameId || null);
      setName("");
      await reload();
    } catch (e) { fail(e); }
  }
  async function remove(id: number) {
    try { await api.deleteProfile(id); await reload(); } catch (e) { fail(e); }
  }

  const [profiles, games] = data ?? [[], []];
  const gameName = (id: string | null) => games.find((g) => g.id === id)?.name ?? "Any game";

  return (
    <div className="page">
      <PageHead title="Profiles" lede="Profiles currently store a name and an optional game. Per-profile mods, settings and backups arrive with later modules." />
      {error && <ErrorBanner message={error} />}
      <div className="stack">
        <Panel title="New profile">
          <form className="row" style={{ alignItems: "flex-end", flexWrap: "wrap" }} onSubmit={(e) => { e.preventDefault(); void create(); }}>
            <div className="field"><label htmlFor="pname">Name</label>
              <input id="pname" className="input" style={{ width: 240 }} value={name} maxLength={60} onChange={(e) => setName(e.target.value)} /></div>
            <div className="field"><label htmlFor="pgame">Game</label>
              <select id="pgame" className="select" value={gameId} onChange={(e) => setGameId(e.target.value)}>
                <option value="">Any game</option>
                {games.map((g) => <option key={g.id} value={g.id}>{g.name}</option>)}
              </select></div>
            <Button variant="primary" type="submit" disabled={!name.trim()}>Create profile</Button>
          </form>
        </Panel>
        <Panel title="Your profiles">
          {profiles.length === 0 ? (
            <Empty title="No profiles yet">Create one above.</Empty>
          ) : (
            <div className="list">
              {profiles.map((p) => (
                <div className="list-row row-between" key={p.id}>
                  <div>
                    <div style={{ fontWeight: 600 }}>{p.name}</div>
                    <div className="faint small">{gameName(p.gameId)}. Created {when(p.createdAt)}</div>
                  </div>
                  <Button variant="quiet" small onClick={() => remove(p.id)}>Delete</Button>
                </div>
              ))}
            </div>
          )}
        </Panel>
      </div>
    </div>
  );
}
