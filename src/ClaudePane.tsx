import { useCallback, useEffect, useState } from "react";
import { api } from "./api";
import { Check, Select } from "./ui";
import { IconCard, IconLogin, IconPlus } from "./icons";
import type { ClaudeActivity, ClaudeSettings } from "./types";

const KINDS = [
  ["login", "Sign in to websites", "Uses a login you already have."],
  ["signup", "Make new accounts", "Strongbox makes the password and saves it. Claude doesn't send the form without you."],
  ["card", "Fill in payment cards", "Fills in the card. It never presses Pay."],
] as const;
const ICON = { login: IconLogin, signup: IconPlus, card: IconCard };
const DID = { login: "Sign in", signup: "New account", card: "Card" };
const time = (at: number) => new Date(at * 1000).toLocaleString(undefined, { day: "numeric", month: "short", hour: "2-digit", minute: "2-digit" });

/** What Claude may ask for, where the person answers, and everything it asked. */
export function ClaudePane({ notify }: { notify: (m: string) => void }) {
  const [settings, setSettings] = useState<ClaudeSettings | null>(null);
  const [activity, setActivity] = useState<ClaudeActivity[]>([]);
  const [error, setError] = useState("");
  const load = useCallback(async () => {
    try {
      setSettings(await api.claudeSettings());
      setActivity(await api.claudeActivity());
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
  const command = `claude mcp add --scope user strongbox -- ${settings.program.includes(" ") ? `"${settings.program}"` : settings.program} --claude`;
  return (
    <section className="full-pane">
      <h2>Claude</h2>
      {error && <div className="error">{error}</div>}
      {!settings.connected && <div className="notice">Chrome isn't connected yet, so Claude can't use any of this. Connect it under Settings.</div>}

      <div className="card">
        <h3>What Claude may ask for</h3>
        <p className="muted">You approve every request. Claude never sees a password or card number, and it can't reach your secure notes, API keys or backup codes.</p>
        <div className="switches">
          {KINDS.map(([kind, label, note]) => (
            <div key={kind}>
              <Check label={label} checked={settings[kind]} onChange={(on) => run(api.setClaude(kind, on), on ? `${label}: on` : `${label}: off`)} />
              <p className="muted">{note}</p>
            </div>
          ))}
        </div>
        <Select<"claude" | "strongbox"> label="Where you approve" value={settings.in_claude ? "claude" : "strongbox"} options={[["claude", "In Claude"], ["strongbox", "In the Strongbox window"]]} onChange={(place) => run(api.setClaudeWhere(place === "claude"))} />
        <p className="muted">{settings.in_claude
          ? "Claude shows you a form. Handier, but Claude's own settings can be changed to answer it for you, so look at the activity below now and then. If no form can open, Strongbox asks here."
          : "The safest choice. You have to be at this PC."}</p>
      </div>

      {settings.in_claude && (
        <div className="card">
          <h3>While you're away</h3>
          <p className="muted">Normally Strongbox locks when you lock this PC, and then nothing can be approved. With away time on, the window still locks, but requests you approve in Claude keep working. It ends when the time is up, when the PC sleeps, or when you come back and unlock.</p>
          <div className="row">
            {settings.away_until > 0
              ? <><span>On until {time(settings.away_until)}</span><button className="ghost" onClick={() => run(api.setAway(0), "Away time is off")}>Turn off</button></>
              : [1, 4, 8].map((hours) => <button key={hours} className="ghost" disabled={!anyOn} onClick={() => run(api.setAway(hours), `Away time is on for ${hours} ${hours === 1 ? "hour" : "hours"}`)}>{hours} {hours === 1 ? "hour" : "hours"}</button>)}
          </div>
        </div>
      )}

      <div className="card">
        <h3>Activity</h3>
        {activity.length === 0 && <p className="muted">Claude hasn't asked for anything yet.</p>}
        {activity.length > 0 && <p className="muted">Written by Strongbox itself. Claude can't change it. Strongbox can't see whether a payment went through, so check your bank for that.</p>}
        <div className="rows">
          {activity.map((entry, i) => {
            const Icon = ICON[entry.kind];
            return (
              <div key={activity.length - i} className="activity">
                <span className="item-icon"><Icon /></span>
                <div>
                  <strong>{entry.site}</strong>
                  <span className="muted">{[DID[entry.kind], entry.used].filter(Boolean).join(" · ")}</span>
                  {entry.note && <span className="muted">Claude said: {entry.note}</span>}
                </div>
                <div className="activity-end"><span>{entry.result}</span><span className="muted">{time(entry.at)}</span></div>
              </div>
            );
          })}
        </div>
      </div>

      <div className="card">
        <h3>Connect Claude</h3>
        <p className="muted">Needed once on this PC, and already done if Claude knows about Strongbox. Run this in a terminal, then start a new Claude session:</p>
        <div className="row fill"><span className="mono">{command}</span><button className="ghost" onClick={() => navigator.clipboard.writeText(command).then(() => notify("Command copied")).catch((e) => setError(String(e)))}>Copy</button></div>
      </div>
    </section>
  );
}
