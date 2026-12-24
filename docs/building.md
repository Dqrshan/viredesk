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

Set `VIREDESK_RELAY` to supply the relay URL at launch. Otherwise the app uses the relay saved in **Connection settings**.

### Review UI states in debug builds

Debug builds can open straight into any screen and save a screenshot, which helps when reviewing design changes:

```sh
VIREDESK_PREVIEW=verify cargo run
VIREDESK_PREVIEW=viewer VIREDESK_PREVIEW_SIZE=460x760 VIREDESK_SHOT=/tmp/viewer.png cargo run
```

States: `home`, `code`, `error`, `settings`, `connecting`, `waiting`, `verify`, `wait-verify`, `approval`, `viewer-approval`, `permission`, `live`, `viewer`, `viewer-view`.

### Session test against a local relay

```sh
(cd relay-node && npm ci && PORT=8788 npm start) &
VIREDESK_TEST_RELAY=ws://127.0.0.1:8788 cargo test -- --ignored
```

This test captures the local desktop but never sends input to it.

## Package a release

On an x86-64 Linux build machine, install `dpkg-deb`, `rpmbuild`, `wixl`, `zip`, Flatpak with the Freedesktop 25.08 runtime and SDK, and [appimagetool](https://github.com/AppImage/appimagetool/releases). Supply the Linux and Windows release executables. Build the Linux executable against a glibc 2.35-compatible baseline such as Debian 12.

```sh
APPIMAGETOOL=/path/to/appimagetool packaging/package-release.sh 0.1.0 \
  /path/to/viredesk /path/to/viredesk.exe target/packages
```

The output includes Debian, RPM, AppImage, Flatpak, EXE, MSI, both portable archives, and SHA-256 checksums. The AppImage uses the host’s PipeWire runtime. If FUSE is unavailable, run it with `--appimage-extract-and-run`.

## Self-host the relay

The Node relay in `relay-node` listens on `PORT` (default 8788) and binds to all interfaces. Run `npm ci` and `npm start` in that directory. Put it behind HTTPS with WebSocket support for remote connections, and use the same `wss://` address on both devices. A single relay process must handle both peers for a session.

The relay writes one JSON line per event to stdout: `open`, `rejected` and `close`. Each `close` line records who ended the connection (`client`, `peer`, `relay` or `network`), the WebSocket close code, a short reason, how long it lasted and how much the client sent. Behind Cloudflare it also records the `cf-ray` ID, so you can match a line to Cloudflare's own logs. Rooms are shown as a salted hash that changes on every restart, and no IP addresses are logged. Set `RELAY_LOG=0` to turn logging off.

For example, `"endedBy":"network","code":1006` with no `detail` means the TCP connection was cut without a WebSocket close, by the network or a proxy in front of the relay.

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

The eight-digit invite identifies a temporary room and is visible to the relay; it is not a secret. Clients establish an encrypted Noise session and display its full fingerprint. Both people must compare every character over a trusted channel and confirm it matches before access can be approved. Do not continue if the fingerprints differ or you cannot independently verify them. The relay can observe connection metadata such as client addresses, timing, and packet sizes. Only approve a guest you recognize.

## Checks

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm --prefix relay ci
npm --prefix relay test
```
