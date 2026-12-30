# ModForge

A free PC gaming management platform for Windows, by Frontline Systems. Manage your games, mods, saves, graphics settings and backups in one place.

**Status: 2.0 alpha, in development. There is no public release to download yet.**

ModForge manages single-player games, and supports FiveM as a separate platform for server and resource work. It never changes GTA Online or Red Dead Online, helps with cheating, or works around anti-cheat.

## What works

| Area | GTA V Legacy | GTA V Enhanced | Red Dead Redemption 2 |
|---|---|---|---|
| Find and launch the game | Experimental | Experimental | Experimental |
| Find, inspect, compare and back up saves | Experimental | Experimental | Experimental |
| Edit saves | Not available | Not available | Not available |
| Graphics settings | Experimental | Not available | View only |
| Install and manage mods | Experimental | Not available | Not available |
| Repair mod files | Experimental | Not available | Not available |

"Experimental" means automated tests pass but it has not been confirmed on the real game. Work on a copy.

Graphics Studio, Performance Centre, Hardware Centre, Discover and Downloads are planned. See the [roadmap](docs/ROADMAP.md).

## Build it

Windows 10 or 11, Node.js 22, Rust and the Visual Studio C++ build tools:

```powershell
npm ci
npm run tauri dev
```

Full steps are in [Building on Windows](docs/BUILD_WINDOWS.md).

## Documents

- [Architecture](docs/ARCHITECTURE.md)
- [Roadmap](docs/ROADMAP.md)
- [Phase 1 plan and report](docs/PHASE1_PLAN.md)
- [Game integration SDK](docs/GAME_INTEGRATION_SDK.md)
- [Update infrastructure](docs/UPDATE_INFRASTRUCTURE.md)
- [Security](SECURITY.md)
- [Changelog](CHANGELOG.md)

© 2026 Frontline Systems. Game names and artwork belong to their owners. ModForge is not affiliated with Rockstar Games or Take-Two Interactive.
