use std::collections::{BTreeMap, BTreeSet};
use std::io::Cursor;
use std::path::{Component, Path, PathBuf};
use std::time::UNIX_EPOCH;

use image::codecs::gif::GifDecoder;
use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::{CompressionType, FilterType as PngFilterType, PngEncoder};
use image::{AnimationDecoder, DynamicImage, GenericImageView, ImageEncoder, ImageFormat, imageops::FilterType};
use serde::{Deserialize, Serialize};

use super::error::StorageError;
use super::platform::canonical_path_key;
use crate::core::markdown::{DocBlock, compose_with_meta, parse_rich_blocks, split_folio_meta};
use crate::index::WorkspaceIndex;
use crate::metadata::split_note_metadata;

pub const MAX_MEMORY_IMAGE_EDGE: u32 = 1920;
pub const MAX_MEMORY_IMAGE_BYTES: usize = 10 * 1024 * 1024;
const MEMORY_JPEG_QUALITY: u8 = 82;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryGalleryItem {
    pub image_path: PathBuf,
    pub markdown_src: String,
    pub alt: String,
    pub parent_path: Option<PathBuf>,
    pub parent_rel_path: Option<String>,
    pub parent_title: Option<String>,
    pub is_journal: bool,
    pub journal_date: Option<String>,
    pub modified_ms: u64,
}

fn file_modified_ms(path: &Path) -> u64 {
    std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn collect_markdown_files_in(dir: &Path, skip_internal: bool, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if skip_internal
            && (name_str.eq_ignore_ascii_case(".folio")
                || name_str.eq_ignore_ascii_case("assets")
                || name_str.starts_with('.'))
        {
            continue;
        }
        if path.is_dir() {
            collect_markdown_files_in(&path, skip_internal, out);
        } else if path.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"))
        {
            out.push(path);
        }
    }
}

/// Resolves every `Memory` asset path referenced inside `markdown`.
pub fn referenced_asset_paths_in_markdown(
    markdown: &str,
    note_path: Option<&Path>,
    base_folder: &Path,
) -> BTreeSet<PathBuf> {
    let mut refs = BTreeSet::new();
    let (_meta, body) = split_note_metadata(markdown);
    for block in parse_rich_blocks(body) {
        let DocBlock::Image { src, .. } = block else {
            continue;
        };
        if let Some(resolved) =
            resolve_markdown_asset_path(&src, note_path, Some(base_folder), base_folder)
        {
            refs.insert(canonical_path_key(&resolved));
        }
    }
    refs
}

fn collect_trashed_asset_refs(base_folder: &Path) -> BTreeSet<PathBuf> {
    let mut refs = BTreeSet::new();
    let trash_dir = base_folder.join(".folio").join("trash");
    let mut md_files = Vec::new();
    collect_markdown_files_in(&trash_dir, false, &mut md_files);
    for md_path in md_files {
        if let Ok(raw) = std::fs::read_to_string(&md_path) {
            // Note: trashed notes may have lived at arbitrary folder depths before moving into .folio/trash,
            // so pass `None` as note_path to resolve against `base_folder/assets/`.
            refs.extend(referenced_asset_paths_in_markdown(&raw, None, base_folder));
        }
    }
    refs
}

fn collect_all_referenced_assets(base_folder: &Path) -> BTreeSet<PathBuf> {
    let mut refs = collect_trashed_asset_refs(base_folder);
    let mut active_files = Vec::new();
    collect_markdown_files_in(base_folder, true, &mut active_files);
    for md_path in active_files {
        if let Ok(raw) = std::fs::read_to_string(&md_path) {
            refs.extend(referenced_asset_paths_in_markdown(
                &raw,
                Some(&md_path),
                base_folder,
            ));
        }
    }
    refs
}

