import { useCallback, useEffect, useState } from "react";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { currentMonitor, getCurrentWindow, LogicalSize, PhysicalPosition } from "@tauri-apps/api/window";

type Tab = "system" | "media" | "events" | "settings";
type DeliveryMode = "broadcast" | "silent";
type FloeEvent = {
  id: string;
  source: string;
  title: string;
  description: string;
  severity: "info" | "warning" | "critical";
  timestamp: number;
};
type EventSnapshot = { metrics: Record<string, number>; events: FloeEvent[]; errors: string[] };
type MediaSnapshot = {
  title: string | null;
  artist: string | null;
  album: string | null;
  source: string | null;
  status: "playing" | "paused" | "stopped" | "closed" | "changing" | null;
  trackId: string | null;
  canToggle: boolean;
  canNext: boolean;
  canPrevious: boolean;
};

const emptyMedia: MediaSnapshot = {
  title: null, artist: null, album: null, source: null, status: null,
  trackId: null, canToggle: false, canNext: false, canPrevious: false,
};
const compactSize = { width: 196, height: 48 };
const expandedSize = { width: 456, height: 414 };

async function resizeIsland(expanded: boolean, docked = false) {
  if (!isTauri()) return;

  const win = getCurrentWindow();
  const size = docked ? { width: 76, height: 5 } : expanded ? expandedSize : compactSize;
  const monitor = await currentMonitor();

  await win.setSize(new LogicalSize(size.width, size.height));

  if (monitor) {
    const scale = monitor.scaleFactor;
    const x = monitor.position.x + Math.round((monitor.size.width - size.width * scale) / 2);
    await win.setPosition(new PhysicalPosition(x, monitor.position.y));
  }
}

function readMode(): DeliveryMode {
  return localStorage.getItem("floe.delivery-mode") === "silent" ? "silent" : "broadcast";
}

