# r2p design system — Norte

Norte is the official design system for r2p: a local-network remote control product with a Rust host on Windows and an Android client written in Kotlin. It is designed for personal, technical use: fast host discovery, clear permission management, low-noise desktop control and a touch gamepad that stays out of the way of the stream.

- **Preview:** [preview/index.html](preview/index.html)
- **Scope:** Android client (Jetpack Compose) and Windows host (Rust + egui/eframe).
- **Theme:** dark only. Light surfaces are intentionally out of scope for this version.
- **Language:** all product copy, documentation and preview content are in English.
- **Status:** initial system, selected from the three applied directions (V1 Norte). The M1 foundation shells apply these tokens on the host and client; code snippets below are reference implementations for the upcoming phases.

## Principles

1. **Calm control first.** The stream and the current state are the focus; chrome stays neutral and recedes until needed.
2. **One accent, clear hierarchy.** Blue (`--color-accent`) marks actions, focus and selection. Semantic colors are reserved for state, never decoration.
3. **Touch and desktop share one vocabulary.** The Android client and the Windows host use the same tokens, component anatomy and wording, adapted only for density and input method.
4. **State is never color-only.** Permissions, alerts and connection status always pair color with text, an icon or a shape.
5. **No hidden privilege.** Security and elevation states are explicit in the UI: PIN approval, permission toggles and the HIDMaestro helper notice are visible where they matter.

## Brand

- **Voice:** direct, technical, concise. Prefer concrete verbs: "Approve device", "Start game mode", "Pause inputs".
- **Personality:** dependable instrument, not a toy. Quiet confidence, precise numbers and obvious next actions.
- **Imagery:** no stock photography, illustrations or decorative gradients inside product surfaces. The stream viewport is the visual center; the host panel uses quiet technical detail.
- **Iconography:** Windows design system icons from the **Segoe Fluent Icons** font, with **Segoe MDL2 Assets** as the Windows 10 fallback, as documented in the Microsoft Learn Windows design guidance. Use the recommended icon sizes (16, 20, 24, 32, 40, 48, 64 px); Norte uses 16 px in dense controls and 20 px in headers, alerts and overlay actions.
- **Logo usage:** the r2p mark is a halftone dotted globe. Use [`assets/logo.svg`](../../assets/logo.svg) on light backgrounds, [`assets/logo-dark.svg`](../../assets/logo-dark.svg) on dark backgrounds, [`assets/logo-mono.svg`](../../assets/logo-mono.svg) for single-color contexts, and [`assets/favicon.svg`](../../assets/favicon.svg) for 16–64 px tiles. Keep clear space around it; do not recolor it outside the accent token pair.

### Icon set in the preview

| Purpose | Fluent Icons name | Unicode | Notes |
| --- | --- | --- | --- |
| Host / monitor | TVMonitor | `E7F4` | Host cards, host navigation |
| Client / phone | CellPhone | `E8EA` | Connected clients |
| Gamepad / game mode | Game | `E7FC` | Mode switches, slots, gamepad controls |
| Mouse | Mouse | `E962` | Permission toggles |
| Keyboard | KeyboardClassic | `E765` | Permission toggles and keyboard mode |
| Local network | Wifi | `E701` | Discovery, LAN status, telemetry |
| Lock / security | Lock | `E72E` | Disconnect, pairing, privileged helper notice |
| Confirm | CheckMark | `E73E` | Approve actions, success alerts |
| Warning | Warning | `E7BA` | Network warnings, pending states |
| Add | Add | `E710` | Add host, add device |
| Play | Play | `E768` | Session navigation |
| Pause | Pause | `E769` | Pause all remote inputs |
| Settings | Settings | `E713` | Settings and layout editor |
| Back / menu | ChevronLeft | `E76B` | Overlay navigation |
| Copy | Copy | `E8C8` | Copy tokens |