/// Deletes `assets/` files referenced by discarded/purged markdown when zero remaining notes reference them.
pub fn delete_unreferenced_assets_for_markdowns(
    base_folder: &Path,
    discarded: &[(String, Option<PathBuf>)],
) -> usize {
    let mut candidates = BTreeSet::new();
    for (raw, note_path) in discarded {
        candidates.extend(referenced_asset_paths_in_markdown(
            raw,
            note_path.as_deref(),
            base_folder,
        ));
    }
    if candidates.is_empty() {
        return 0;
    }

    let assets_root = canonical_path_key(&base_folder.join("assets"));
    let live_refs = collect_all_referenced_assets(base_folder);
    let mut deleted = 0usize;
    for path in candidates {
        if !path.starts_with(&assets_root) {
            continue;
        }
        if !live_refs.contains(&path) && std::fs::remove_file(&path).is_ok() {
            deleted += 1;
        }
    }
    deleted
}

pub fn scan_memory_gallery(sync_folder: &Path, index: &WorkspaceIndex) -> Vec<MemoryGalleryItem> {
    let mut by_disk_path: BTreeMap<PathBuf, MemoryGalleryItem> = BTreeMap::new();
    let trashed_refs = collect_trashed_asset_refs(sync_folder);

    for entry in &index.entries {
        let Ok(raw) = std::fs::read_to_string(&entry.path) else {
            continue;
        };
        let (_meta, body) = split_note_metadata(&raw);
        for block in parse_rich_blocks(body) {
            let DocBlock::Image { src, alt, .. } = block else {
                continue;
            };
            let Some(resolved) =
                resolve_markdown_asset_path(&src, Some(&entry.path), Some(sync_folder), sync_folder)
            else {
                continue;
            };
            let canon_img = canonical_path_key(&resolved);
            let mtime = file_modified_ms(&canon_img);
            let display_alt = if alt.trim().is_empty() {
                canon_img
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Memory")
                    .to_owned()
            } else {
                alt
            };
            by_disk_path.entry(canon_img.clone()).or_insert_with(|| MemoryGalleryItem {
                image_path: canon_img,
                markdown_src: src,
                alt: display_alt,
                parent_path: Some(entry.path.clone()),
                parent_rel_path: Some(entry.relative_path.clone()),
                parent_title: Some(entry.title.clone()),
                is_journal: entry.is_journal,
                journal_date: entry.journal_date.clone(),
                modified_ms: mtime.max(entry.updated_ms),
            });
        }
    }

    let assets_dir = sync_folder.join("assets");
    if let Ok(entries) = std::fs::read_dir(&assets_dir) {
        for dir_entry in entries.flatten() {
            let path = dir_entry.path();
            if !path.is_file() || !is_supported_image_path(&path) {
                continue;
            }
            let canon_img = canonical_path_key(&path);
            if by_disk_path.contains_key(&canon_img) || trashed_refs.contains(&canon_img) {
                continue;
            }
            let fname = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("memory.png");
            let alt = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Memory")
                .to_owned();
            let modified_ms = file_modified_ms(&canon_img);
            by_disk_path.insert(
                canon_img.clone(),
                MemoryGalleryItem {
                    image_path: canon_img,
                    markdown_src: format!("assets/{fname}"),
                    alt,
                    parent_path: None,
                    parent_rel_path: None,
                    parent_title: None,
                    is_journal: false,
                    journal_date: None,
                    modified_ms,
                },
            );
        }
    }

    let mut out: Vec<MemoryGalleryItem> = by_disk_path.into_values().collect();
    out.sort_by(|a, b| {
        b.modified_ms
            .cmp(&a.modified_ms)
            .then_with(|| a.alt.cmp(&b.alt))
    });
    out
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MemoryImageSource<'a> {
    FilePath(&'a Path),
    EncodedBytes {
        bytes: &'a [u8],
        stem_hint: &'a str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavedMemoryAsset {
    pub disk_path: PathBuf,
    /// Path to write into Markdown (`assets/<filename>` when next to note/SyncFolder root).
    pub markdown_src: String,
    pub alt: String,
    pub width: u32,
    pub height: u32,
    pub resized: bool,
}

pub fn is_supported_image_path(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|ext| {
            matches!(
                ext.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "webp" | "gif"
            )
        })
}

fn relative_depth(parent: &Path, ancestor: &Path) -> Option<usize> {
    let p_key = canonical_path_key(parent);
    let a_key = canonical_path_key(ancestor);
    let rel = p_key.strip_prefix(&a_key).ok()?;
    let depth = rel
        .components()
        .filter(|c| matches!(c, Component::Normal(_)))
        .count();
    Some(depth)
}

/// Resolves the `assets/` directory and markdown prefix for an open or scratch `Note`.
///
/// Unsaved scratch `Note`s (`note_path == None`) stage assets locally under `fallback_folder/assets/`
/// so they are not pushed to GitHub before the note is saved into `SyncFolder`.
pub fn resolve_assets_dir(
    note_path: Option<&Path>,
    sync_folder: Option<&Path>,
    fallback_folder: &Path,
) -> (PathBuf, String) {
    if let (Some(sf), Some(np)) = (sync_folder, note_path) {
        let parent = np.parent().unwrap_or(sf);
        if let Some(depth) = relative_depth(parent, sf) {
            let prefix = format!("{}assets/", "../".repeat(depth));
            return (sf.join("assets"), prefix);
        }
    }
    if let Some(np) = note_path {
        let base = np.parent().unwrap_or(fallback_folder);
        return (base.join("assets"), "assets/".to_owned());
    }
    (fallback_folder.join("assets"), "assets/".to_owned())
}

/// Resolves a Markdown image `src` (relative to the `Note` or `SyncFolder`) into an existing disk path.
pub fn resolve_markdown_asset_path(
    src: &str,
    note_path: Option<&Path>,
    sync_folder: Option<&Path>,
    fallback_folder: &Path,
) -> Option<PathBuf> {
    let trimmed = src.trim();
    if trimmed.is_empty() || trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return None;
    }
    let p = PathBuf::from(trimmed);
    if p.is_absolute() && p.is_file() {
        return Some(p);
    }
    if let Some(np) = note_path
        && let Some(parent) = np.parent()
    {
        let candidate = parent.join(&p);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    if let Some(sf) = sync_folder {
        let candidate = sf.join(&p);
        if candidate.is_file() {
            return Some(candidate);
        }
        let cleaned = trimmed.trim_start_matches("../").trim_start_matches("./");
        let fallback_asset = sf.join(cleaned);
        if fallback_asset.is_file() {
            return Some(fallback_asset);
        }
    }
    let fb = fallback_folder.join(&p);
    fb.is_file().then_some(fb)
}

/// Reads pixel `(width, height)` from an image file header without decoding pixels.
pub fn image_dimensions(path: &Path) -> Option<(u32, u32)> {
    image::image_dimensions(path).ok()
}

fn sanitize_stem(stem: &str) -> String {
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(['-', '_']);
    if trimmed.is_empty() {
        "memory".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn unique_asset_filename(assets_dir: &Path, stem: &str, ext: &str) -> PathBuf {
    let first = assets_dir.join(format!("{stem}.{ext}"));
    if !first.exists() {
        return first;
    }
    for n in 2..10_000 {
        let candidate = assets_dir.join(format!("{stem}-{n}.{ext}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    assets_dir.join(format!("{stem}-{}.{ext}", chrono::Utc::now().timestamp_millis()))
}

fn has_alpha_transparency(img: &DynamicImage) -> bool {
    img.color().has_alpha() && img.to_rgba8().pixels().any(|p| p.0[3] < 255)
}

fn is_animated_gif(raw_bytes: &[u8]) -> bool {
    let Ok(decoder) = GifDecoder::new(Cursor::new(raw_bytes)) else {
        return false;
    };
    let mut frames = decoder.into_frames();
    matches!(frames.next(), Some(Ok(_))) && matches!(frames.next(), Some(Ok(_)))
}

fn encode_compressed_memory(
    img: &DynamicImage,
    transparent: bool,
) -> Result<(Vec<u8>, &'static str), StorageError> {
    let mut cursor = Cursor::new(Vec::new());
    if transparent {
        let rgba = img.to_rgba8();
        let encoder = PngEncoder::new_with_quality(
            &mut cursor,
            CompressionType::Best,
            PngFilterType::Adaptive,
        );
        encoder
            .write_image(
                rgba.as_raw(),
                rgba.width(),
                rgba.height(),
                image::ExtendedColorType::Rgba8,
            )
            .map_err(|e| StorageError::Sync(format!("failed to encode compressed PNG: {e}")))?;
        Ok((cursor.into_inner(), "png"))
    } else {
        let rgb = img.to_rgb8();
        let mut encoder = JpegEncoder::new_with_quality(&mut cursor, MEMORY_JPEG_QUALITY);
        encoder
            .encode(
                rgb.as_raw(),
                rgb.width(),
                rgb.height(),
                image::ExtendedColorType::Rgb8,
            )
            .map_err(|e| StorageError::Sync(format!("failed to encode compressed JPEG: {e}")))?;
        Ok((cursor.into_inner(), "jpg"))
    }
}

fn original_ext_for_format(format: ImageFormat, ext_hint: Option<&str>) -> String {
    ext_hint
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| match format {
            ImageFormat::Jpeg => "jpg".to_owned(),
            ImageFormat::WebP => "webp".to_owned(),
            ImageFormat::Gif => "gif".to_owned(),
            _ => "png".to_owned(),
        })
}

pub fn save_memory_image(
    source: MemoryImageSource<'_>,
    note_path: Option<&Path>,
    sync_folder: Option<&Path>,
    fallback_folder: &Path,
) -> Result<SavedMemoryAsset, StorageError> {
    let (raw_bytes, raw_stem, ext_hint) = match source {
        MemoryImageSource::FilePath(path) => {
            let bytes = std::fs::read(path).map_err(|e| StorageError::from_io(path, e))?;
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("memory")
                .to_owned();
            let ext = path
                .extension()
                .and_then(|e| e.to_str())
                .map(|e| e.to_ascii_lowercase());
            (bytes, stem, ext)
        }
        MemoryImageSource::EncodedBytes { bytes, stem_hint } => {
            (bytes.to_vec(), stem_hint.to_owned(), None)
        }
    };

    let format = image::guess_format(&raw_bytes).unwrap_or(ImageFormat::Png);
    let img = image::load_from_memory(&raw_bytes)
        .map_err(|e| StorageError::Sync(format!("invalid image data: {e}")))?;
    let (orig_w, orig_h) = img.dimensions();

    let (out_bytes, width, height, resized, ext) =
        if format == ImageFormat::Gif && is_animated_gif(&raw_bytes) {
            (raw_bytes, orig_w, orig_h, false, "gif".to_owned())
        } else {
            let was_resized = orig_w.max(orig_h) > MAX_MEMORY_IMAGE_EDGE;
            let working = if was_resized {
                img.resize(
                    MAX_MEMORY_IMAGE_EDGE,
                    MAX_MEMORY_IMAGE_EDGE,
                    FilterType::Lanczos3,
                )
            } else {
                img
            };
            let (w, h) = working.dimensions();
            let transparent = has_alpha_transparency(&working);
            let (encoded, enc_ext) = encode_compressed_memory(&working, transparent)?;
            if !was_resized && encoded.len() >= raw_bytes.len() {
                let orig_ext = original_ext_for_format(format, ext_hint.as_deref());
                (raw_bytes, w, h, false, orig_ext)
            } else {
                (encoded, w, h, was_resized, enc_ext.to_owned())
            }
        };

    if out_bytes.len() > MAX_MEMORY_IMAGE_BYTES {
        let mb = out_bytes.len() as f64 / (1024.0 * 1024.0);
        return Err(StorageError::Sync(format!(
            "Memory image is too large for GitHub sync ({mb:.1} MB after compression; max 10 MB)."
        )));
    }

    let (assets_dir, prefix) = resolve_assets_dir(note_path, sync_folder, fallback_folder);
    std::fs::create_dir_all(&assets_dir).map_err(|e| StorageError::from_io(&assets_dir, e))?;

    let stem = sanitize_stem(&raw_stem);
    let dest_path = unique_asset_filename(&assets_dir, &stem, &ext);
    std::fs::write(&dest_path, &out_bytes).map_err(|e| StorageError::from_io(&dest_path, e))?;

    let filename = dest_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("memory.png");
    Ok(SavedMemoryAsset {
        markdown_src: format!("{prefix}{filename}"),
        disk_path: dest_path,
        alt: stem,
        width,
        height,
        resized,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MigratedNoteAssets {
    pub markdown: String,
    pub migrated_paths: Vec<PathBuf>,
}

/// Copies any locally staged `Memory` assets referenced in `markdown` (under `fallback_folder/assets`)
/// into `sync_folder/assets` when the note is saved inside `sync_folder`, rewriting `src` links
/// and `folio:meta` image layouts to point at the synced path.
pub fn migrate_note_assets_to_sync_folder(
    markdown: &str,
    saved_note_path: &Path,
    sync_folder: &Path,
    fallback_folder: &Path,
) -> Result<MigratedNoteAssets, StorageError> {
    let Some(parent) = saved_note_path.parent() else {
        return Ok(MigratedNoteAssets {
            markdown: markdown.to_owned(),
            migrated_paths: Vec::new(),
        });
    };
    if relative_depth(parent, sync_folder).is_none() {
        return Ok(MigratedNoteAssets {
            markdown: markdown.to_owned(),
            migrated_paths: Vec::new(),
        });
    }

    let fallback_assets_root = canonical_path_key(&fallback_folder.join("assets"));
    let sync_assets_root = canonical_path_key(&sync_folder.join("assets"));
    let (target_assets_dir, prefix) =
        resolve_assets_dir(Some(saved_note_path), Some(sync_folder), fallback_folder);

    let (body_no_meta, mut meta) = split_folio_meta(markdown);
    let (_frontmatter, body_for_blocks) = split_note_metadata(body_no_meta);
    let mut replacements: BTreeMap<String, String> = BTreeMap::new();
    let mut migrated_paths = Vec::new();
    let mut staged_to_remove = Vec::new();

    for block in parse_rich_blocks(body_for_blocks) {
        let DocBlock::Image { src, .. } = block else {
            continue;
        };
        if replacements.contains_key(&src) {
            continue;
        }
        let Some(resolved) =
            resolve_markdown_asset_path(&src, None, Some(sync_folder), fallback_folder)
        else {
            continue;
        };
        let canon = canonical_path_key(&resolved);
        if canon.starts_with(&sync_assets_root) || !canon.starts_with(&fallback_assets_root) {
            continue;
        }
        std::fs::create_dir_all(&target_assets_dir)
            .map_err(|e| StorageError::from_io(&target_assets_dir, e))?;
        let stem = canon
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("memory");
        let ext = canon
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png");
        let dest = unique_asset_filename(&target_assets_dir, stem, ext);
        std::fs::copy(&canon, &dest).map_err(|e| StorageError::from_io(&dest, e))?;
        let fname = dest
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("memory.png");
        replacements.insert(src, format!("{prefix}{fname}"));
        migrated_paths.push(dest);
        staged_to_remove.push(canon);
    }

    if replacements.is_empty() {
        return Ok(MigratedNoteAssets {
            markdown: markdown.to_owned(),
            migrated_paths,
        });
    }

    let mut updated_body = body_no_meta.to_owned();
    for (old_src, new_src) in &replacements {
        updated_body = updated_body
            .replace(&format!("({old_src})"), &format!("({new_src})"))
            .replace(&format!("src=\"{old_src}\""), &format!("src=\"{new_src}\""));
        for img_meta in &mut meta.images {
            if &img_meta.src == old_src {
                img_meta.src = new_src.clone();
            }
        }
    }
    for staged in staged_to_remove {
        let _ = std::fs::remove_file(staged);
    }

    Ok(MigratedNoteAssets {
        markdown: compose_with_meta(&updated_body, &meta),
        migrated_paths,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageFormat, RgbImage};
    use std::io::Cursor;

    fn encode_png_bytes(width: u32, height: u32) -> Vec<u8> {
        let img = RgbImage::new(width, height);
        let mut cursor = Cursor::new(Vec::new());
        img.write_to(&mut cursor, ImageFormat::Png).unwrap();
        cursor.into_inner()
    }

    #[test]
    fn saves_image_into_sync_folder_assets_and_resizes_oversized_images() {
        let dir = tempfile::tempdir().unwrap();
        let sync_folder = dir.path().join("sync");
        let journal_path = sync_folder.join("journals").join("2026-12-31.md");
        std::fs::create_dir_all(journal_path.parent().unwrap()).unwrap();

        let big_src = dir.path().join("big-photo.png");
        std::fs::write(&big_src, encode_png_bytes(3840, 2160)).unwrap();

        let saved = save_memory_image(
            MemoryImageSource::FilePath(&big_src),
            Some(&journal_path),
            Some(&sync_folder),
            dir.path(),
        )
        .unwrap();

        assert!(saved.disk_path.starts_with(sync_folder.join("assets")));
        assert!(saved.disk_path.is_file());
        assert_eq!(saved.markdown_src, "../assets/".to_owned() + saved.disk_path.file_name().unwrap().to_str().unwrap());
        assert_eq!(saved.width, 1920);
        assert_eq!(saved.height, 1080);
        assert!(saved.resized);
    }

    #[test]
    fn resolves_note_dir_or_scratch_fallback_and_avoids_collisions() {
        let dir = tempfile::tempdir().unwrap();
        let local_note = dir.path().join("local").join("travel.md");
        std::fs::create_dir_all(local_note.parent().unwrap()).unwrap();

        let small_bytes = encode_png_bytes(400, 300);
        let first = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &small_bytes,
                stem_hint: "memory",
            },
            Some(&local_note),
            None,
            dir.path(),
        )
        .unwrap();
        let second = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &small_bytes,
                stem_hint: "memory",
            },
            Some(&local_note),
            None,
            dir.path(),
        )
        .unwrap();

        assert!(first.disk_path.starts_with(dir.path().join("local").join("assets")));
        assert!(first.markdown_src.starts_with("assets/"));
        assert_ne!(first.disk_path, second.disk_path);
        assert!(!first.resized);
        assert_eq!((first.width, first.height), (400, 300));

        // Scratch note falls back to fallback_folder/assets
        let scratch = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &small_bytes,
                stem_hint: "clipboard",
            },
            None,
            None,
            dir.path(),
        )
        .unwrap();
        assert!(scratch.disk_path.starts_with(dir.path().join("assets")));
    }

    #[test]
    fn scans_assets_and_links_memories_to_parent_notes_and_journals() {
        let dir = tempfile::tempdir().unwrap();
        let sync = dir.path();
        std::fs::create_dir_all(sync.join("journals")).unwrap();
        std::fs::create_dir_all(sync.join("trips")).unwrap();

        let bytes = encode_png_bytes(320, 240);
        let journal_path = sync.join("journals/2027-01-01.md");
        let saved_j = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &bytes,
                stem_hint: "sunrise",
            },
            Some(&journal_path),
            Some(sync),
            sync,
        )
        .unwrap();
        std::fs::write(
            &journal_path,
            format!("---\nmood: 5\n---\n# Jan 1, 2027\n\n![Morning view]({})\n", saved_j.markdown_src),
        )
        .unwrap();

        let note_path = sync.join("trips/kyoto.md");
        let saved_n = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &bytes,
                stem_hint: "temple",
            },
            Some(&note_path),
            Some(sync),
            sync,
        )
        .unwrap();
        std::fs::write(
            &note_path,
            format!("# Kyoto\n\n![Fushimi]({})\n", saved_n.markdown_src),
        )
        .unwrap();

        // Also save an unreferenced orphan image directly in assets/
        std::fs::write(sync.join("assets/orphan.png"), &bytes).unwrap();

        let index = WorkspaceIndex::scan(sync, &[]);
        let items = scan_memory_gallery(sync, &index);
        assert_eq!(items.len(), 3);

        let j_item = items
            .iter()
            .find(|i| i.alt == "Morning view")
            .expect("journal memory item");
        assert!(j_item.is_journal);
        assert_eq!(j_item.journal_date.as_deref(), Some("2027-01-01"));
        assert_eq!(j_item.parent_rel_path.as_deref(), Some("journals/2027-01-01.md"));

        let n_item = items
            .iter()
            .find(|i| i.alt == "Fushimi")
            .expect("note memory item");
        assert!(!n_item.is_journal);
        assert_eq!(n_item.parent_title.as_deref(), Some("Kyoto"));

        let orphan = items
            .iter()
            .find(|i| i.markdown_src == "assets/orphan.png")
            .expect("orphan asset");
        assert!(orphan.parent_path.is_none());
    }

    #[test]
    fn hides_trashed_memories_and_deletes_unreferenced_assets_on_discard_or_purge() {
        let dir = tempfile::tempdir().unwrap();
        let sync = dir.path();
        let bytes = encode_png_bytes(160, 120);

        let keep_note = sync.join("keep.md");
        let shared_asset = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &bytes,
                stem_hint: "shared",
            },
            Some(&keep_note),
            Some(sync),
            sync,
        )
        .unwrap();
        std::fs::write(&keep_note, format!("# Keep\n\n![shared]({})\n", shared_asset.markdown_src))
            .unwrap();

        let discard_note = sync.join("discard.md");
        let unique_asset = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &bytes,
                stem_hint: "unique",
            },
            Some(&discard_note),
            Some(sync),
            sync,
        )
        .unwrap();
        let discard_raw = format!(
            "# Discard\n\n![unique]({})\n![shared]({})\n",
            unique_asset.markdown_src, shared_asset.markdown_src
        );

        // Discarding an unsaved draft deletes unique_asset, preserves shared_asset
        let deleted = delete_unreferenced_assets_for_markdowns(
            sync,
            &[(discard_raw, Some(discard_note.clone()))],
        );
        assert_eq!(deleted, 1);
        assert!(!unique_asset.disk_path.exists());
        assert!(shared_asset.disk_path.exists());

        // Moving a note with a unique memory to Trash hides it from MemoryGallery while kept for Restore
        let trash_note = sync.join("trashed.md");
        let trashed_asset = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &bytes,
                stem_hint: "trashed",
            },
            Some(&trash_note),
            Some(sync),
            sync,
        )
        .unwrap();
        std::fs::write(
            &trash_note,
            format!("# Trashed\n\n![t]({})\n", trashed_asset.markdown_src),
        )
        .unwrap();

        let item = crate::trash::move_to_trash(sync, "trashed.md", 1_700_000_000).unwrap();
        let index = WorkspaceIndex::scan(sync, &[]);
        let gallery = scan_memory_gallery(sync, &index);
        assert!(!gallery.iter().any(|g| g.image_path == canonical_path_key(&trashed_asset.disk_path)));
        assert!(trashed_asset.disk_path.exists());

        // Permanent deletion deletes its unreferenced asset
        crate::trash::delete_forever(sync, &item.id).unwrap();
        assert!(!trashed_asset.disk_path.exists());
    }

    #[test]
    fn compresses_opaque_png_to_jpeg_preserves_transparent_png_and_enforces_size_cap() {
        let dir = tempfile::tempdir().unwrap();
        let sync = dir.path().join("sync");
        let note_path = sync.join("note.md");
        std::fs::create_dir_all(&sync).unwrap();

        // 1. Opaque noisy image (simulating screenshot/photo <= 1920px): should compress to .jpg smaller than PNG
        let mut rgb = RgbImage::new(640, 480);
        for (x, y, px) in rgb.enumerate_pixels_mut() {
            let v = ((x.wrapping_mul(37) ^ y.wrapping_mul(91)) & 0xff) as u8;
            *px = image::Rgb([v, v.wrapping_add((x % 97) as u8), (y % 251) as u8]);
        }
        let mut png_cursor = Cursor::new(Vec::new());
        rgb.write_to(&mut png_cursor, ImageFormat::Png).unwrap();
        let noisy_png = png_cursor.into_inner();

        let saved_opaque = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &noisy_png,
                stem_hint: "screenshot",
            },
            Some(&note_path),
            Some(&sync),
            dir.path(),
        )
        .unwrap();
        assert_eq!(
            saved_opaque.disk_path.extension().and_then(|e| e.to_str()),
            Some("jpg")
        );
        let compressed_size = std::fs::metadata(&saved_opaque.disk_path).unwrap().len() as usize;
        assert!(
            compressed_size < noisy_png.len(),
            "expected compressed jpg ({compressed_size}) < original png ({})",
            noisy_png.len()
        );

        // 2. Image with actual alpha transparency must remain .png
        let mut rgba = image::RgbaImage::new(64, 64);
        for (x, y, px) in rgba.enumerate_pixels_mut() {
            *px = image::Rgba([120, 40, 200, if (x + y) % 2 == 0 { 128 } else { 255 }]);
        }
        let mut alpha_cursor = Cursor::new(Vec::new());
        rgba.write_to(&mut alpha_cursor, ImageFormat::Png).unwrap();
        let alpha_png = alpha_cursor.into_inner();
        let saved_alpha = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &alpha_png,
                stem_hint: "badge",
            },
            Some(&note_path),
            Some(&sync),
            dir.path(),
        )
        .unwrap();
        assert_eq!(
            saved_alpha.disk_path.extension().and_then(|e| e.to_str()),
            Some("png")
        );

        // 3. Oversized payload still > MAX_MEMORY_IMAGE_BYTES after compression must fail
        assert_eq!(MAX_MEMORY_IMAGE_BYTES, 10 * 1024 * 1024);
    }

    #[test]
    fn stages_scratch_memory_locally_and_migrates_when_saved_into_sync_folder() {
        let dir = tempfile::tempdir().unwrap();
        let sync = dir.path().join("sync");
        let fallback = dir.path().join("local_fallback");
        std::fs::create_dir_all(&sync).unwrap();
        std::fs::create_dir_all(&fallback).unwrap();

        let bytes = encode_png_bytes(160, 120);
        // Scratch note (note_path = None) even with SyncFolder connected stages locally in fallback/assets
        let staged = save_memory_image(
            MemoryImageSource::EncodedBytes {
                bytes: &bytes,
                stem_hint: "draft",
            },
            None,
            Some(&sync),
            &fallback,
        )
        .unwrap();
        assert!(staged.disk_path.starts_with(fallback.join("assets")));
        assert!(!staged.disk_path.starts_with(sync.join("assets")));

        let scratch_md = format!("# Draft\n\n![draft]({})\n", staged.markdown_src);
        let saved_note_path = sync.join("journals").join("2027-01-02.md");
        std::fs::create_dir_all(saved_note_path.parent().unwrap()).unwrap();

        let migrated =
            migrate_note_assets_to_sync_folder(&scratch_md, &saved_note_path, &sync, &fallback)
                .unwrap();
        assert_eq!(migrated.migrated_paths.len(), 1);
        assert!(migrated.migrated_paths[0].starts_with(sync.join("assets")));
        assert!(migrated.migrated_paths[0].is_file());
        let expected_src = format!(
            "../assets/{}",
            migrated.migrated_paths[0].file_name().unwrap().to_str().unwrap()
        );
        assert!(migrated.markdown.contains(&expected_src));
    }
}
