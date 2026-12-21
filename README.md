# Solar Client

A custom Minecraft: Java Edition launcher written in Rust with [Tauri 2](https://tauri.app).

## Features

- Browses and filters the official Mojang version manifest (releases, snapshots, old betas/alphas)
- Downloads game files, libraries, assets and Mojang's own Java runtime, then launches the game
- Microsoft account login (OAuth device-code flow) with your skin shown in the top bar
- Offline accounts for singleplayer and offline-mode servers

Planned: instances, a skin changer, Fabric support with a mod browser (Modrinth), and settings for Java path and game directory.

## Build and run

You need Rust and the Tauri Linux dependencies (`webkit2gtk-4.1`, `gtk3`, `libsoup3`, `openssl`, `pkg-config`).

```bash
cargo run
```

Game data is stored in `~/.local/share/solar-client`.

## Microsoft login setup

Logging in needs your own Azure app registration:

1. Register an app at [portal.azure.com](https://portal.azure.com) for **Personal Microsoft accounts** and turn on **Allow public client flows** under Authentication.
2. Paste its Application (client) ID in the Accounts tab, or set `SOLAR_MS_CLIENT_ID`.
3. Mojang must approve the app for the Minecraft API: <https://aka.ms/AppRegInfo>.

## Disclaimer

Solar Client is an unofficial project. It is not affiliated with or endorsed by Mojang or Microsoft. Minecraft is a trademark of Mojang Studios.
