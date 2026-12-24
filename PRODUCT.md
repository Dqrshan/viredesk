# Product

<!-- impeccable:product-schema 1 -->

## Platform

Native desktop app (Linux x64 on X11 and Wayland, Windows x64), built with Rust and egui/eframe. The design language is the app's own; it does not mimic GTK or WinUI. Windows are freely resizable and every screen must work from a small window (about 480 × 480) up to full screen.

## Users

- A technician (IT support, a repair shop, the "computer person" in a family) helping someone who is not technical.
- A friend or relative sharing their screen casually to get help with a problem.

Both sides are usually on a call or chat while they use the app. The person sharing is often anxious or unsure, so the host side must feel safe and obvious. The person helping wants speed: type a code, get in, work.

## Product Purpose

VireDesk is an open-source alternative to AnyDesk for attended remote support. One person shares their screen with a one-time code, the other connects, both confirm a fingerprint, and the host chooses view-only or full control. Success is a session that starts in under a minute without either person having to read documentation, and a host who never feels that control was taken without consent.

## Positioning

Free and open source (MIT), with no account, no installation requirement (portable builds) and a self-hostable relay. Sessions are end-to-end encrypted (Noise NN, ChaCha20-Poly1305). The relay only forwards ciphertext. Nothing starts without the host's explicit approval, and the host can choose view-only.

## Operating Context

- Invites are 8-digit one-time codes (format 1234-5678) that expire after five minutes.
- Both people compare a session fingerprint over a trusted channel (phone call, chat) before access is granted.
- On Wayland the desktop's own portal dialog also asks the host to pick a monitor.
- The viewer controls the remote desktop inside the app window, optionally full screen. F12 releases input.
- The default relay is the Voroa relay in Mumbai (wss://viredesk.onvoroa.com). Users can point both devices at their own relay.

## Capabilities and Constraints

- Roles: host (shares) and viewer (connects). Access levels: view only, control.
- Hosting: primary monitor on Windows, X11 root window, or the portal-selected Wayland monitor.
- No accounts, address book or persistent device IDs. A code is single-use.
- Light theme only (user decision).

## Brand Commitments

- Name: VireDesk.
- The logo and icon may be redesigned (user approved).

## Evidence on Hand

- `docs/banner.webp`, the README, and the packaging metadata. No testimonials, user counts or benchmarks exist; do not invent any.

## Product Principles

1. The host is always in charge: consent is explicit, visible and revocable at any time.
2. One obvious next step on every screen. Nobody should have to read to know what to do.
3. Security is shown plainly in human terms, never as jargon or theatre.
4. The helper's path is fast: code, connect, work.
5. Honest status: say what is happening and what to do when something fails.

## Accessibility & Inclusion

Readable at default scale for non-technical users. Text contrast at least 4.5:1, keyboard-operable controls, no reliance on color alone for state.