On Windows, render glyphs with `font-family: "Segoe Fluent Icons", "Segoe MDL2 Assets", sans-serif` and `aria-hidden="true"` for decorative icons; icon-only buttons must still have an accessible name. On Android, do not redistribute the Windows font file: export matching vector assets for the same icon names/codepoints, or use the equivalent Material symbol only where a direct Fluent export is not available. Keep icon meaning consistent across platforms.

## Tokens

### Color

Norte is dark-only. Values below are the source of truth for the preview and future clients.

| Token | Value | Role |
| --- | --- | --- |
| `--color-bg` | `#0F1115` | Page and device background |
| `--color-surface` | `#171A1F` | Cards and panels |
| `--color-surface-raised` | `#20242B` | Raised surfaces, secondary buttons, inputs |
| `--color-surface-overlay` | `#12151A` | Insets, sidebars, code blocks, stream overlays |
| `--color-border` | `#2E333B` | Default borders and dividers |
| `--color-border-strong` | `#3E4650` | Input borders, secondary button borders |
| `--color-text` | `#F3F5F8` | Primary text |
| `--color-text-muted` | `#A5ADB8` | Secondary text, helper copy, labels |
| `--color-accent` | `#479EF5` | Primary actions, selection, links, focus accent |
| `--color-accent-strong` | `#2F8BE8` | Hover/pressed accent |
| `--color-accent-contrast` | `#031A30` | Text and icons on accent fills |
| `--color-danger` | `#F26E6E` | Destructive actions and errors |
| `--color-success` | `#62D98B` | Online, allowed, success |
| `--color-warning` | `#F2C94C` | Pending, warnings, caution |
| `--color-info` | `#7AB8FF` | Informational states |
| `--color-focus` | `#7CC4FF` | Focus ring color |

**Contrast pairs (WCAG 2.x relative luminance):**

| Pair | Ratio | Result |
| --- | --- | --- |
| `--color-text` on `--color-bg` | 17.30:1 | AAA |
| `--color-text` on `--color-surface` | 15.97:1 | AAA |
| `--color-text` on `--color-surface-raised` | 14.26:1 | AAA |
| `--color-text-muted` on `--color-surface` | 7.70:1 | AAA |
| `--color-text-muted` on `--color-surface-raised` | 6.87:1 | AA |
| `--color-accent` on `--color-surface` | 6.21:1 | AA |
| `--color-accent-contrast` on `--color-accent` | 6.26:1 | AA |
| `--color-danger` on `--color-surface` | 6.01:1 | AA |
| `--color-success` on `--color-surface` | 9.82:1 | AAA |
| `--color-warning` on `--color-surface` | 10.99:1 | AAA |
| `--color-info` on `--color-surface` | 8.41:1 | AAA |
| `--color-focus` on `--color-bg` | 10.08:1 | AAA |

Tinted badge and alert backgrounds use `color-mix()` over the dark surface; verify text contrast whenever a new tint is introduced. Never use color alone to communicate permission or connection state.

### Typography

| Token | Family | Size | Line height | Weight |
| --- | --- | --- | --- | --- |
| `--font-sans` | `"Segoe UI Variable", "Segoe UI", ui-sans-serif, system-ui, Roboto, Arial, sans-serif` | — | — | — |
| `--font-mono` | `ui-monospace, "Cascadia Code", Consolas, monospace` | — | — | — |
| display | sans | 40 px (clamp 28–40) | 1.1 | 700 |
| heading | sans | 28 px (clamp 22–28) | 1.2 | 700 |
| subheading | sans | 18 px | 1.25 | 700 |
| body | sans | 15 px | 1.5 | 400 |
| caption / helper | sans | 12 px | 1.4–1.45 | 400–500 |
| label | sans | 12 px | 1.4 | 600 |
| code / metric | mono | 12–13 px | 1.55 | 500 |

Use monospace for addresses, ports, PINs, latency, bitrate, FPS and code. Keep headings sentence case; uppercase is reserved for short micro-labels and eyebrow text.

### Spacing, radius, border, shadow and motion

