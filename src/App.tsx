import { useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { currentMonitor, getCurrentWindow, LogicalSize, PhysicalPosition } from "@tauri-apps/api/window";

type Tab = "system" | "events" | "settings";
type DeliveryMode = "broadcast" | "silent";

const compactSize = { width: 196, height: 48 };
const expandedSize = { width: 456, height: 414 };

async function resizeIsland(expanded: boolean, docked = false) {
  if (!isTauri()) return;
  const win = getCurrentWindow();
  const size = docked ? { width: 76, height: 5 } : expanded ? expandedSize : compactSize;
  const monitor = await currentMonitor();
  if (monitor) {
    const scale = monitor.scaleFactor;
    const screenWidth = monitor.size.width / scale;
    await win.setPosition(new PhysicalPosition(Math.round((screenWidth - size.width) * scale / 2), 0));
  }
  await win.setSize(new LogicalSize(size.width, size.height));
}

function readMode(): DeliveryMode {
  return localStorage.getItem("floe.delivery-mode") === "silent" ? "silent" : "broadcast";
}

export default function App() {
  const [expanded, setExpanded] = useState(false);
  const [tab, setTab] = useState<Tab>("system");
  const [cpu, setCpu] = useState<number | null>(null);
  const [mode, setMode] = useState<DeliveryMode>(readMode);
  const [immersive, setImmersive] = useState(false);
  const [revealed, setRevealed] = useState(false);
  const [lastSample, setLastSample] = useState("Waiting for first sample");

  const setOpen = useCallback(async (next: boolean) => {
    setExpanded(next);
    if (next) setTab("system");
    try { await resizeIsland(next, immersive && !revealed); } catch { /* Browser preview or unavailable monitor. */ }
  }, []);

  useEffect(() => {
    void resizeIsland(expanded, immersive && !revealed);
  }, [expanded, immersive, revealed]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") void setOpen(false);
      if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "f") {
        setImmersive(value => !value);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setOpen]);

  useEffect(() => {
    let active = true;
    const sample = async () => {
      if (!isTauri()) return;
      try {
        const value = await invoke<number>("sample_cpu");
        if (active && Number.isFinite(value)) {
          setCpu(Math.max(0, Math.min(100, value)));
          setLastSample("Live · native Windows sample");
        }
      } catch {
        if (active) setLastSample("CPU sample unavailable");
      }
    };
    void sample();
    const timer = window.setInterval(sample, 2500);
    return () => { active = false; window.clearInterval(timer); };
  }, []);

  useEffect(() => {
    localStorage.setItem("floe.delivery-mode", mode);
  }, [mode]);

  const toggleImmersive = async () => {
    const next = !immersive;
    setImmersive(next);
    setRevealed(false);
    if (next) setExpanded(false);
  };

  const showIsland = expanded || !immersive || revealed;

  return (
    <main className={`floe-root ${immersive ? "is-immersive" : ""} ${showIsland ? "is-visible" : "is-hidden"}`}>
      <section
        className={`island ${expanded ? "is-expanded" : ""} ${immersive && !revealed ? "is-docked" : ""}`}
        aria-label="FLOE"
        onMouseEnter={() => { if (immersive) setRevealed(true); }}
        onMouseLeave={() => { if (immersive && !expanded) setRevealed(false); }}
      >
        {!expanded ? (
          <button className="collapsed" onClick={() => void setOpen(true)} aria-label="Open FLOE">
            <span className="brand-mark"><i /><i /><i /></span>
            <span className="brand-name">FLOE</span>
            <span className="status-dot" />
          </button>
        ) : (
          <>
            <header className="panel-header">
              <div className="brand-lockup">
                <span className="brand-mark"><i /><i /><i /></span>
                <span>FLOE</span>
                <span className="version">0.1.0</span>
              </div>
              <nav className="tabs" aria-label="FLOE sections">
                <button className={tab === "system" ? "active" : ""} onClick={() => setTab("system")}>System</button>
                <button className={tab === "events" ? "active" : ""} onClick={() => setTab("events")}>Events</button>
                <button className={tab === "settings" ? "active" : ""} onClick={() => setTab("settings")}>Settings</button>
              </nav>
              <button className="close" onClick={() => void setOpen(false)} aria-label="Collapse FLOE">×</button>
            </header>

            <div className="panel-content" key={tab}>
              {tab === "system" && (
                <section className="system-view">
                  <div className="section-heading">
                    <div><span className="eyebrow">SYSTEM ACTIVITY</span><h1>At a glance.</h1></div>
                    <span className="live-indicator"><i /> {isTauri() ? "LIVE" : "PREVIEW"}</span>
                  </div>
                  <article className="cpu-card">
                    <div className="cpu-copy">
                      <span className="eyebrow">PROCESSOR</span>
                      <strong>{cpu === null ? "—" : Math.round(cpu)}<small>%</small></strong>
                      <span className="muted">{lastSample}</span>
                    </div>
                    <div className="cpu-blocks" aria-label={cpu === null ? "CPU unavailable" : `CPU usage ${Math.round(cpu)} percent`}>
                      {Array.from({ length: 10 }, (_, index) => (
                        <i key={index} className={cpu !== null && cpu >= (index + 1) * 10 ? "filled" : ""} />
                      ))}
                    </div>
                  </article>
                  <div className="note-row"><span className="note-icon">i</span><p>FLOE only surfaces information when it matters. More system signals will arrive in later releases.</p></div>
                </section>
              )}

              {tab === "events" && (
                <section className="events-view">
                  <span className="eyebrow">EVENT JOURNAL</span>
                  <h1>Nothing to catch up on.</h1>
                  <p className="muted">Relevant Windows events will appear here as integrations are added. Items remain available after the island dismisses them.</p>
                  <div className="empty-line"><span className="status-dot" /> Listening layer is not connected yet</div>
                </section>
              )}

              {tab === "settings" && (
                <section className="settings-view">
                  <span className="eyebrow">PREFERENCES</span>
                  <h1>Make room.</h1>
                  <div className="setting">
                    <div><strong>Immersive mode</strong><p>Keep FLOE tucked against the top edge.</p></div>
                    <button className={`switch ${immersive ? "on" : ""}`} onClick={() => void toggleImmersive()} role="switch" aria-checked={immersive}><i /></button>
                  </div>
                  <div className="setting setting-stack">
                    <div><strong>When immersive is active</strong><p>Choose whether important events may interrupt.</p></div>
                    <div className="mode-options">
                      <button className={mode === "silent" ? "selected" : ""} onClick={() => setMode("silent")}><b>Silent</b><span>Record quietly</span></button>
                      <button className={mode === "broadcast" ? "selected" : ""} onClick={() => setMode("broadcast")}><b>Broadcast</b><span>Show important events</span></button>
                    </div>
                  </div>
                  <p className="settings-foot">Silent keeps event history. It only changes what appears on screen.</p>
                </section>
              )}
            </div>
            <footer className="panel-footer"><span>CONTEXT, NOT CLUTTER.</span><span>ESC TO CLOSE</span></footer>
          </>
        )}
      </section>
      {immersive && !revealed && !expanded && <div className="edge-hint" aria-hidden="true" />}
    </main>
  );
}