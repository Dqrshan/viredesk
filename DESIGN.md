# Design

The visual system for the VireDesk desktop app. Tokens live in `src/ui/theme.rs`, icons in `src/ui/icons.rs`.

## World

The look borrows from a two-way radio's faceplate: a light grey casing, white panels, an inset green-grey display window for codes and data, and indicator lamps for live state. It is a working tool for a stressful moment, so it stays calm and familiar and keeps its character in a few precise details: the display window, the lamps, and the orange signal colour.

Dark mode is optional and off by default. Connection settings saves the choice between light and dark. Dark mode pairs a charcoal casing and slate panels with green-tinted displays, bright orange actions and dark labels on filled buttons. The table below lists the light palette.

## Colour

| Token | Hex | Use |
| --- | --- | --- |
| `CASING` | `#EDEFF2` | Window background |
| `FACE` | `#FFFFFF` | Panels, buttons, fields |
| `INSET` | `#F5F6F8` | Hover fill, icon wells, chips |
| `LINE` / `LINE_STRONG` | `#DCE0E5` / `#C3C9D1` | Hairlines; control borders |
| `INK` | `#15181D` | Text, the dark button |
| `TEXT_2` / `TEXT_3` | `#4F5865` / `#68707C` | Body copy; captions (white surfaces only) |
| `SIGNAL` | `#C9450F` | The one primary action per screen, focus rings, links, "live" |
| `LAMP` | `#F25F1C` | Indicator lamp glow only, never text |
| `GO` | `#157347` | Connected, verified, switch on |
| `STOP` | `#B42330` | Stop sharing, decline, errors |
| `LCD` / `LCD_EDGE` / `LCD_INK` | `#E4EAE0` / `#C4CEBE` / `#1A2216` | Display windows |

Orange is reserved for the primary action and live state. Everything else stays neutral.

## Type

- Barlow (400, 500, 600, 700) for all interface text. Fixed sizes: 30/24 headings, 19 section titles, 15 body, 13 captions.
- IBM Plex Mono (500, 600) only for data: codes, fingerprints, timers, resolution and frame rate.
- Both are bundled under the SIL Open Font License (`docs/licenses`).

## Components

- **Panel:** `FACE` fill, 14 px radius, 1 px `LINE`, a soft 1 px shadow.
- **Display window:** `LCD` fill with a small mono label in capitals inside it (for example `INVITE CODE`). Used for the code entry, the shared code, the fingerprint and the live timer.
- **Buttons:** `Primary` (orange), `Dark` (ink), `Secondary` (outlined), `Danger` (red outline), `Stop` (solid red), `Ghost` (toolbar). 32, 40 or 46 px high. Hover darkens over 160 ms, press sinks by half a pixel, keyboard focus draws a 2 px orange ring.
- **Lamp:** a small glowing dot. Pulses for waiting states and stays steady for settled ones.
- **Stepper:** four steps for each role. Done steps are green with a check, the current step is ink (orange once the session is live).
- **Choice tile:** a large clickable option with an icon well, used when the host chooses access.
- **Switch:** green when on, with a label and an explanation.
- **Banner:** inline, never modal. Red for errors, white for information such as updates.
- **Toast:** a dark pill at the bottom centre for confirmations that need no action. Fades out after 3 s.

## Layout

- The home screen is one panel split into **Share your screen** and **Connect to a screen**. It goes side by side from 700 px and stacks below that.
- Session screens use a 640 px column. Home and settings use 880 px. Gutters are 24 px, or 16 px below 560 px.
- The remote screen fills the window under a 50 px toolbar. Below 720 px the toolbar drops the stats and shortens its labels.

## Icon and mark

A white pointer with two orange signal arcs on an ink tile (`packaging/viredesk.svg`). The in-app mark is drawn from the same geometry in `icons::mark`. Interface icons are 24-unit stroke drawings with round caps and one stroke weight.

## Motion

State only: hover fades, a lamp pulse while waiting, a spinner while connecting, and the toast fade. There are no entrance animations.
