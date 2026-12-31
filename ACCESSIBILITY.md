# Accessibility

We want people who are not technical, including people with disabilities, to be able to start and end a support session. The design targets are text contrast of at least 4.5:1, keyboard-operable controls, and no reliance on color alone for state.

VireDesk has not had a formal accessibility audit. This page describes what the code does today.

## Supported environments

The desktop app runs on Linux x64 (X11 and Wayland) and Windows x64.

## What works

- Buttons, switches and access choices can take keyboard focus and show a focus ring.
- Dark mode is available in Connection settings.
- Windows resize freely, and layouts adapt to small sizes.
- While controlling a remote screen, **F12** returns the keyboard and mouse to your computer.

## Known limitations

- **Screen readers are not supported.** The app is built without egui's AccessKit integration, so assistive technology cannot read the interface.
- **Some light-mode text is below 4.5:1 contrast:** small labels inside display windows (about 3.0:1), orange text on the window background (about 4.2:1) and captions on the window background (about 4.3:1).
- **No reduced-motion setting.** Waiting lamps pulse and a spinner turns while connecting.
- **No in-app text size or high-contrast setting.**
- **The shared screen is an image.** The remote computer's accessibility information is not passed to the person viewing it, and audio is not transmitted.

## Report a barrier

[Open an accessibility issue](https://github.com/Dqrshan/viredesk/issues/new?template=accessibility.md), or email hello@drshn.tech if you prefer not to post publicly. Tell us what you were trying to do, what stopped you, your operating system, the VireDesk version and any assistive technology you use.
