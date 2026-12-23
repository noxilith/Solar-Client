<p align="center">
  <img src="docs/banner.svg" alt="Solar Client" width="100%" />
</p>

<p align="center">
  <a href="https://github.com/noxilith/Solar-Client/releases/latest"><img alt="Download for Windows" src="https://img.shields.io/badge/Download-Windows%20installer-ff9a2e?style=for-the-badge&logo=windows&logoColor=white&labelColor=0b0c12" /></a>
</p>

<p align="center">
  <a href="https://github.com/noxilith/Solar-Client/releases"><img alt="Release" src="https://img.shields.io/github/v/release/noxilith/Solar-Client?style=flat-square&color=ff9a2e&labelColor=0b0c12" /></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-ffb454?style=flat-square&labelColor=0b0c12" />
  <img alt="Built with Rust and Tauri" src="https://img.shields.io/badge/built%20with-Rust%20%2B%20Tauri%202-ff6a2e?style=flat-square&labelColor=0b0c12" />
  <img alt="Minecraft Java Edition" src="https://img.shields.io/badge/Minecraft-Java%20Edition-5aa65a?style=flat-square&labelColor=0b0c12" />
</p>

<p align="center">
  <a href="#screenshots">Screenshots</a> ·
  <a href="#features">Features</a> ·
  <a href="#install">Install</a> ·
  <a href="#build-from-source">Build from source</a> ·
  <a href="#configuration">Configuration</a>
</p>

---

**Solar Client** is a custom launcher for Minecraft: Java Edition. It keeps every setup in its own instance, installs mods, packs and shaders from Modrinth and CurseForge in a click, brings in what you already have from other launchers, and stays out of your way. Written in Rust, it starts fast and uses very little memory.

## Screenshots

<p align="center">
  <img src="docs/screenshots/launchpad.png" alt="Launchpad with the selected instance, a big launch button and the instance library" width="86%" />
</p>
<p align="center"><sub>The Launchpad: pick an instance, press launch. Grid or list, grouped and filtered however you like.</sub></p>

<p align="center">
  <img src="docs/screenshots/instance.png" alt="An instance page with installed mods" width="48%" />
  <img src="docs/screenshots/browse.png" alt="Browsing Modrinth for mods" width="48%" />
</p>
<p align="center"><sub>Each instance has tabs for mods, resource packs, data packs, shaders, worlds, screenshots, settings, files and logs. Browse Modrinth and CurseForge without leaving the app.</sub></p>

<p align="center">
  <img src="docs/screenshots/palette.png" alt="Command palette" width="48%" />
  <img src="docs/screenshots/skins.png" alt="Skin changer" width="48%" />
</p>
<p align="center"><sub>Press <kbd>Ctrl</kbd>+<kbd>K</kbd> to jump anywhere or launch anything. Change your skin without opening a browser.</sub></p>

<p align="center">
  <img src="docs/screenshots/import.png" alt="Importing instances from other launchers" width="32%" />
  <img src="docs/screenshots/settings.png" alt="Settings" width="32%" />
  <img src="docs/screenshots/setup.png" alt="First-run setup" width="32%" />
</p>
<p align="center"><sub>Import from other launchers, tune everything in Settings, and get going with the first-run setup.</sub></p>

<p align="center"><sub>Screenshots use sample data.</sub></p>

## Features

### Play your way
- **Instances.** Every setup has its own game version, loader, memory, Java, window settings, icon and group. Duplicate, export, import and recover deleted ones from the trash.
- **Loaders.** Fabric, Quilt, Forge and NeoForge, plus plain vanilla. Forge and NeoForge are installed for you.
- **Smart defaults.** A new Fabric instance comes with a tuned set of performance mods and their configs. Memory is picked from your hardware, with Java arguments tuned for the game.
- **Shared `options.txt`.** Video, sound and key settings are shared between instances by default, so a new instance feels like your last one. Switch it off per instance when you want it separate.
- **Built-in Solar Client mod.** Fabric instances on Minecraft 26.3 can load a small built-in mod (HUD and branding). It is loaded by a JVM agent, never copied into your mods folder, and can be switched off per instance.
- **Per-instance settings.** Window size, JVM and game arguments, and optional commands before launch and after exit.

