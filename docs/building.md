# Build and self-host VireDesk

## Build the desktop app

Use a current stable Rust toolchain and a desktop with working OpenGL support. Linux builds use the PipeWire runtime library. For Wayland hosting, run PipeWire and install the XDG Desktop Portal backend for your compositor.

**Linux (Debian or Ubuntu)**

```sh
sudo apt-get install build-essential cmake pkg-config libclang-dev libpipewire-0.3-dev libxkbcommon-dev libwayland-dev libgl1-mesa-dev libx11-dev libxcursor-dev libxi-dev libxrandr-dev
cargo build --locked --release
./target/release/viredesk
```

**Linux (Fedora)**

```sh
sudo dnf install gcc cmake pkgconf-pkg-config clang-devel pipewire-devel libxkbcommon-devel wayland-devel mesa-libGL-devel libX11-devel libXcursor-devel libXi-devel libXrandr-devel
cargo build --locked --release
./target/release/viredesk
```

**Windows** requires the Rust MSVC toolchain and Visual Studio Build Tools with the C++ desktop workload.

```powershell
cargo build --locked --release
.\target\release\viredesk.exe
```

Set `VIREDESK_RELAY` to supply the relay URL at launch. The Relay settings field can override it for the current app run.

## Package a release

On an x86-64 Linux build machine, install `dpkg-deb`, `rpmbuild`, `wixl`, `zip`, Flatpak with the Freedesktop 25.08 runtime and SDK, and [appimagetool](https://github.com/AppImage/appimagetool/releases). Supply the Linux and Windows release executables. Build the Linux executable against a glibc 2.35-compatible baseline such as Debian 12.

```sh
APPIMAGETOOL=/path/to/appimagetool packaging/package-release.sh 0.1.0 \
  /path/to/viredesk /path/to/viredesk.exe target/packages
```

The output includes Debian, RPM, AppImage, Flatpak, EXE, MSI, both portable archives, and SHA-256 checksums. The AppImage uses the host’s PipeWire runtime. If FUSE is unavailable, run it with `--appimage-extract-and-run`.

## Self-host the relay

The Node relay in `relay-node` listens on `PORT` (default 8788) and binds to all interfaces. Run `npm ci` and `npm start` in that directory. Put it behind HTTPS with WebSocket support for remote connections, and use the same `wss://` address on both devices. A single relay process must handle both peers for a session.

## Run your own Cloudflare relay

With Node.js 22 or later and a Cloudflare account:

```sh
cd relay
npm ci
npx wrangler login
npm run deploy
```

Use the resulting `wss://viredesk-relay.<subdomain>.workers.dev` origin for both clients. The Worker uses SQLite-backed Durable Objects with WebSocket hibernation. It can run on the Workers Free plan within its usage limits. Relay availability and any account-level charges depend on the plan and usage. See [Cloudflare Durable Objects pricing](https://developers.cloudflare.com/durable-objects/platform/pricing/).

For local testing on one machine:

```sh
cd relay
npm ci
npm run dev -- --ip 127.0.0.1 --port 8787
```

Enter `ws://127.0.0.1:8787` in both clients. The app only permits plain WebSockets on loopback addresses. Use the Worker’s HTTPS WebSocket endpoint to connect two physical machines.

## Session privacy

The invite contains a random room identifier and a separate 256-bit shared secret. Only the room identifier is sent to the relay. The Rust clients use the Noise protocol through the `snow` crate to authenticate the peer and encrypt approval, frames, and input. The relay routes encrypted packets and can observe connection metadata such as client addresses, timing, and packet sizes. It does not store desktop frames or input events. Anyone holding the invite can request access, so send it privately and confirm the guest before approval.

## Checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm --prefix relay ci
npm --prefix relay test
```
