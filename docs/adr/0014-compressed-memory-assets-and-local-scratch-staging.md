# Compressed Memory Assets and Local Scratch Staging

`Status: accepted` (extends [ADR 0010](0010-live-block-rich-markdown-pane-and-image-assets.md))

FOLIO stores `Memory` images directly in the user's private GitHub repository under `SyncFolder/assets/` alongside Markdown `Note`s and `Journal`s (`ADR 0010`). Previously, only images exceeding `1920px` were re-encoded, leaving large uncompressed screenshots and photos in Git history, and unsaved scratch `Note`s wrote directly into `SyncFolder/assets/`.

We decided to compress all `Memory` images on save using pure-Rust `image` encoders, enforce a per-asset size guardrail, and stage scratch-note images locally until saved into `SyncFolder`:

- **Format-aware compression**: Downscale images larger than `1920px` on the longest edge, then re-encode opaque images to **JPEG (quality 82)** with metadata stripped, re-encode images containing alpha transparency to **PNG (`CompressionType::Best`)**, and keep animated GIFs intact. If an image was not downscaled and re-encoding does not reduce byte size, keep the original bytes.
- **Per-asset size cap**: Reject any `Memory` asset still exceeding **10 MB** after compression (such as large animated GIFs) with a clear error rather than letting oversized blobs block GitHub pushes.
- **Local scratch staging**: Unsaved scratch `Note`s save inserted `Memory` assets into `<fallback_folder>/assets/` instead of `SyncFolder/assets/`. Saving a scratch `Note` into `SyncFolder` copies and re-links its referenced `Memory` files into `SyncFolder/assets/` so discarded scratch notes never pollute the synced repository.

## Considered Options

- **Git LFS or external image hosting**: Rejected to keep `SyncFolder` self-contained, offline-capable, and free of extra account/quota dependencies (`ADR 0004`).
- **Lossy WebP (`libwebp-sys`)**: Rejected for now to avoid native C/NDK cross-compilation complexity across Windows and Android; pure-Rust JPEG-82 + best-compression PNG achieves strong size reduction with zero new build toolchains.

## Consequences

- Opaque `.png` screenshots inserted as `Memory` items are stored as `.jpg` in `assets/` unless the original PNG is already smaller.
- Existing already-committed images in `SyncFolder/assets/` are untouched; compression applies when inserting new `Memory` items.