| Token | Value | Usage |
| --- | --- | --- |
| `--space-1` … `--space-7` | 4, 8, 12, 16, 24, 32, 48 px | Base unit 4 px; no arbitrary spacing outside the scale |
| `--radius-sm` | 4 px | Badges, small chips, inline samples |
| `--radius-md` | 6 px | Buttons, inputs, cards, host rows |
| `--radius-lg` | 10 px | Panels, windows, phone/stream containers |
| `--radius-pill` | 999 px | Pills, toggles, tags |
| `--border-width` | 1 px | Default hairline border |
| `--shadow-sm` | `0 1px 2px rgba(0, 0, 0, .3)` | Subtle card/button elevation |
| `--shadow-md` | `0 8px 24px rgba(0, 0, 0, .35)` | Floating device frames and dialogs |
| `--shadow-focus` | `0 0 0 2px #0F1115, 0 0 0 4px #7CC4FF` | Focus-visible ring |
| `--motion-fast` | 120 ms | Hover, press, focus transitions |
| `--motion-base` | 160 ms | Surface/color transitions |
| `--ease` | `cubic-bezier(.2, 0, 0, 1)` | Standard easing |

## Components

### Button

- **Purpose:** trigger an action; primary is reserved for the main next step in a view.
- **Variants:** `primary`, `secondary`, `ghost`, `destructive`; sizes default (44 px min height) and `small` (36 px min height for dense desktop rows).
- **States:** default, hover, active, focus-visible, disabled, loading. Loading keeps the label and shows a spinner; disabled lowers opacity and removes shadow/transform.
- **Anatomy:** optional Windows icon (16 px) + label; 8 px gap; radius `--radius-md`.
- **Accessibility:** minimum touch target 44 × 44 px on touch surfaces; never rely on color alone; icon-only buttons need `aria-label`/tooltip; focus uses `--shadow-focus`.

### Inputs and selection

- **Purpose:** collect device names, PINs, IP addresses, mode and permission choices.
- **Variants:** text input, select, checkbox, radio, error state, focus demo state.
- **States:** default, hover (accent border), focus-visible (accent border + focus ring), error (`aria-invalid="true"` + danger border + error text), disabled (reduced opacity).
- **Anatomy:** label above, control, optional helper text or error text. Error text is always accompanied by `aria-describedby`.
- **Accessibility:** labels are explicit (`for`/`id`); checkbox/radio rows are at least 44 px tall; error messages use text, not color alone.

### Host card / mobile host row

- **Purpose:** represent a discovered host and its pairing/session state.
- **Anatomy:** host icon, name, OS/IP metadata, status badge (`Paired`, `Waiting`, `Online`), latency/telemetry.
- **States:** default, selected (accent border and subtle accent fill), hover, focus-visible, add-host (dashed border).
- **Accessibility:** the whole row is a button with `aria-pressed` for selection; text metadata is not replaced by icons.

### Session overlay and stream viewport

- **Purpose:** show the live stream while keeping latency, quality and controls reachable without leaving the stream.
- **Anatomy:** stream surface, top bar (back/menu, telemetry pills, disconnect), status toast, bottom controls (trackpad zone, mouse buttons, keyboard toggle, game mode switch).
- **Rules:** overlays use translucent surface tokens and backdrop blur; telemetry uses monospace; never place controls over critical game UI without a way to hide/reposition them (layout editor in game mode).
- **Accessibility:** overlay buttons are at least 44 px; contrast remains readable over changing video via translucent dark surfaces; reduced motion removes transitions.

### Gamepad touch controls

- **Purpose:** turn the phone into an XInput controller in game mode.
- **Anatomy:** slot badge (`P1`), latency pill, layout settings button, L2/R2 triggers, left stick, D-pad, select/start, ABXY face buttons, right stick, footer with slot and permission status.
- **States:** pressed/active (accent fill), assigned slot, unassigned/locked (muted), layout-edit mode (settings icon).
- **Rules:** keep controls away from screen edges and camera cutouts; use translucent surfaces so the stream stays visible; remote keyboard/mouse are off by default and stated in the footer.
- **Accessibility:** minimum 44 px targets; each control has an accessible name; haptics/rumble is feedback, never the only confirmation of state.