### Mods, packs and shaders
- **One place for everything.** Mods, resource packs, data packs and shaders from **Modrinth** and **CurseForge**.
- **Stay current.** One-click updates, "update all", a version picker, freeze a version, switch things off without deleting them. Optionally update before each launch.
- **Safe changes.** Dependencies are installed for you, and deleting something other mods need gets a warning. Change the game version and Solar Client moves your mods to matching builds, switches off the ones with no build, and can back up your worlds first.

### Bring everything with you
- **Import** instances from **Prism**, **MultiMC**, **Modrinth App**, **CurseForge**, **ATLauncher**, **GDLauncher** and the official launcher. They are copied, never touched.
- **Modpacks.** Install Modrinth `.mrpack` and CurseForge modpack files as new instances.

### Accounts and skins
- **Microsoft login** with as many accounts as you like, and offline accounts for singleplayer.
- **Skin changer.** Upload a skin, copy another player's, or reset yours.

### Everything around the game
- **Worlds** with one-click backups and restores, a **screenshot** gallery, **crash reports** and logs with one-click sharing, and playtime tracking.
- **Command palette** (<kbd>Ctrl</kbd>+<kbd>K</kbd>), a tray icon, optional **Discord Rich Presence**, an update notice, and a first-run setup.
- **Fast and light.** Files already on disk are never downloaded again, so a normal launch starts straight away, even offline.

## Install

### Windows

1. Download the latest **`Solar-Client-x.y.z-Setup.exe`** from the [Releases page](https://github.com/noxilith/Solar-Client/releases/latest).
2. Run it and follow the setup wizard. It installs for you alone or for everyone, and adds a Start menu entry.

> The installer is not code-signed yet, so Windows SmartScreen may say "unknown publisher". Choose **More info**, then **Run anyway**.

### Linux

There is no package yet. [Build it from source](#build-from-source); it takes one command.

## Build from source

You need [Rust](https://rustup.rs). On Linux you also need the Tauri dependencies (`webkit2gtk-4.1`, `gtk3`, `libsoup3`, `openssl`, `pkg-config`), and `libayatana-appindicator` if you want the tray icon.

```bash
git clone https://github.com/noxilith/Solar-Client.git
cd Solar-Client
cargo run
```

To build the Windows installer yourself, install the Tauri CLI and run it on Windows:

```bash
cargo install tauri-cli --version "^2" --locked
cargo tauri build --bundles nsis
```

The built-in mod and its agent are built with JDK 25 by `scripts/build-solar-mod.sh` (CI does this before the installer). A plain `cargo build` works without them and ships without the mod.

Pushing a tag such as `v0.1.0` builds the installer on GitHub Actions and publishes it as a release (see [`.github/workflows/release.yml`](.github/workflows/release.yml)).

Game data lives in `~/.local/share/solar-client` on Linux and `%APPDATA%\solar-client` on Windows.

## Configuration

Official builds embed a few public identifiers so players never have to set anything up. If you build it yourself, put these in the environment or in a gitignored `.env` file (see [`.env.example`](.env.example)).

| Variable | What it is for |
| --- | --- |
| `SOLAR_CF_KEY` | CurseForge API key. Without one, players can paste their own in Settings. |
| `SOLAR_MS_CLIENT_ID` | Azure application (client) ID for Microsoft login. |
| `SOLAR_DISCORD_ID` | Discord application ID for Rich Presence. Without one the toggle stays off. |

<details>
<summary><b>Microsoft login setup</b></summary>

Logging in needs your own Azure app registration:

1. Register an app at [portal.azure.com](https://portal.azure.com) for **Personal Microsoft accounts** and turn on **Allow public client flows** under Authentication.
2. Build with its Application (client) ID embedded (`SOLAR_MS_CLIENT_ID`), so players can just log in. Players can still enter their own ID in Settings, or set `SOLAR_MS_CLIENT_ID` at runtime.
3. Mojang must approve the app for the Minecraft API: <https://aka.ms/AppRegInfo>.

</details>

## Disclaimer

Solar Client is an unofficial project. It is not affiliated with or endorsed by Mojang or Microsoft. Minecraft is a trademark of Mojang Studios.
