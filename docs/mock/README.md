# r2p interactive mock

Static, self-contained prototype for the r2p local-network remote control flow: an Android client and a Windows host panel sharing the Norte design system.

## Open it

Open `docs/mock/index.html` directly in a browser. There is no build step, server, CDN, remote font, analytics or network request.

## Where to see the PC screen

Open the mock, stay on **Client · Android**, and either tap the paired **DESKTOP-R2P** host card or open the **Session** tab. The large portrait viewport in the phone shell shows the sample Windows desktop stream (`assets/windows-desktop.svg`) full-bleed. The **Game** tab shows the same desktop stream behind the touch gamepad overlay.

## Immersive connected mode

While the client is connected, the **Session** and **Game** views switch to an immersive portrait layout:

- the mock top bar (on narrow viewports), the client header and the bottom tabs are hidden;
- the stream fills the portrait screen;
- Session keeps only a quick-menu button, a compact telemetry pill and a bottom dock with **Mouse**, **Keyboard** and **Game**;
- the trackpad is on demand: tap **Mouse** to reveal it; left/right click live inside that sheet;
- Game keeps only the quick-menu button, slot badge, layout button, the touch gamepad and a small last-input pill;
- the quick menu contains Hosts, Settings, Gamepad layout, Disconnect, Open Host panel (mock) and Reset sample data.

Portrait orientation is treated as locked while connected; the quick menu states this. On desktop the client shell is an explicit portrait phone frame (390 × 845 px, ~9:19.5 with bezel and notch); on narrow viewports it becomes full-screen portrait (`100dvh`).

## What is mocked

- **Android client:** host discovery, loading/empty/error states, add host by IP, PIN pairing, desktop session with a sample Windows desktop stream image, stream overlay and trackpad, touch gamepad with layout presets, device settings and mock state controls.
- **Windows host:** connected clients, per-client gamepad/mouse/keyboard permissions, mute/disconnect, pending pairing approval with sample PIN, gamepad slot assignment, session telemetry and mock state controls.
- **Shared state in the mock:** disconnecting the client or John from the host updates both views; changing the device name updates the host row; pausing inputs locks permission toggles and shows a warning in the client session.
- **Responsive layout:** client is a centered mobile-style shell on desktop and full-width on narrow viewports; host sidebar collapses to a horizontal scroll row.

## What is out of scope

- Real networking, mDNS discovery, pairing protocol, encryption or input injection.
- Real streaming, video/audio codecs, gamepad drivers or HIDMaestro integration.
- Accounts, cloud services, internet/WAN connections, iOS/macOS clients.
- Production persistence; reload resets the mock to its initial sample state.
- Actual Android/Windows application code and routes.

## Interactions that work

- Switch between **Client · Android** and **Host · Windows** roles.
- Client bottom tabs: **Hosts**, **Session**, **Game**, **Settings**.
- Host sidebar tabs: **Session**, **Slots**, **Telemetry**, **Settings**.
- Host discovery states via **Settings → Mock controls**: Ready, Loading, Empty, Error; the **Scan** button runs a short loading state and returns to Ready.
- **Add by IP** form with IPv4 validation, duplicate check and success/error feedback.
- **Pairing modal** with six-digit validation, incorrect PIN error, expired PIN demo (`000000`) and sample PIN `482913`.
- **Session** overlay: on-demand trackpad via **Mouse** dock button (click/Enter pointer movement, left/right clicks), **Keyboard** text modal with validation, **Game** mode switch, quick menu with disconnect confirmation.
- **Gamepad** buttons with pressed state and last-input feedback; layout preset modal.
- Host **Connected clients**: toggle G/M/K permissions (mouse/keyboard enforce a single owner), mute/unmute, disconnect with confirmation; empty state when no clients remain.
- Host **Approve connection**: approve adds Sam to clients, reject removes the request, simulate request restores the sample request.
- Host **Slots**: assign clients to P1–P4 with a select; assigning a client clears its previous slot.
- Host **Pause inputs / Resume inputs**: locks permissions and shows the paused notice in the client session.
- Host **Telemetry**: refresh sample metrics.
- **Reset sample data** confirmation in client/host Settings.

## Fake data

All sample data lives in `app.js` inside `createInitialState()`:

- hosts: `DESKTOP-R2P`, `NOTE-R2P`, plus any manually added host;
- connected clients: John (`Pixel 9`, Gamepad P1) and Ana (`Tablet`, Desktop);
- pending request: Sam (`Pixel 9`) with sample PIN `482913`;
- slots: P1 John, P2 Ana, P3/P4 free;
- telemetry: sample RTT, bitrate, decode, FPS and packet loss values.

The header shows a **Sample data** badge. Names, PINs, addresses and metrics are fake; there are no real users, credentials or secrets. The stream viewport uses the local mock image `assets/windows-desktop.svg` as a stand-in for the Windows PC screen.

## Known limitations and assumptions

- The host panel represents the sample host `DESKTOP-R2P`; pairing `NOTE-R2P` in the client updates the client host list and can be connected in the mock, but the host panel remains the `DESKTOP-R2P` sample.
- PIN `482913` is intentionally visible as a demo hint; this is not a real authentication flow.
- Pairing, slot assignment and permissions are simplified state transitions for demonstration.
- Loading, empty and error states are driven by the mock controls or the sample flows, not by real network conditions.
- Dark only, as defined by the Norte design system; no light theme is provided.
- The mock does not persist state across reloads (no `localStorage`).

## Design system

Follows [`docs/design/DESIGN_SYSTEM.md`](../design/DESIGN_SYSTEM.md) — Norte:

- same dark color tokens, typography, spacing, radii, borders, shadows and motion tokens;
- Windows Fluent Icons glyphs (`Segoe Fluent Icons` with `Segoe MDL2 Assets` fallback);
- 44 px touch targets, focus-visible rings, semantic alerts/badges and accessible dialogs;
- English copy throughout, sample data clearly labeled.