### Permission toggles

- **Purpose:** show and change per-client input permissions (`G` gamepad, `M` mouse, `K` keyboard).
- **Anatomy:** icon + letter chip inside a compact toggle; active uses success tint, inactive uses muted border.
- **States:** allowed (success), blocked (muted), active interaction (can pulse/announce, but keep static state readable).
- **Accessibility:** include a tooltip/title and visible text summary; toggles are buttons with `aria-pressed`; do not rely on the letter alone — the tooltip and host summary describe the permission.

### Badge, alert, card, panel

- **Badge:** compact status label; variants neutral, success, warning, danger, info. Always pair with text.
- **Alert:** inline feedback for success, warning, danger and info; includes icon, strong summary and supporting text; role `status` or `alert` as appropriate.
- **Card:** standalone content block (host card, summary card) with radius `--radius-lg`, border, optional shadow.
- **Panel:** section container for connected clients, pairing, slots, telemetry; inset variant uses `--color-surface-overlay`.

### Table and code block

- **Table:** used in host panels for connected clients; minimum width 620 px inside a horizontal scroll wrapper; uppercase micro headers in muted text; monospace for latency.
- **Code block:** monospace, overlay surface, copy button; used for tokens/diagnostics. Copy feedback is announced via `role="status"`.

### Navigation

- **Host Windows:** left sidebar with icon + label navigation (`Session`, `Connected`, `Slots`, `Telemetry`, `Settings`), status footer and `Pause inputs`; collapses to a horizontal scroll row on narrow widths.
- **Android:** bottom tab bar (`Hosts`, `Session`, `Game`, `Settings`) with icon + label; active tab uses accent-tinted surface.
- **Focus order:** navigation follows visual order; overlay/menu actions are reachable before the stream controls; focus ring is always visible on keyboard navigation.

### PIN pairing dialog / approval panel

- **Purpose:** confirm a new device with a six-digit PIN and host approval.
- **Anatomy:** pending badge, helper copy with expiry, monospace PIN display, primary approve button and ghost reject button.
- **Rules:** PIN uses monospace with wide letter spacing; expiry and retry errors are explicit; the host can reject without leaking whether a device is known.

## Patterns

- **Host discovery:** page header, network status, host cards/list, manual IP add card, empty state when no hosts are found ("No hosts found. Check the local network or add one by IP.").
- **Pairing flow:** pending state on host, PIN display, approve/reject actions, success alert ("Trusted device saved") and error alert ("PIN expired").
- **Connected immersive mode (mobile):** when connected, the Android client locks to portrait and hides app chrome, header and bottom tabs. The stream fills the screen; Session keeps only a quick-menu button, one compact telemetry pill and a bottom dock (Mouse, Keyboard, Game). The trackpad is on demand via the Mouse dock button; the quick menu holds Hosts, Settings, Gamepad layout, Disconnect, Host panel (mock) and Reset sample data. Game shows only the quick menu, slot badge, layout button, gamepad controls and a small last-input pill.
- **Session permissions:** connected clients panel with permission chips, per-client mute, and explicit one-owner-at-a-time mouse/keyboard policy.
- **Game mode:** slot assignment (`P1`–`P4`), host physical controllers take the first slots, remote keyboard/mouse off by default, HIDMaestro elevated helper notice before UAC.
- **Loading and errors:** buttons keep their label during loading; errors use text + icon + semantic color; network degradation shows a warning alert with the adjusted bitrate.
- **Empty/disabled states:** disabled controls keep visible labels and explain what is missing (for example, "Waiting for PIN"); never hide the reason.

## Accessibility

