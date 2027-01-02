# Android Release Signing and Semver-Derived Version Code

`Status: accepted` (extends [ADR 0013](0013-automatic-updates-and-windows-startup-launch.md))

In-place Android APK updates (`ADR 0013`) fail with *"app not installed as it conflicts with an existing package"* whenever the downloaded APK's signing certificate differs from the installed APK or when `versionCode` does not strictly increase. Previously, `android/app/build.gradle.kts` silently fell back to the runner's ephemeral `debug.keystore` when `ANDROID_KEYSTORE_PATH` was missing, and `versionCode` defaulted to `1` locally or `github.run_number` in CI.

We decided to enforce consistent release signing, deterministic monotonic `versionCode` values, and isolated local debug installs:

- **Fail-closed release signing**: `release` builds (`assembleRelease`, `bundleRelease`, etc.) require `ANDROID_KEYSTORE_PATH`, `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS`, and `ANDROID_KEY_PASSWORD` (provided in CI from repository secrets). Release builds fail immediately if any of these are missing rather than falling back to an ephemeral debug keystore.
- **Deterministic semver `versionCode`**: `versionCode` defaults to `major * 1_000_000 + minor * 1_000 + patch` computed from `versionName` (for example, `2.1.1` → `2001001`), while still allowing an explicit `-PfolioVersionCode` override.
- **Isolated local `debug` package**: `buildTypes.debug` sets `applicationIdSuffix = ".debug"`, `versionNameSuffix = "-debug"`, and `"FOLIO Debug"` as the app name via debug resources so local dev/debug installs coexist side-by-side with signed GitHub Release installs of `app.folio.notes`.

## Considered Options

- **Keep `debug.keystore` fallback for local release builds and gate only in CI**: Rejected because any locally built `release` APK would silently carry an incompatible debug signature and still trigger package-conflict errors if sideloaded.
- **Continue using `github.run_number` for `versionCode`**: Rejected because `run_number` can diverge from semver across manual/local builds or workflow changes.

## Consequences

- Devices running an older release signed with an ephemeral CI debug keystore require one manual uninstall and clean install of the first persistently signed release APK before subsequent in-app updates work in-place.
- The persistent release `.jks` keystore must be kept safely backed up outside the repository; losing it breaks in-place upgrades for all existing Android installs.
- Minor and patch semver components must stay below `1000` for the `1_000_000 / 1_000 / 1` `versionCode` mapping.
