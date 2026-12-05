<p align="center">
  <img src="crates/akari-splash/assets/akari-avatar.png" width="96" height="96" alt="Akari Logo" />
</p>

<h1 align="center">Akari</h1>

<p align="center">
  <em>A themeable Linux greeter.</em>
</p>

<p align="center">
  <a href="https://github.com/anfsity/Akari/actions/workflows/ci.yml"><img src="https://github.com/anfsity/Akari/actions/workflows/ci.yml/badge.svg" alt="CI" /></a>
  <a href="https://anfsity.github.io/Akari/"><img src="https://github.com/anfsity/Akari/actions/workflows/docs.yml/badge.svg" alt="Documentation" /></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache_2.0-blue.svg" alt="License: Apache 2.0" /></a>
</p>

<p align="center">
  <a href="https://anfsity.github.io/Akari/">Documentation</a> ·
  <a href="https://anfsity.github.io/Akari/zh-cn/">中文文档</a> ·
  <a href="docs/getting-started/quick-start.md">Quick Start</a> ·
  <a href="docs/reference/cli.md">CLI Reference</a> ·
  <a href="docs/architecture/overview.md">Architecture</a>
</p>

---

**Akari** stands for **A**uthentication **K**it for **A**rtistic, **R**adiant **I**nterfaces.

Build your login screen with custom Flutter components, backgrounds, and animations. The Rust backend handles authentication through `greetd` and `PAM`, keeping theme development focused entirely on presentation.

> Named after Akari Hankui (半杭朱理) from *Asobi no Kankei*, a character I love.

## Showcase

https://github.com/user-attachments/assets/8062b487-7d72-44b5-802a-ac2a47c95b96