- **Contrast:** key text/background pairs pass WCAG AA (most AAA); see the contrast table above. Re-check any new color-mix tint before shipping.
- **Focus:** all interactive controls use `:focus-visible` with `--shadow-focus`; focus is never removed without a replacement indicator.
- **Touch targets:** buttons, inputs, tabs and gamepad controls are at least 44 × 44 px on touch surfaces; small desktop row buttons are 36 px only in dense mouse/keyboard contexts.
- **Keyboard and screen readers:** labels are explicit; icon-only buttons have accessible names; status changes use `role="status"`/`aria-live` where appropriate; decorative Windows glyphs are `aria-hidden="true"`.
- **Motion:** respect `prefers-reduced-motion`; all transitions collapse to near-zero duration; loading spinner still communicates progress through the label.
- **Zoom and responsive layout:** grids collapse at 1000 px, host sidebar becomes horizontal at 880 px, page padding and type scale adapt at 620 px; no horizontal overflow at the tested viewport.
- **Known limitation:** dark only. A future light theme requires a separate token set and contrast audit; do not improvise light colors in components.

## Do and do not

| Do | Do not |
| --- | --- |
| Use `--color-accent` for the main action in a view. | Use accent color for every button, badge and border. |
| Pair color with text/icon for status and permissions. | Communicate allowed/blocked only with green/gray. |
| Use Segoe Fluent Icons glyphs at 16/20/24 px with accessible names. | Stretch, recolor or invent custom metaphors for common actions. |
| Keep telemetry in monospace and visually subordinate to the stream. | Put dense numbers on top of the video without a translucent surface. |
| Use 44 px touch targets in the Android client and gamepad overlay. | Shrink touch controls to fit more chrome. |
| Use the token scale for spacing, radius and motion. | Hardcode one-off colors, radii or timings in components. |
| State when remote keyboard/mouse are off and when UAC/HIDMaestro is needed. | Hide permission or elevation states until an action fails. |

## Code

### Token reference (CSS — used by the preview)

```css
:root {
  --color-bg: #0F1115;
  --color-surface: #171A1F;
  --color-surface-raised: #20242B;
  --color-surface-overlay: #12151A;
  --color-border: #2E333B;
  --color-border-strong: #3E4650;
  --color-text: #F3F5F8;
  --color-text-muted: #A5ADB8;
  --color-accent: #479EF5;
  --color-accent-strong: #2F8BE8;
  --color-accent-contrast: #031A30;
  --color-danger: #F26E6E;
  --color-success: #62D98B;
  --color-warning: #F2C94C;
  --color-info: #7AB8FF;
  --color-focus: #7CC4FF;
  --radius-sm: 4px;
  --radius-md: 6px;
  --radius-lg: 10px;
  --radius-pill: 999px;
  --border-width: 1px;
  --motion-fast: 120ms;
  --motion-base: 160ms;
  --ease: cubic-bezier(.2, 0, 0, 1);
}
```

### Android client (Kotlin + Jetpack Compose)

```kotlin
// ui/theme/NorteTokens.kt — reference snippet for the upcoming client.
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

object NorteTokens {
    val Bg = Color(0xFF0F1115)
    val Surface = Color(0xFF171A1F)
    val SurfaceRaised = Color(0xFF20242B)
    val SurfaceOverlay = Color(0xFF12151A)
    val Border = Color(0xFF2E333B)
    val BorderStrong = Color(0xFF3E4650)
    val Text = Color(0xFFF3F5F8)
    val TextMuted = Color(0xFFA5ADB8)
    val Accent = Color(0xFF479EF5)
    val AccentStrong = Color(0xFF2F8BE8)
    val AccentContrast = Color(0xFF031A30)
    val Danger = Color(0xFFF26E6E)
    val Success = Color(0xFF62D98B)
    val Warning = Color(0xFFF2C94C)
    val Info = Color(0xFF7AB8FF)
    val Focus = Color(0xFF7CC4FF)

    val RadiusMd = 6.dp
    val RadiusLg = 10.dp
    val Space2 = 8.dp
    val Space3 = 12.dp
    val Space4 = 16.dp
    val Space5 = 24.dp
}
```

