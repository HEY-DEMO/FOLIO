# Android App-Private SyncFolder and WorkManager Retry

We decided to store the Android `SyncFolder` Git working tree in app-private storage (`filesDir/sync_repo`), optionally paired with Android Storage Access Framework (SAF) open/export for standalone local `.md` notes, and to run sync on a foreground timer, an `onStop` flush, and a `WorkManager` job constrained on network connectivity (`NetworkType.CONNECTED`).

Native `git2` requires real POSIX filesystem paths and cannot operate inside SAF `content://` URIs, while requesting `MANAGE_EXTERNAL_STORAGE` adds Play Store friction and runtime permission overhead; using app-private storage plus `WorkManager` guarantees offline edits push automatically once connectivity returns without requiring the app to remain open.
