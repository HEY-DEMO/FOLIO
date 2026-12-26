# GPUI Native Executor Over Tokio

We decided to use GPUI's built-in `BackgroundExecutor` (`cx.spawn`) for asynchronous work (file I/O, search, background parsing) rather than adding `tokio` as a runtime dependency.

Running a second async executor alongside GPUI adds build weight and runtime bridging complexity for no gain in a local desktop notepad. If a future feature requires a `tokio`-coupled crate, a lightweight compatibility bridge or runtime can be introduced inside `storage` or `services` later.