```kotlin
// ui/components/NortePrimaryButton.kt — reference component.
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

@Composable
fun NortePrimaryButton(
    text: String,
    onClick: () -> Unit,
    enabled: Boolean = true,
    modifier: Modifier = Modifier,
) {
    Button(
        onClick = onClick,
        enabled = enabled,
        modifier = modifier.heightIn(min = 44.dp),
        shape = RoundedCornerShape(NorteTokens.RadiusMd),
        colors = ButtonDefaults.buttonColors(
            containerColor = NorteTokens.Accent,
            contentColor = NorteTokens.AccentContrast,
            disabledContainerColor = NorteTokens.Accent.copy(alpha = 0.45f),
            disabledContentColor = NorteTokens.AccentContrast.copy(alpha = 0.45f),
        ),
        contentPadding = PaddingValues(horizontal = NorteTokens.Space4),
    ) {
        Text(text = text)
    }
}
```

### Windows host (Rust + egui/eframe)

```rust
// src/ui/norte.rs — reference tokens for the upcoming host UI.
use egui::{Color32, CornerRadius, Stroke};

pub struct Norte;

impl Norte {
    pub const BG: Color32 = Color32::from_rgb(0x0F, 0x11, 0x15);
    pub const SURFACE: Color32 = Color32::from_rgb(0x17, 0x1A, 0x1F);
    pub const SURFACE_RAISED: Color32 = Color32::from_rgb(0x20, 0x24, 0x2B);
    pub const SURFACE_OVERLAY: Color32 = Color32::from_rgb(0x12, 0x15, 0x1A);
    pub const BORDER: Color32 = Color32::from_rgb(0x2E, 0x33, 0x3B);
    pub const BORDER_STRONG: Color32 = Color32::from_rgb(0x3E, 0x46, 0x50);
    pub const TEXT: Color32 = Color32::from_rgb(0xF3, 0xF5, 0xF8);
    pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xA5, 0xAD, 0xB8);
    pub const ACCENT: Color32 = Color32::from_rgb(0x47, 0x9E, 0xF5);
    pub const ACCENT_STRONG: Color32 = Color32::from_rgb(0x2F, 0x8B, 0xE8);
    pub const ACCENT_CONTRAST: Color32 = Color32::from_rgb(0x03, 0x1A, 0x30);
    pub const DANGER: Color32 = Color32::from_rgb(0xF2, 0x6E, 0x6E);
    pub const SUCCESS: Color32 = Color32::from_rgb(0x62, 0xD9, 0x8B);
    pub const WARNING: Color32 = Color32::from_rgb(0xF2, 0xC9, 0x4C);
    pub const FOCUS: Color32 = Color32::from_rgb(0x7C, 0xC4, 0xFF);

    pub const RADIUS_MD: u8 = 6;
    pub const RADIUS_LG: u8 = 10;

    pub fn primary_button_fill(ui: &mut egui::Ui, label: &str) -> egui::Response {
        ui.add(
            egui::Button::new(egui::RichText::new(label).color(Self::ACCENT_CONTRAST))
                .fill(Self::ACCENT)
                .corner_radius(CornerRadius::same(Self::RADIUS_MD))
                .stroke(Stroke::NONE)
                .min_size(egui::vec2(44.0, 44.0)),
        )
    }
}
```

Use the Windows icon font on Windows (`egui::FontFamily::Name("Segoe Fluent Icons")` or a dedicated icon font setup) with the same glyphs listed above; on Android, map the same semantic names to exported vector assets.

## Changelog

| Date | Change | Owner |
| --- | --- | --- |
| 2026-12-19 | Initial Norte design system selected (V1); preview updated to the single official direction and Windows Fluent icon glyphs applied. | `@gabrielSantosLima` |
| 2026-12-19 | Adopted the halftone globe logo assets (light, dark, mono, favicon) and documented their usage. | `@gabrielSantosLima` |

## Ownership

Owner: `@gabrielSantosLima`. Changes to tokens, components or iconography should update this document, the living preview in `docs/design/preview/`, and the future host/client implementations together. `docs/design/` is currently local-only and ignored by `.gitignore` by project decision.