function formatTime(timestamp: number) {
  return new Date(timestamp * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

export default function App() {
  const [expanded, setExpanded] = useState(false);
  const [tab, setTab] = useState<Tab>("system");
  const [cpu, setCpu] = useState<number | null>(null);
  const [mode, setMode] = useState<DeliveryMode>(readMode);
  const [immersive, setImmersive] = useState(false);
  const [revealed, setRevealed] = useState(false);
  const [lastSample, setLastSample] = useState("Waiting for first sample");
  const [events, setEvents] = useState<FloeEvent[]>([]);
  const [alert, setAlert] = useState<FloeEvent | null>(null);
  const [eventError, setEventError] = useState<string | null>(null);
  const [media, setMedia] = useState<MediaSnapshot>(emptyMedia);
  const [mediaArtwork, setMediaArtwork] = useState<string | null>(null);
  const [mediaError, setMediaError] = useState<string | null>(null);
  const [mediaBusy, setMediaBusy] = useState(false);

  const setOpen = useCallback((next: boolean) => {
    setExpanded(next);
    if (next) setTab("system");
  }, []);

  useEffect(() => {
    void resizeIsland(expanded, immersive && !revealed).catch(() => {
      // The browser preview has no native window to resize.
    });
  }, [expanded, immersive, revealed]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
      if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === "f") {
        setImmersive(value => !value);
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [setOpen]);

  useEffect(() => {
    let active = true;

    const loadEvents = async () => {
      if (!isTauri()) return;
      try {
        const history = await invoke<FloeEvent[]>("list_events");
        if (active) {
          setEvents(current => [
            ...current,
            ...history.filter(item => !current.some(existing => existing.id === item.id)),
          ].slice(0, 100));
        }
      } catch {
        if (active) setEventError("Event history could not be loaded.");
      }
    };

    const refreshSnapshot = async () => {
      if (!isTauri()) return;
      try {
        const result = await invoke<EventSnapshot>("get_snapshot");
        if (!active) return;
        const cpuUsage = result.metrics["system.cpu.usage"];
        if (typeof cpuUsage === "number" && Number.isFinite(cpuUsage)) {
          setCpu(Math.max(0, Math.min(100, cpuUsage)));
          setLastSample("Live · native Windows sample");
        }
        if (result.events.length > 0) {
          setEvents(current => [
            ...result.events,
            ...current.filter(item => !result.events.some(event => event.id === item.id)),
          ].slice(0, 100));
          if (mode === "broadcast") {
            setAlert(result.events[0]);
            setExpanded(true);
            setTab("events");
            if (immersive) setRevealed(true);
          }
        }
        if (result.errors.length > 0) {
          setEventError(result.errors[0]);
          try {
            await invoke("acknowledge_errors", { errors: [result.errors[0]] });
          } catch {
            if (active) setEventError("A reported error could not be acknowledged; it will be retried.");
          }
        }
        if (result.events.length > 0) {
          try {
            await invoke("acknowledge_events", {
              eventIds: result.events.map(event => event.id),
            });
          } catch {
            if (active) setEventError("New events could not be acknowledged; they will be retried.");
          }
        }
      } catch {
        if (active) setLastSample("CPU sample unavailable");
      }
    };

    void loadEvents();
    void refreshSnapshot();
    const timer = window.setInterval(refreshSnapshot, 2500);
    return () => { active = false; window.clearInterval(timer); };
  }, [mode, immersive]);

  useEffect(() => {
    if (!isTauri()) return;
    let active = true;
    let refreshing = false;
    let lastTrackId: string | null | undefined = undefined;
    const refreshMedia = async () => {
      if (refreshing) return;
      refreshing = true;
      try {
        const snapshot = await invoke<MediaSnapshot>("get_media_snapshot");
        if (active) {
          setMedia(snapshot);
          setMediaError(null);
          if (snapshot.trackId !== lastTrackId) {
            lastTrackId = snapshot.trackId;
            setMediaArtwork(null);
            if (snapshot.trackId) {
              void invoke<string | null>("get_media_artwork", { trackId: snapshot.trackId })
                .then(artwork => {
                  if (active && lastTrackId === snapshot.trackId) setMediaArtwork(artwork);
                })
                .catch(() => {
                  if (active && lastTrackId === snapshot.trackId) setMediaArtwork(null);
                });
            }
          }
        }
      } catch {
        if (active) setMediaError("Media session is unavailable.");
      } finally {
        refreshing = false;
      }
    };
    void refreshMedia();
    const timer = window.setInterval(refreshMedia, 2200);
    return () => { active = false; window.clearInterval(timer); };
  }, []);

  useEffect(() => {
    localStorage.setItem("floe.delivery-mode", mode);
  }, [mode]);

  const toggleImmersive = () => {
    const next = !immersive;
    setImmersive(next);
    setRevealed(false);
    if (next) setExpanded(false);
  };

  const clearHistory = async () => {
    if (!isTauri()) return;
    try {
      await invoke("clear_events");
      setEvents([]);
      setAlert(null);
      setEventError(null);
    } catch {
      setEventError("Event history could not be cleared.");
    }
  };

  const sendMediaCommand = async (action: "toggle" | "next" | "previous") => {
    if (!isTauri() || mediaBusy) return;
    setMediaBusy(true);
    setMediaError(null);
    try {
      const accepted = await invoke<boolean>("control_media", { action });
      if (!accepted) setMediaError("The active player did not accept this command.");
      const snapshot = await invoke<MediaSnapshot>("get_media_snapshot");
      setMedia(snapshot);
    } catch {
      setMediaError("Could not control the active media session.");
    } finally {
      setMediaBusy(false);
    }
  };

  const showIsland = expanded || !immersive || revealed;
  const hasMedia = Boolean(media.title || media.artist);
  const mediaLabel = media.title || "No media playing";
  const playerName = media.source?.split(/[!.]/).filter(Boolean).pop() || "Media session";

  return (
    <main className={`floe-root ${immersive ? "is-immersive" : ""} ${showIsland ? "is-visible" : "is-hidden"}`}>
      <section
        className={`island ${expanded ? "is-expanded" : ""} ${immersive && !revealed ? "is-docked" : ""}`}
        aria-label="FLOE"
        onMouseEnter={() => { if (immersive) setRevealed(true); }}
        onMouseLeave={() => { if (immersive && !expanded) setRevealed(false); }}
      >
        {!expanded ? (
          <div className={`collapsed ${hasMedia ? "has-media" : ""}`}>
            {hasMedia ? (
              <>
                <button className="compact-media" onClick={() => { setExpanded(true); setTab("media"); }} aria-label="Open media controls">
                  {mediaArtwork ? <img src={mediaArtwork} alt="" /> : <span className="compact-art-fallback">♫</span>}
                  <span className="compact-track"><strong>{mediaLabel}</strong><small>{media.artist || playerName}</small></span>
                </button>
                <button
                  className="compact-control"
                  onClick={() => void sendMediaCommand("toggle")}
                  disabled={!media.canToggle || mediaBusy}
                  aria-label={media.status === "playing" ? "Pause" : "Play"}
                >{media.status === "playing" ? "Ⅱ" : "▶"}</button>
              </>
            ) : (
              <button className="collapsed-brand" onClick={() => setOpen(true)} aria-label="Open FLOE">
                <span className="brand-mark"><i /><i /><i /></span>
                <span className="brand-name">FLOE</span>
                <span className={alert ? "status-dot alert-dot" : "status-dot"} />
              </button>
            )}
          </div>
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
                <button className={tab === "media" ? "active" : ""} onClick={() => setTab("media")}>Media</button>
                <button className={tab === "events" ? "active" : ""} onClick={() => setTab("events")}>Events{events.length > 0 && <span className="tab-count">{events.length}</span>}</button>
                <button className={tab === "settings" ? "active" : ""} onClick={() => setTab("settings")}>Settings</button>
              </nav>
              <button className="close" onClick={() => setOpen(false)} aria-label="Collapse FLOE">×</button>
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
                  <div className="note-row"><span className="note-icon">i</span><p>FLOE watches for sustained system pressure and keeps important events in a local journal.</p></div>
                </section>
              )}

              {tab === "media" && (
                <section className="media-view">
                  <div className="media-heading">
                    <div><span className="eyebrow">NOW PLAYING</span><h1>{hasMedia ? "Stay in the moment." : "Nothing playing."}</h1></div>
                    <span className="live-indicator"><i /> {isTauri() ? "LIVE" : "PREVIEW"}</span>
                  </div>
                  {hasMedia ? (
                    <>
                      <article className="media-card">
                        {mediaArtwork ? <img className="media-artwork" src={mediaArtwork} alt="Album artwork" /> : <div className="media-artwork media-artwork-empty">♫</div>}
                        <div className="media-copy">
                          <strong title={media.title || ""}>{media.title || "Unknown track"}</strong>
                          <span>{media.artist || "Unknown artist"}</span>
                          {media.album && <small>{media.album}</small>}
                          <em>{media.status === "playing" ? "PLAYING" : media.status === "paused" ? "PAUSED" : (media.status || "READY").toUpperCase()}</em>
                        </div>
                      </article>
                      <div className="media-controls">
                        <button onClick={() => void sendMediaCommand("previous")} disabled={!media.canPrevious || mediaBusy} aria-label="Previous track">|◀</button>
                        <button className="media-play" onClick={() => void sendMediaCommand("toggle")} disabled={!media.canToggle || mediaBusy} aria-label={media.status === "playing" ? "Pause" : "Play"}>{media.status === "playing" ? "Ⅱ" : "▶"}</button>
                        <button onClick={() => void sendMediaCommand("next")} disabled={!media.canNext || mediaBusy} aria-label="Next track">▶|</button>
                      </div>
                      <div className="media-source"><span>{playerName}</span><span>WINDOWS MEDIA SESSION</span></div>
                    </>
                  ) : (
                    <div className="media-empty">
                      <span className="media-empty-icon">♫</span>
                      <strong>No active media session</strong>
                      <p>Start playback in a supported app. FLOE will pick up the active Windows media session automatically.</p>
                    </div>
                  )}
                  {mediaError && <p className="media-error">{mediaError}</p>}
                  {!isTauri() && <p className="media-preview-note">Native media controls appear in the Windows app.</p>}
                </section>
              )}

              {tab === "events" && (
                <section className="events-view">
                  <div className="events-heading">
                    <div><span className="eyebrow">EVENT JOURNAL</span><h1>{events.length ? "Worth a look." : "Nothing to catch up on."}</h1></div>
                    {events.length > 0 && <button className="clear-events" onClick={clearHistory}>Clear history</button>}
                  </div>
                  {alert && mode === "broadcast" && (
                    <div className="event-alert"><span className="alert-mark">!</span><div><b>New important event</b><span>{alert.title}</span></div><button onClick={() => setAlert(null)} aria-label="Dismiss alert">×</button></div>
                  )}
                  {eventError && <p className="event-error">{eventError}</p>}
                  {events.length === 0 ? (
                    <><p className="muted">FLOE keeps a local record of relevant system activity. New event sources will be connected in later iterations.</p><div className="empty-line"><span className="status-dot" /> Monitoring the system for sustained CPU pressure</div></>
                  ) : (
                    <div className="event-list">
                      {events.map(item => (
                        <article className="event-item" key={item.id}>
                          <span className={`event-severity ${item.severity}`} />
                          <div className="event-copy"><strong>{item.title}</strong><p>{item.description}</p><span>{item.source}</span></div>
                          <time>{formatTime(item.timestamp)}</time>
                        </article>
                      ))}
                    </div>
                  )}
                </section>
              )}

              {tab === "settings" && (
                <section className="settings-view">
                  <span className="eyebrow">PREFERENCES</span>
                  <h1>Make room.</h1>
                  <div className="setting">
                    <div><strong>Immersive mode</strong><p>Keep FLOE tucked against the top edge.</p></div>
                    <button className={`switch ${immersive ? "on" : ""}`} onClick={toggleImmersive} role="switch" aria-checked={immersive}><i /></button>
                  </div>
                  <div className="setting setting-stack">
                    <div><strong>When immersive is active</strong><p>Choose whether important events may interrupt.</p></div>
                    <div className="mode-options">
                      <button className={mode === "silent" ? "selected" : ""} onClick={() => setMode("silent")}><b>Silent</b><span>Collect, but do not reveal</span></button>
                      <button className={mode === "broadcast" ? "selected" : ""} onClick={() => setMode("broadcast")}><b>Broadcast</b><span>Reveal important events</span></button>
                    </div>
                  </div>
                  <p className="settings-foot">Event collection continues in both modes. Silent changes presentation only; it never discards an event.</p>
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
