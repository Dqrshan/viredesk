# VireDesk

![VireDesk, two screens connected through a relay](docs/banner.webp)

Free, open-source remote desktop for Linux and Windows. Share your screen, grant keyboard and mouse control, or join in view-only mode. Sessions are end-to-end encrypted and start only after the host approves.

[**Installers and portable builds**](https://github.com/Dqrshan/viredesk/releases/latest)

[Linux tar.gz](https://github.com/Dqrshan/viredesk/releases/latest/download/viredesk-linux-x64.tar.gz) · [Windows ZIP](https://github.com/Dqrshan/viredesk/releases/latest/download/viredesk-windows-x64.zip)

![A real VireDesk session: the helper enters the code, both people compare the fingerprint, the person sharing allows full control, and the helper types into a text editor on the other computer](assets/viredesk-demo.gif)

## Start a session

1. Install or extract VireDesk and open it on both computers.
2. The person who needs help chooses **Share my screen** and reads out the 8-digit code.
3. The helper types the code under **Connect to a screen** and chooses **Connect**.
4. Both people compare the session fingerprint. Choose **They match** only if every group is the same on both screens.
5. The person sharing chooses **View only** or **Full control**.

## During a session

- **Take control:** click inside the remote screen. Press **F12** to give the keyboard and mouse back to your own computer.
- **Shortcuts:** Ctrl+C, Ctrl+V and other key combinations go to the remote computer. On a Windows viewer, the Windows key, Alt+Tab and Ctrl+Esc are sent too. The keyboard button in the toolbar sends combinations your own system would otherwise catch.
- **Copy and paste:** text you paste while controlling is pasted on the remote computer. The person sharing can turn on **Send what I copy** to send text they copy back to the helper.
- **Pause control:** the person sharing can turn off **Allow mouse and keyboard** at any time without ending the session.
- **Full screen:** use the full-screen button in the toolbar. Moving the pointer to an edge of the window reaches the remote screen's edge, so auto-hiding taskbars and docks appear.
- **Stop:** **Stop sharing** or **Disconnect** ends the session for both people immediately.

## Platform support

| Platform | Hosting |
| --- | --- |
| Linux x64 | X11 and native Wayland. The download requires the PipeWire runtime. |
| Windows x64 | Primary monitor in an unlocked desktop session. |

On Wayland, approve the monitor in the desktop permission dialog. Control requires the compositor’s RemoteDesktop portal. On GNOME, enable **Allow Remote Interaction** before selecting **Share**.

The Voroa relay in Mumbai is preconfigured. To use your own, open **Connection settings** and see the [build and self-host guide](docs/building.md). Both computers need the same VireDesk version and relay.

[MIT License](LICENSE). The bundled Barlow and IBM Plex Mono fonts are under the [SIL Open Font License](docs/licenses).
