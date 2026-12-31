# FLOE

A contextual floating companion for Windows. FLOE brings useful system events and quick interactions into a compact island at the top of the desktop.

## 0.1.0

The first foundation release focuses on the desktop shell and interaction model:

- A compact, always-on-top island with an animated expanded panel.
- Focused views for system activity, an event journal, and preferences.
- Live CPU sampling through the native Rust layer.
- Manual Immersive mode with a minimal top-edge presence and hover-to-reveal behavior.
- Silent and Broadcast presentation preferences, stored locally; both modes keep collecting events.
- Windows validation for the frontend, native Rust code, and the experimental MSIX packaging path.

This release deliberately does not pretend that unsupported integrations are live. The event journal currently records sustained high-CPU activity (85% or more for at least 10 seconds), stores up to 100 entries in the user's application data directory, and supports clearing the local history. Silent suppresses presentation only; it does not stop collection or erase events. Media session integration, Windows notification ingestion, download tracking, automatic game detection, and system-wide quick actions remain future integrations.

The first event source uses a 60-second repeat cooldown and a 75% recovery threshold. These are initial internal defaults, not user-configurable settings yet.

## Windows packages

The NSIS setup executable remains FLOE's standard Windows installer. Tagged release builds also create an experimental x64 MSIX package. The MSIX manifest declares the globalMediaControl capability and full-trust desktop execution so a later implementation can use Windows' packaged-app media-session APIs. This declaration alone does not add media playback detection or controls; those are still future work.

The automated MSIX build is signed with a per-build, self-signed development certificate. The release includes the matching .cer file for local testing. Before installing the MSIX, trust that certificate for the current user, then install the package:

```powershell
Import-Certificate -FilePath .\FLOE-MSIX-Test-Certificate.cer -CertStoreLocation Cert:\CurrentUser\TrustedPeople
$package = Get-ChildItem -Filter 'FLOE_*_x64.msix' | Select-Object -First 1
Add-AppxPackage -Path $package.FullName
```

Use the exact MSIX filename attached to the release. The test certificate is not a production signing identity and should only be trusted when obtained alongside a FLOE test package. A production MSIX release will require a stable publisher identity and a trusted code-signing certificate.

## Event architecture

Native event collection runs independently of the React component lifecycle. Event sources implement a shared collection contract and feed the event engine, which keeps the current system snapshot, queues new events for presentation, and writes history through the local event journal. CPU pressure is the only active source in this version; notification, media-session, and download sources are not implemented yet.

## Development

Requirements: Node.js 22+ and the Rust toolchain supported by Tauri 2.

```sh
npm install
npm run tauri dev
```

Run the frontend checks with npm run check and npm run build.

## CI

The pull-request workflow type-checks and builds the frontend, then runs the native Rust event-engine tests. MSIX packaging and its cryptographic signature inspection remain in the tagged release workflow; pull requests do not pay that packaging cost. CI does not modify certificate stores or claim Windows trust-chain/deployment validation.