<sub>
Shown in order: native DRM/KMS startup splash (<code>akari-splash</code>), Terrace theme with a custom wallpaper, built-in <code>preset1</code> GLSL wet-glass shader with face-to-password fallback, and live shader tuning in Theme Studio (WIP).<br />
Credits: Terrace showcase wallpaper is <em>Hello world</em> by ashima (<a href="https://www.pixiv.net/artworks/71187447">Pixiv #71187447</a>; the built-in <code>themes/default</code> ships an original minimalist backdrop instead). <code>preset1</code> is a procedural Flutter Canvas + GLSL recreation inspired by a Wallpaper Engine animated background, and the avatar is a GPT-generated portrait of Akari Hankui.
</sub>

## Features

- **Custom Themes**: Compose Flutter widgets using the Theme SDK with typed login state, session selection, and power actions. Each theme owns its components, visual tokens, and assets.
- **Scenes and Animations**: Describe layout hierarchy, visibility rules, backgrounds, and motion in scene JSON. The selected theme and generated scene code are compiled directly into the executable.
- **Theme Studio**: A visual workspace to inspect and adjust scenes with an interactive canvas, layer hierarchy, property inspector, and undo/redo—supporting hot reload during development.
- **Artistic Visuals & Shaders**: Harness Flutter's graphics pipeline, including custom Canvas painters and fragment shaders (such as procedural rain, glass refraction, and light streaks).
- **Multi-Display & HiDPI**: Synchronize accounts, session choices, and authentication state across all connected monitors, adapting seamlessly to per-monitor resolutions and display scales.
- **Privilege Separation**: The Rust backend isolates PAM and `greetd` interactions over a private D-Bus interface, ensuring themes operate safely in presentation space.

## Architecture

```mermaid
flowchart TD
    subgraph Frontend["Frontend (Presentation)"]
        UI["Flutter Themes & Theme Studio"]
    end

    subgraph Backend["Backend (Authentication)"]
        Daemon["Rust Auth Daemon"]
    end

    subgraph System["System Layer"]
        Greetd["greetd & PAM"]
    end

    UI <-->|"Private D-Bus"| Daemon
    Daemon <-->|"Unix Socket / PAM"| Greetd
```

## Quick Start

### Prerequisites

Development requires Linux, FVM, Rust/Cargo, Flutter Linux build dependencies, and D-Bus utilities. Follow the [environment setup guide](docs/getting-started/installation.md) to prepare your system (`bootstrap-toolchain.sh` checks missing system packages first and offers to install them on Arch, Debian/Ubuntu, and Fedora).

### Bootstrap Toolchain

```sh
git clone https://github.com/anfsity/Akari.git
cd Akari
bash scripts/bootstrap-toolchain.sh          # add --runtime for boot login deployment
```

### Try in 30 Seconds

Run an isolated, resizable preview demonstrating authentication journeys (such as face unlock success and password fallback) without root privileges or a background daemon:

```sh
fvm dart run packages/akari_cli/bin/akari.dart preview --theme themes/fallback
```

Use `--scenario` to test specific journeys, `--theme themes/default` to try the default theme, or follow the [theme development guide](docs/guides/themes.md) to create your own.

## The Akari CLI

Akari includes a unified CLI (`packages/akari_cli/bin/akari.dart`) that manages the complete development, verification, and deployment lifecycle.

You can invoke commands directly with `fvm dart run packages/akari_cli/bin/akari.dart <command>`, or install the lightweight shell launcher and autocompletion (auto-detects `SHELL`, or pass `--shell zsh|bash`):

```sh
fvm dart run packages/akari_cli/bin/akari.dart install cli
```

You can also compile the CLI into a standalone native executable:

```sh
fvm flutter pub get
mkdir -p build
fvm dart compile exe packages/akari_cli/bin/akari.dart -o build/akari
```

Run `build/akari` from within the checkout, or set `AKARI_REPO_ROOT` when invoking repository-oriented commands from another directory (`akari login enable|disable|rollback|status|logs` and `akari splash enable|disable|status` work directly against an installed `/opt/akari` deployment without a checkout).

Once installed, use `akari <command>` directly from anywhere in the repository:

| Command | Description |
| :--- | :--- |
| **`akari preview`** | Open an automated, standalone preview window (`--scenario`, `--theme`) |
| **`akari run`** | Run the greeter with a mock backend on an isolated D-Bus session |
| **`akari run studio`** | Launch the visual Theme Studio scene editor |
| **`akari run sway`** | Test inside nested or headless Sway with custom DPI scaling |
| **`akari run splash`** | Preview the standalone native loading animation |
| **`akari build`** | Compile the selected Flutter theme bundle, Rust backend, and native splash |
| **`akari verify`** | Run analyzer, Rust checks, and unit tests across all packages |
| **`akari generate-scenes`** | Compile `*.scene.json` definitions into typed Dart code |
| **`akari install`** | Build and deploy Akari to `/opt/akari` as system greeter |
| **`akari login enable`** | Configure systemd to use Akari on next boot |
| **`akari login disable`** | Restore the previous system display manager |
| **`akari login status`** | Check current deployment and systemd service state |
| **`akari login logs`** | View service journal or component logs (`service`, `backend`, `flutter`, `sway`, `lifecycle`, `bus`) |
| **`akari splash enable` / `disable` / `status`** | Toggle or inspect the production boot & session-handoff splash |

For shared flags (`--theme`, `--mode`, `--jobs`, `--format`), see the [CLI reference](docs/reference/cli.md).

## Production Deployment

To deploy Akari as your default system greeter on a systemd host using `greetd` and `Sway`:

```sh
# Build as regular user and deploy with sudo prompts
akari install --theme themes/default

# Enable Akari for next boot (your active desktop session is never interrupted)
akari login enable
```

To check status, rollback, or uninstall:

```sh
akari login status     # Inspect installed release and boot selection
akari splash status    # Check whether the production splash screen is enabled
akari splash disable   # Skip the startup & session-handoff splash (re-enable with enable)
akari login rollback   # Switch to the previous deployed version
akari login disable    # Restore previous display manager
akari uninstall        # Remove Akari login installation (retains preferences & logs)
```

If you ever need to disable Akari from a TTY without the repository or Dart SDK, run:

```sh
sudo python3 /opt/akari/manage.py disable
```

For keyring PAM configuration (`--keyring auto|gnome|kwallet`), Gaze face authentication setup, and recovery procedures, see [production deployment](docs/reference/cli.md#production-login-installation).

## Compatibility & Known Limitations

- **Verified environment**: Full bare-metal deployment (`akari install` + `akari login enable`) has currently been tested only on **Arch Linux (`systemd`, `greetd`, `Sway` greeter compositor, `Hyprland` target session)**.
- **Other distros & GPUs**: `akari install` / `configure-keyring` includes package support for `pacman`, `apt-get`, and `dnf`, while `akari login enable-gaze` is currently scoped to stock Arch Linux PAM rules (`system-local-login`, `system-login`, `system-auth`). Non-Arch distributions, NVIDIA proprietary DRM, multi-GPU laptops, and other compositors have not yet been boot-tested.
- **Known display handoff gap**: Brief black screens/mode-setting flashes can still occur between GRUB, `akari-splash`, Sway, and the target compositor startup.
- **Help wanted**:
  - Seamless boot/session display handoff without black screens ([Issue #6](https://github.com/anfsity/Akari/issues/6))
  - Cross-distro, GPU driver, and compositor compatibility reports ([Issue #7](https://github.com/anfsity/Akari/issues/7))

Use the [compatibility report form](https://github.com/anfsity/Akari/issues/new?template=compatibility-report.yml) for bare-metal and QEMU/KVM results. Include the failing stage and sanitized logs; remove usernames and other personal data before posting.

## Documentation

Full documentation and guides are available on the [documentation site](https://anfsity.github.io/Akari/) (and in the [`docs/`](docs/) directory):

| Topic | Guide |
| :--- | :--- |
| **Theme Development** | [Create a custom theme](docs/guides/themes.md) |
| **Component Authoring** | [Build custom widgets](docs/guides/components.md) |
| **Visual Editing** | [Theme Studio guide](docs/internal/theme-studio.md) |
| **Display & Scaling** | [Display and DPI testing](docs/guides/display-testing.md) |
| **greetd Validation** | [greetd integration testing](docs/guides/greetd-testing.md) |
| **Architecture & Codebase** | [Architecture overview](docs/architecture/overview.md) · [Code map](docs/architecture/code-map.md) |

## Security

See [SECURITY.md](SECURITY.md) for Akari's privilege-separation boundaries and instructions on privately reporting security issues.

## License

Distributed under the [Apache License 2.0](LICENSE).
