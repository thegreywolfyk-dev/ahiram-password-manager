import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { Check, Select } from "./ui";
import { IconCard, IconLogin, IconPlus } from "./icons";
import type { AssistantActivity, AssistantSettings } from "./types";

const KINDS = [
  ["login", "Sign in to websites", "Uses a login you already have."],
  ["signup", "Make new accounts", "Ahiram makes the password and saves it. The assistant doesn't send the form without you."],
  ["card", "Fill in payment cards", "Fills in the card. It never presses Pay."],
] as const;
const ICON = { login: IconLogin, signup: IconPlus, card: IconCard };
const DID = { login: "Sign in", signup: "New account", card: "Card" };
const time = (at: number) => new Date(at * 1000).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

/** What the assistant may ask for, where the person answers, and everything it asked. */
export function AssistantPane({ notify }: { notify: (m: string) => void }) {
  const [settings, setSettings] = useState<AssistantSettings | null>(null);
  const [activity, setActivity] = useState<AssistantActivity[]>([]);
  const [error, setError] = useState("");
  const load = useCallback(async () => {
    try {
      setSettings(await api.assistantSettings());
      setActivity(await api.assistantActivity());
    } catch (e) { setError(String(e)); }
  }, []);
  useEffect(() => {
    void load();
    const timer = window.setInterval(load, 5000);
    return () => window.clearInterval(timer);
  }, [load]);
  const run = async (work: Promise<void>, done?: string) => {
    setError("");
    try { await work; if (done) notify(done); } catch (e) { setError(String(e)); }
    await load();
  };
  if (!settings) return <section className="full-pane">{error ? <div className="error">{error}</div> : "Loading…"}</section>;

  const anyOn = settings.login || settings.signup || settings.card;
  const setup = JSON.stringify({ mcpServers: { ahiram: { command: settings.program, args: ["--mcp"] } } }, null, 2);
  return (
    <section className="full-pane">
      <h2>AI assistants</h2>
      {error && <div className="error">{error}</div>}
      {!settings.connected && <div className="notice">Chrome isn't connected yet, so AI assistants can't use any of this. Connect it under Settings.</div>}

      <div className="card">
        <h3>What AI assistants may ask for</h3>
        <p className="muted">You approve every request. Ahiram never tells an AI assistant a password or card number, and it can't reach your secure notes, API keys or backup codes. But an AI that can see or control your browser could read what was filled in on the page.</p>
        <div className="switches">
          {KINDS.map(([kind, label, note]) => (
            <div key={kind}>
              <Check label={label} checked={settings[kind]} onChange={(on) => run(api.setAssistant(kind, on), on ? `${label}: on` : `${label}: off`)} />
              <p className="muted">{note}</p>
            </div>
          ))}
        </div>
        <Select<"chat" | "ahiram"> label="Where you approve" value={settings.in_chat ? "chat" : "ahiram"} options={[["ahiram", "In the Ahiram window"], ["chat", "In the AI app"]]} onChange={(place) => run(api.setAssistantWhere(place === "chat"))} />
        <p className="muted">{settings.in_chat
          ? "The AI app shows you a form. Handier, but the app's own settings can be changed to answer it for you, so look at the activity below now and then. If no form can open, Ahiram asks here."
          : "The safest choice: no AI app can answer for you. You have to be at this PC."}</p>
      </div>

      {settings.in_chat && (
        <div className="card">
          <h3>While you're away</h3>
          <p className="muted">Normally Ahiram locks when you lock this PC, and then nothing can be approved. With away time on, the window still locks, but requests you approve in the AI app keep working. It ends when the time is up, when the PC sleeps, or when you come back and unlock.</p>
          <div className="row">
            {settings.away_until > 0
              ? <><span>On until {time(settings.away_until)}</span><button className="ghost" onClick={() => run(api.setAway(0), "Away time is off")}>Turn off</button></>
              : [1, 4, 8].map((hours) => <button key={hours} className="ghost" disabled={!anyOn} onClick={() => run(api.setAway(hours), `Away time is on for ${hours} ${hours === 1 ? "hour" : "hours"}`)}>{hours} {hours === 1 ? "hour" : "hours"}</button>)}
          </div>
        </div>
      )}

      <div className="card">
        <h3>Activity</h3>
        {activity.length === 0 && <p className="muted">No AI assistant has asked for anything yet.</p>}
        {activity.length > 0 && <p className="muted">Written by Ahiram itself. An AI assistant can't change it. Ahiram can't see whether a payment went through, so check your bank for that.</p>}
        <div className="rows">
          {activity.map((entry, i) => {
            const Icon = ICON[entry.kind];
            return (
              <div key={activity.length - i} className="activity">
                <span className="item-icon"><Icon /></span>
                <div>
                  <strong>{entry.site}</strong>
                  <span className="muted">{[DID[entry.kind], entry.used].filter(Boolean).join(" · ")}</span>
                  {entry.note && <span className="muted">It said: {entry.note}</span>}
                </div>
                <div className="activity-end"><span>{entry.result}</span><span className="muted">{time(entry.at)}</span></div>
              </div>
            );
          })}
        </div>
      </div>

      <div className="card">
        <h3>Connect an AI app</h3>
        <p className="muted">Works with AI apps on this PC that can run a local MCP server. AI websites can't reach Ahiram. In the app's MCP settings, add a server named ahiram with this command and argument:</p>
        <p className="mono">{settings.program} --mcp</p>
        <p className="muted">Some apps use a settings file instead. Add this to it, then restart the app:</p>
        <div className="row fill"><pre className="mono">{setup}</pre><button className="ghost" onClick={() => navigator.clipboard.writeText(setup).then(() => notify("Setup copied")).catch((e) => setError(String(e)))}>Copy</button></div>
      </div>
    </section>
  );
}
