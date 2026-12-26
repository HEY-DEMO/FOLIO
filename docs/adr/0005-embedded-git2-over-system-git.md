# Embedded git2 Over System Git CLI

We decided to embed Git via the `git2` crate (`libgit2`) rather than spawning a system `git` subprocess.

Requiring end users—especially on Windows—to install and configure `git` on `PATH` creates setup friction for a standalone desktop notepad and risks interference from global `~/.gitconfig` or credential helpers. Embedding `git2` makes GitHub sync self-contained and lets us supply the OAuth token in memory via HTTPS credential callbacks, at the cost of `libgit2-sys` compile weight and binary size.
