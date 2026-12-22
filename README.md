# VireDesk

![VireDesk, two screens connected through a relay](docs/banner.webp)

Free, open-source remote desktop for Linux and Windows. Share your screen, grant keyboard and mouse control, or join in view-only mode. Sessions are end-to-end encrypted and start only after the host approves.

[**Installers and portable builds**](https://github.com/Dqrshan/viredesk/releases/latest)

[Linux tar.gz](https://github.com/Dqrshan/viredesk/releases/latest/download/viredesk-linux-x64.tar.gz) · [Windows ZIP](https://github.com/Dqrshan/viredesk/releases/latest/download/viredesk-windows-x64.zip)

## Start a session

1. Install or extract VireDesk and open it on both devices.
2. On the host, choose **Create invite** and share the code privately.
3. On the viewer, enter the code and choose **Connect**.
4. Compare the complete session fingerprint with each other over a trusted channel. Both people must confirm it matches.
5. On the host, choose **Allow view only** or **Allow control**. To control the remote desktop, click inside the viewer. Press **F12** to release input.

## Platform support

| Platform | Hosting |
| --- | --- |
| Linux x64 | X11 and native Wayland. The download requires the PipeWire runtime. |
| Windows x64 | Primary monitor in an unlocked desktop session. |

On Wayland, approve the monitor in the desktop permission dialog. Control requires the compositor’s RemoteDesktop portal. On GNOME, enable **Allow Remote Interaction** before selecting **Share**.

The Voroa relay in Mumbai is preconfigured. To use your own, see the [build and self-host guide](docs/building.md).

[MIT License](LICENSE)
