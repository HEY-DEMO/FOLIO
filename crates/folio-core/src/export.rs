use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use flate2::Compression;
use flate2::write::DeflateEncoder;
use pulldown_cmark::{Options, Parser, html};
use serde::{Deserialize, Serialize};

use crate::core::markdown::{DocBlock, parse_rich_blocks, split_folio_meta};
use crate::index::WorkspaceIndex;
use crate::metadata::split_note_metadata;
use crate::storage::assets::{is_supported_image_path, resolve_markdown_asset_path};
use crate::storage::error::StorageError;
use crate::storage::platform::canonical_path_key;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExportFormat {
    Markdown,
    Html,
    Zip,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportStats {
    pub notes_exported: usize,
    pub assets_bundled: usize,
    pub bytes_written: usize,
}

pub fn export_note_markdown(raw: &str) -> String {
    let (body, _meta) = split_folio_meta(raw);
    let trimmed = body.trim_end();
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}\n")
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

pub fn export_note_html(raw: &str, title: &str) -> String {
    let (meta, body_no_fm) = split_note_metadata(raw);
    let (clean_body, _) = split_folio_meta(body_no_fm);
    let mut opts = Options::empty();
    opts.insert(Options::ENABLE_TABLES);
    opts.insert(Options::ENABLE_TASKLISTS);
    opts.insert(Options::ENABLE_STRIKETHROUGH);

    let parser = Parser::new_ext(clean_body, opts);
    let mut body_html = String::new();
    html::push_html(&mut body_html, parser);

    let mut chips = Vec::new();
    if let Some(m) = meta.mood {
        chips.push(format!("Mood: {m}/5"));
    }
    if let Some(w) = &meta.weather {
        chips.push(format!("Weather: {}", escape_html(w)));
    }
    if let Some(l) = &meta.location {
        chips.push(format!("Location: {}", escape_html(l)));
    }
    for tag in &meta.tags {
        chips.push(format!("#{}", escape_html(tag)));
    }
    let meta_bar = if chips.is_empty() {
        String::new()
    } else {
        format!(
            "<div class=\"meta\">{}</div>",
            chips
                .into_iter()
                .map(|c| format!("<span class=\"chip\">{c}</span>"))
                .collect::<Vec<_>>()
                .join("")
        )
    };

    format!(
        "<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">\n<title>{title}</title>\n<style>body{{font-family:system-ui,-apple-system,sans-serif;max-width:780px;margin:2rem auto;padding:0 1.2rem;line-height:1.6;color:#111827;background:#ffffff}}pre{{background:#f3f4f6;padding:12px;border-radius:8px;overflow:auto}}code{{font-family:ui-monospace,monospace;font-size:.9em}}blockquote{{border-left:4px solid #3b82f6;margin:1rem 0;padding:.4rem 1rem;background:#eff6ff;border-radius:0 8px 8px 0}}table{{border-collapse:collapse;width:100%;margin:1rem 0}}th,td{{border:1px solid #d1d5db;padding:6px 10px;text-align:left}}th{{background:#f9fafb}}.meta{{display:flex;flex-wrap:wrap;gap:6px;margin-bottom:1rem}}.chip{{background:#e5e7eb;border-radius:999px;padding:2px 10px;font-size:12px}}img{{max-width:100%;border-radius:8px}}</style>\n</head>\n<body>\n{meta_bar}\n{body_html}\n</body>\n</html>\n",
        title = escape_html(title),
        meta_bar = meta_bar,
        body_html = body_html
    )
}

pub fn build_zip_archive(entries: &[(&str, &[u8])]) -> Result<Vec<u8>, StorageError> {
    struct CdRecord {
        name_bytes: Vec<u8>,
        method: u16,
        crc: u32,
        comp_len: u32,
        uncomp_len: u32,
        local_offset: u32,
    }

    let mut buf: Vec<u8> = Vec::new();
    let mut records: Vec<CdRecord> = Vec::with_capacity(entries.len());

    for &(raw_name, data) in entries {
        let norm_name = raw_name.trim_start_matches('/').replace('\\', "/");
        let name_bytes = norm_name.into_bytes();
        let uncomp_len = data.len() as u32;
        let crc = crc32fast::hash(data);

        let mut encoder = DeflateEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(data)?;
        let deflated = encoder.finish()?;

        let (method, payload): (u16, Vec<u8>) = if deflated.len() < data.len() {
            (8, deflated)
        } else {
            (0, data.to_vec())
        };
        let comp_len = payload.len() as u32;
        let local_offset = buf.len() as u32;

        // Local file header (30 bytes + name)
        buf.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
        buf.extend_from_slice(&20u16.to_le_bytes()); // version needed
        buf.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 filename flag
        buf.extend_from_slice(&method.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // mod time
        buf.extend_from_slice(&0u16.to_le_bytes()); // mod date
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&comp_len.to_le_bytes());
        buf.extend_from_slice(&uncomp_len.to_le_bytes());
        buf.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // extra len
        buf.extend_from_slice(&name_bytes);
        buf.extend_from_slice(&payload);

        records.push(CdRecord {
            name_bytes,
            method,
            crc,
            comp_len,
            uncomp_len,
            local_offset,
        });
    }

    let cd_offset = buf.len() as u32;
    for rec in &records {
        buf.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
        buf.extend_from_slice(&20u16.to_le_bytes()); // version made by
        buf.extend_from_slice(&20u16.to_le_bytes()); // version needed
        buf.extend_from_slice(&0x0800u16.to_le_bytes()); // UTF-8 flag
        buf.extend_from_slice(&rec.method.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        buf.extend_from_slice(&rec.crc.to_le_bytes());
        buf.extend_from_slice(&rec.comp_len.to_le_bytes());
        buf.extend_from_slice(&rec.uncomp_len.to_le_bytes());
        buf.extend_from_slice(&(rec.name_bytes.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // extra len
        buf.extend_from_slice(&0u16.to_le_bytes()); // comment len
        buf.extend_from_slice(&0u16.to_le_bytes()); // disk number start
        buf.extend_from_slice(&0u16.to_le_bytes()); // internal file attrs
        buf.extend_from_slice(&0u32.to_le_bytes()); // external file attrs
        buf.extend_from_slice(&rec.local_offset.to_le_bytes());
        buf.extend_from_slice(&rec.name_bytes);
    }
    let cd_size = (buf.len() as u32).saturating_sub(cd_offset);

    // End of central directory (22 bytes)
    let count = records.len() as u16;
    buf.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());
    buf.extend_from_slice(&count.to_le_bytes());
    buf.extend_from_slice(&cd_size.to_le_bytes());
    buf.extend_from_slice(&cd_offset.to_le_bytes());
    buf.extend_from_slice(&0u16.to_le_bytes());

    Ok(buf)
}

fn rel_in_sync(path: &Path, sync_folder: &Path) -> String {
    let cp = canonical_path_key(path);
    let cb = canonical_path_key(sync_folder);
    cp.strip_prefix(&cb)
        .map(|r| r.to_string_lossy().replace('\\', "/"))
        .unwrap_or_else(|_| {
            path.file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("note.md")
                .to_owned()
        })
}

pub fn export_notes_zip(
    sync_folder: &Path,
    note_paths: Option<&[PathBuf]>,
    include_assets: bool,
) -> Result<(Vec<u8>, ExportStats), StorageError> {
    let selected_paths: Vec<PathBuf> = match note_paths {
        Some(paths) => paths.to_vec(),
        None => WorkspaceIndex::scan(sync_folder, &[])
            .entries
            .into_iter()
            .map(|e| e.path)
            .collect(),
    };

    let mut files: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut notes_exported = 0usize;
    let mut asset_paths: Vec<PathBuf> = Vec::new();

    for np in &selected_paths {
        if !np.is_file() {
            continue;
        }
        let raw = std::fs::read_to_string(np).map_err(|e| StorageError::from_io(np, e))?;
        let rel = rel_in_sync(np, sync_folder);
        files.insert(rel, export_note_markdown(&raw).into_bytes());
        notes_exported += 1;

        if include_assets {
            let (_fm, body) = split_note_metadata(&raw);
            for block in parse_rich_blocks(body) {
                if let DocBlock::Image { src, .. } = block
                    && let Some(resolved) =
                        resolve_markdown_asset_path(&src, Some(np), Some(sync_folder), sync_folder)
                {
                    asset_paths.push(resolved);
                }
            }
        }
    }

    if include_assets && note_paths.is_none() {
        let assets_dir = sync_folder.join("assets");
        if let Ok(entries) = std::fs::read_dir(&assets_dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && is_supported_image_path(&p) {
                    asset_paths.push(p);
                }
            }
        }
    }

    let mut assets_bundled = 0usize;
    for ap in asset_paths {
        if !ap.is_file() {
            continue;
        }
        let rel = rel_in_sync(&ap, sync_folder);
        if let std::collections::btree_map::Entry::Vacant(e) = files.entry(rel)
            && let Ok(bytes) = std::fs::read(&ap)
        {
            e.insert(bytes);
            assets_bundled += 1;
        }
    }

    let refs: Vec<(&str, &[u8])> = files.iter().map(|(k, v)| (k.as_str(), v.as_slice())).collect();
    let zip_bytes = build_zip_archive(&refs)?;
    let stats = ExportStats {
        notes_exported,
        assets_bundled,
        bytes_written: zip_bytes.len(),
    };
    Ok((zip_bytes, stats))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::DeflateDecoder;
    use std::io::Read;
    use tempfile::tempdir;

    fn parse_zip_filenames_and_verify_crc(zip_bytes: &[u8]) -> Vec<(String, Vec<u8>)> {
        let mut out = Vec::new();
        let mut pos = 0usize;
        while pos + 4 <= zip_bytes.len() {
            let sig = u32::from_le_bytes(zip_bytes[pos..pos + 4].try_into().unwrap());
            if sig != 0x0403_4b50 {
                break;
            }
            let method = u16::from_le_bytes(zip_bytes[pos + 8..pos + 10].try_into().unwrap());
            let crc = u32::from_le_bytes(zip_bytes[pos + 14..pos + 18].try_into().unwrap());
            let comp_sz = u32::from_le_bytes(zip_bytes[pos + 18..pos + 22].try_into().unwrap()) as usize;
            let name_len = u16::from_le_bytes(zip_bytes[pos + 26..pos + 28].try_into().unwrap()) as usize;
            let extra_len = u16::from_le_bytes(zip_bytes[pos + 28..pos + 30].try_into().unwrap()) as usize;
            let name_start = pos + 30;
            let data_start = name_start + name_len + extra_len;
            let data_end = data_start + comp_sz;
            let name = String::from_utf8(zip_bytes[name_start..name_start + name_len].to_vec()).unwrap();
            let comp_data = &zip_bytes[data_start..data_end];
            let decompressed = match method {
                0 => comp_data.to_vec(),
                8 => {
                    let mut d = DeflateDecoder::new(comp_data);
                    let mut buf = Vec::new();
                    d.read_to_end(&mut buf).unwrap();
                    buf
                }
                other => panic!("unsupported zip method {other}"),
            };
            assert_eq!(crc32fast::hash(&decompressed), crc, "CRC mismatch for {name}");
            out.push((name, decompressed));
            pos = data_end;
        }
        out
    }

    #[test]
    fn exports_markdown_html_and_valid_zip_with_bundled_assets() {
        let dir = tempdir().unwrap();
        let sync = dir.path();
        std::fs::create_dir_all(sync.join("journals")).unwrap();
        std::fs::create_dir_all(sync.join("assets")).unwrap();

        let png_bytes = vec![137u8, 80, 78, 71, 13, 10, 26, 10, 0, 1, 2, 3];
        std::fs::write(sync.join("assets/pic.png"), &png_bytes).unwrap();
        let note_path = sync.join("journals/2027-01-01.md");
        let raw = "\
---
mood: 5
---
# Jan 1

- [x] Done task
- [ ] Open task

| Item | State |
| :--- | :--- |
| Export | Ready |

![Memory](../assets/pic.png)

<!-- folio:meta {\"v\":1} -->
";
        std::fs::write(&note_path, raw).unwrap();

        let clean_md = export_note_markdown(raw);
        assert!(!clean_md.contains("<!-- folio:meta"));
        assert!(clean_md.contains("- [x] Done task"));

        let html = export_note_html(raw, "Jan 1");
        assert!(html.contains("<html"));
        assert!(html.contains("<table>"));
        assert!(html.contains("type=\"checkbox\""));
        assert!(html.contains("Done task"));

        let (zip_bytes, stats) = export_notes_zip(sync, Some(std::slice::from_ref(&note_path)), true).unwrap();
        assert_eq!(stats.notes_exported, 1);
        assert_eq!(stats.assets_bundled, 1);
        assert!(stats.bytes_written > 0);
        // Verify PKZIP EOCD signature exists at tail
        assert!(zip_bytes.windows(4).any(|w| w == [0x50, 0x4b, 0x05, 0x06]));

        let unpacked = parse_zip_filenames_and_verify_crc(&zip_bytes);
        assert!(unpacked.iter().any(|(n, _)| n == "journals/2027-01-01.md"));
        assert!(unpacked.iter().any(|(n, b)| n == "assets/pic.png" && b == &png_bytes));
    }
}
