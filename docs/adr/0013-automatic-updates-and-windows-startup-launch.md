# Automatic Updates and Windows Startup Launch

`Status: accepted`

FOLIO publishes each release from GitHub Releases (`HEY-DEMO/FOLIO`) with a Windows Setup `.exe`, a Windows portable `.zip`, a universal Android `.apk`, and `SHA256SUMS.txt`. Users had to find and run new releases by hand, and the desktop app had no way to start with Windows. We decided to add update checks and installs on both platforms, plus an opt-in Windows startup launch:

- **Shared update engine (`folio_core::updates`)**: All release lookup, semver comparison, asset selection, download, and SHA-256 verification live in `crates/folio-core`. Desktop calls it directly; Android calls it through `folio-ffi`. The check reads the public GitHub Releases endpoint with no GitHub token. Release assets are selected by platform:
  - Windows: `folio-v{version}-windows-x86_64-setup.exe`
  - Android: `folio-v{version}-android-universal.apk`
  - Checksums: `SHA256SUMS.txt` from the same release.
  A downloaded file is installed only when its SHA-256 matches the checksum file. A newer version is a release whose `major.minor.patch` is greater than the running app version.
- **Startup and manual checks**: Both apps check once on startup when `check_updates_on_startup` is on (default `true`). Settings gains an **Updates** category (desktop: **Updates & Startup**) with a **Check for Updates** button, a **Check on startup** switch, the current version, and status text. Manual checks show errors; startup checks fail quietly. A manual check that finds a newer version downloads and installs through the same flow as a startup check.
- **Safe install gate**: An update never interrupts the user. Downloading may run in the background, but installation waits until the app is unlocked, all open notes are saved, and no dialog is open. On desktop, FOLIO flushes the active journal, saves dirty tabs when they have a path, and waits if a save dialog is needed. On Android, journal auto-save and open tabs must be clean before the installer opens.
- **Desktop (Windows) install**: FOLIO downloads the Setup `.exe` to a temporary update folder, verifies it, then closes and runs the installer silently (`/SILENT /SUPPRESSMSGBOXES /NORESTART /CLOSEAPPLICATIONS`). The installer's `[Run]` entry launches FOLIO after installation, including silent installs, so the new version starts automatically. Portable ZIP users also update through the Setup `.exe`, which installs a normal per-user copy.
- **Android install**: Android does not allow silent APK installs for normal apps. FOLIO downloads the universal APK to its cache, verifies it, and opens Android's system package installer through a `FileProvider` URI. First-time users may need to allow installs from FOLIO in system settings; FOLIO opens that settings page when needed. The user taps Install in the system dialog.
- **Windows startup launch**: On the first desktop launch, FOLIO asks once whether to launch on Windows startup. The answer is stored (`startup_prompt_answered`), and Yes sets `launch_on_startup` and writes the current executable path to `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` under `FOLIO`. Settings has a matching switch. If startup launch is on, FOLIO refreshes the registry path on launch so a moved executable keeps working. The first-run prompt waits until AppLock is unlocked.

## Consequences

- Update checks need no user login and work for both apps from the same public release metadata.
- Adding a release asset name change requires updating one shared constant set in `folio_core::updates`.
- Windows installs restart FOLIO; unsaved scratch tabs without a path stop the gate until the user saves or closes them, so updates never discard work.
- Android updates always require one system confirmation tap because of the Android security model.
- Config gains `check_updates_on_startup`, `startup_prompt_answered`, and `launch_on_startup`, defaulting compatibly for existing `config.toml` files.
