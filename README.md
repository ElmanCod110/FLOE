# FLOE

A contextual floating companion for Windows. FLOE brings useful system events and quick interactions into a compact island at the top of the desktop.

## 0.1.0

The first foundation release focuses on the desktop shell and interaction model:

- A compact, always-on-top island with an animated expanded panel.
- Focused views for system activity, an event journal, and preferences.
- Live CPU sampling through the native Rust layer.
- Manual Immersive mode with a minimal top-edge presence and hover-to-reveal behavior.
- Silent and Broadcast presentation preferences, stored locally; both modes keep collecting events.
- A lightweight Windows validation workflow that runs on pull requests and manual dispatch only.

This release deliberately does not pretend that unsupported integrations are live. The event journal currently records sustained high-CPU activity (85% or more for at least 10 seconds), stores up to 100 entries in the user's application data directory, and supports clearing the local history. Silent suppresses presentation only; it does not stop collection or erase events. Media session integration, Windows notification ingestion, download tracking, automatic game detection, and system-wide quick actions remain future integrations.

The first event source uses a 60-second repeat cooldown and a 75% recovery threshold. These are initial internal defaults, not user-configurable settings yet.

## Development

Requirements: Node.js 22+ and the Rust toolchain supported by Tauri 2.

```sh
npm install
npm run tauri dev
```

Run the frontend checks with `npm run check` and `npm run build`.

## CI

The Windows workflow runs for pull requests targeting `main` and on manual dispatch. It is not triggered by every push.
