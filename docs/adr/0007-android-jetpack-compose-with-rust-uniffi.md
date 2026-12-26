# Android Jetpack Compose UI with Shared Rust Core via UniFFI

We decided to build the Android app in Kotlin + Jetpack Compose (`android/` in this repository) backed by a shared Rust library (`crates/notepad-core/` and `crates/notepad-ffi/` generated via UniFFI), reusing our `git2` + `ureq` sync engine (`vendored-openssl`) across desktop and mobile.

`gpui-pre` currently has no Android platform backend, so reusing the desktop UI directly is not possible; isolating `gpui` to the desktop crate keeps `TextBuffer`, Markdown parsing, `Journal` frontmatter/`Mood` handling, `Sidebar` indexing, and `ConflictCopy` sync rules single-sourced in Rust while giving Android native IME, text selection, touch ergonomics, and Android Keystore credential storage (`TokenStore`).
