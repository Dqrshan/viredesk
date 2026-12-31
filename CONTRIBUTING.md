# Contributing to VireDesk

Bug reports, fixes and documentation improvements are welcome. Participation is covered by the [Code of Conduct](CODE_OF_CONDUCT.md).

## Before you start

- **Bugs and ideas:** search the [existing issues](https://github.com/Dqrshan/viredesk/issues), then open one with a template.
- **Larger changes:** open an issue first so we can agree on the approach before you write code.
- **Security problems:** do not open an issue. Follow the [security policy](SECURITY.md).

## Project layout

| Path | Contents |
| --- | --- |
| `src` | Desktop app (Rust, egui/eframe) |
| `relay-node` | Node.js relay |
| `relay` | Cloudflare Workers relay |
| `website` | Project website |
| `packaging` | Installer and package definitions |

[PRODUCT.md](PRODUCT.md) describes who the app is for and its principles. [DESIGN.md](DESIGN.md) describes the visual system. Read them before changing the interface.

## Set up

[docs/building.md](docs/building.md) lists the Linux and Windows dependencies, how to run a local relay, and how to open any screen directly with `VIREDESK_PREVIEW`.

## Checks

CI runs these on every push and pull request. Run the ones that cover your change.

```sh
# Desktop app
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked

# Relays
(cd relay && npm ci && npm test)
(cd relay-node && npm ci && npm test)
```

## Pull requests

1. Fork the repository and branch from `main`.
2. Keep each pull request to one change, and add tests for new behavior where practical.
3. Write commit messages in the [Conventional Commits](https://www.conventionalcommits.org/) style used in the history, for example `fix(relay-node): load version without JSON import attributes`.
4. Update the README or `docs` when behavior changes.
5. For interface changes, include screenshots in light and dark mode, and check keyboard use and a small window (about 480 × 480).

Contributions are licensed under the [MIT License](LICENSE).
