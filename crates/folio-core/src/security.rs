use std::num::NonZeroU32;

use aws_lc_rs::aead::{Aad, CHACHA20_POLY1305, LessSafeKey, Nonce, UnboundKey};
use aws_lc_rs::pbkdf2::{PBKDF2_HMAC_SHA256, derive as pbkdf2_derive, verify as pbkdf2_verify};
use aws_lc_rs::rand::fill as random_fill;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::metadata::{NoteMetadataPatch, apply_note_metadata_patch, split_note_metadata};
use crate::storage::config_store::AppLockConfig;
use crate::storage::error::StorageError;

pub const PIN_KDF_ITERATIONS: u32 = 120_000;
pub const NOTE_KDF_ITERATIONS: u32 = 600_000;
pub const LOCKED_MARKER: &str = "<!-- folio:locked -->";
const LOCKED_AAD: &[u8] = b"folio-locked-v1";

#[derive(Serialize, Deserialize)]
struct LockedPayloadEnvelope {
    v: u8,
    kdf: String,
    iter: u32,
    cipher: String,
    salt: String,
    nonce: String,
    ct: String,
}

#[inline]
fn quarter_round(state: &mut [u32; 16], a: usize, b: usize, c: usize, d: usize) {
    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(16);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(12);
    state[a] = state[a].wrapping_add(state[b]);
    state[d] ^= state[a];
    state[d] = state[d].rotate_left(8);
    state[c] = state[c].wrapping_add(state[d]);
    state[b] ^= state[c];
    state[b] = state[b].rotate_left(7);
}

/// RFC / draft-irtf-cfrg-xchacha §2.2 HChaCha20 subkey derivation from a 32-byte key + 16-byte prefix.
fn hchacha20(key: &[u8; 32], nonce16: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut s = [0u32; 16];
    s[0] = 0x6170_7865;
    s[1] = 0x3320_646e;
    s[2] = 0x7962_2d32;
    s[3] = 0x6b20_6574;
    for i in 0..8 {
        s[4 + i] = u32::from_le_bytes(key[i * 4..i * 4 + 4].try_into().unwrap());
    }
    for i in 0..4 {
        s[12 + i] = u32::from_le_bytes(nonce16[i * 4..i * 4 + 4].try_into().unwrap());
    }
    for _ in 0..10 {
        quarter_round(&mut s, 0, 4, 8, 12);
        quarter_round(&mut s, 1, 5, 9, 13);
        quarter_round(&mut s, 2, 6, 10, 14);
        quarter_round(&mut s, 3, 7, 11, 15);
        quarter_round(&mut s, 0, 5, 10, 15);
        quarter_round(&mut s, 1, 6, 11, 12);
        quarter_round(&mut s, 2, 7, 8, 13);
        quarter_round(&mut s, 3, 4, 9, 14);
    }
    let mut out = Zeroizing::new([0u8; 32]);
    for i in 0..4 {
        out[i * 4..i * 4 + 4].copy_from_slice(&s[i].to_le_bytes());
        out[(i + 4) * 4..(i + 4) * 4 + 4].copy_from_slice(&s[12 + i].to_le_bytes());
    }
    out
}

fn xchacha20_seal(
    key: &[u8; 32],
    nonce24: &[u8; 24],
    plaintext: &[u8],
) -> Result<Vec<u8>, StorageError> {
    let subkey = hchacha20(key, &nonce24[..16]);
    let mut sub_nonce = [0u8; 12];
    sub_nonce[4..12].copy_from_slice(&nonce24[16..24]);
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &*subkey)
        .map_err(|_| StorageError::Sync("failed to initialize cipher key".into()))?;
    let aead = LessSafeKey::new(unbound);
    let mut in_out = plaintext.to_vec();
    aead.seal_in_place_append_tag(
        Nonce::assume_unique_for_key(sub_nonce),
        Aad::from(LOCKED_AAD),
        &mut in_out,
    )
    .map_err(|_| StorageError::Sync("encryption failed".into()))?;
    Ok(in_out)
}

fn xchacha20_open(
    key: &[u8; 32],
    nonce24: &[u8; 24],
    ciphertext: &[u8],
) -> Result<Vec<u8>, StorageError> {
    let subkey = hchacha20(key, &nonce24[..16]);
    let mut sub_nonce = [0u8; 12];
    sub_nonce[4..12].copy_from_slice(&nonce24[16..24]);
    let unbound = UnboundKey::new(&CHACHA20_POLY1305, &*subkey)
        .map_err(|_| StorageError::Sync("failed to initialize cipher key".into()))?;
    let aead = LessSafeKey::new(unbound);
    let mut in_out = ciphertext.to_vec();
    let plain = aead
        .open_in_place(
            Nonce::assume_unique_for_key(sub_nonce),
            Aad::from(LOCKED_AAD),
            &mut in_out,
        )
        .map_err(|_| StorageError::Sync("Wrong passphrase or corrupted locked note".into()))?;
    Ok(plain.to_vec())
}

pub fn set_app_pin(config: &mut AppLockConfig, pin: &str) -> Result<(), StorageError> {
    let trimmed = pin.trim();
    if trimmed.len() < 4 {
        return Err(StorageError::Sync(
            "App Lock PIN must be at least 4 characters".into(),
        ));
    }
    let mut salt = [0u8; 16];
    random_fill(&mut salt).map_err(|_| StorageError::Sync("RNG failure".into()))?;
    let mut hash = Zeroizing::new([0u8; 32]);
    let iters = NonZeroU32::new(PIN_KDF_ITERATIONS).unwrap();
    pbkdf2_derive(PBKDF2_HMAC_SHA256, iters, &salt, trimmed.as_bytes(), &mut *hash);
    config.enabled = true;
    config.pin_salt_b64 = Some(B64.encode(salt));
    config.pin_hash_b64 = Some(B64.encode(*hash));
    Ok(())
}

pub fn verify_app_pin(config: &AppLockConfig, pin: &str) -> bool {
    if !config.enabled {
        return false;
    }
    let (Some(salt_b64), Some(hash_b64)) = (&config.pin_salt_b64, &config.pin_hash_b64) else {
        return false;
    };
    let (Ok(salt), Ok(hash)) = (B64.decode(salt_b64), B64.decode(hash_b64)) else {
        return false;
    };
    let iters = NonZeroU32::new(PIN_KDF_ITERATIONS).unwrap();
    pbkdf2_verify(PBKDF2_HMAC_SHA256, iters, &salt, pin.trim().as_bytes(), &hash).is_ok()
}

pub fn clear_app_pin(config: &mut AppLockConfig) {
    config.enabled = false;
    config.pin_hash_b64 = None;
    config.pin_salt_b64 = None;
}

pub fn is_note_locked(raw_markdown: &str) -> bool {
    let (meta, body) = split_note_metadata(raw_markdown);
    meta.locked || body.contains(LOCKED_MARKER)
}

fn extract_stub_heading(body: &str) -> Option<String> {
    body.lines()
        .map(str::trim)
        .find(|l| l.starts_with("# "))
        .map(ToOwned::to_owned)
}

pub fn lock_note_markdown(
    raw_markdown: &str,
    passphrase: &str,
) -> Result<String, StorageError> {
    if passphrase.trim().is_empty() {
        return Err(StorageError::Sync("Passphrase cannot be empty".into()));
    }
    if is_note_locked(raw_markdown) {
        return Err(StorageError::Sync("Note is already locked".into()));
    }
    let eol = if raw_markdown.contains("\r\n") { "\r\n" } else { "\n" };
    let (_, orig_body) = split_note_metadata(raw_markdown);
    let stub_heading = extract_stub_heading(orig_body);

    let mut salt = [0u8; 16];
    let mut nonce24 = [0u8; 24];
    random_fill(&mut salt).map_err(|_| StorageError::Sync("RNG failure".into()))?;
    random_fill(&mut nonce24).map_err(|_| StorageError::Sync("RNG failure".into()))?;

    let mut key = Zeroizing::new([0u8; 32]);
    let iters = NonZeroU32::new(NOTE_KDF_ITERATIONS).unwrap();
    pbkdf2_derive(
        PBKDF2_HMAC_SHA256,
        iters,
        &salt,
        passphrase.as_bytes(),
        &mut *key,
    );

    let ct = xchacha20_seal(&key, &nonce24, orig_body.as_bytes())?;
    let envelope = LockedPayloadEnvelope {
        v: 1,
        kdf: "pbkdf2-sha256".to_owned(),
        iter: NOTE_KDF_ITERATIONS,
        cipher: "xchacha20poly1305".to_owned(),
        salt: B64.encode(salt),
        nonce: B64.encode(nonce24),
        ct: B64.encode(ct),
    };
    let env_json = serde_json::to_string(&envelope)
        .map_err(|e| StorageError::Sync(format!("envelope encode error: {e}")))?;

    let mut body_stub = String::new();
    if let Some(h) = stub_heading {
        body_stub.push_str(&h);
        body_stub.push_str(eol);
        body_stub.push_str(eol);
    }
    body_stub.push_str(LOCKED_MARKER);
    body_stub.push_str(eol);
    body_stub.push_str("```folio-locked");
    body_stub.push_str(eol);
    body_stub.push_str(&env_json);
    body_stub.push_str(eol);
    body_stub.push_str("```");
    body_stub.push_str(eol);

    let with_locked_meta = apply_note_metadata_patch(
        raw_markdown,
        &NoteMetadataPatch {
            locked: Some(true),
            ..Default::default()
        },
    );
    let (meta_lines_end, _) = split_note_metadata(&with_locked_meta);
    let _ = meta_lines_end;
    // Recompose keeping the patched YAML frontmatter and replacing only body with stub
    let prefix_len = if let Some(after_open) = with_locked_meta.strip_prefix("---\n")
        .or_else(|| with_locked_meta.strip_prefix("---\r\n"))
    {
        let offset = with_locked_meta.len() - after_open.len();
        if let Some(close_rel) = after_open.find("\n---") {
            let after_close = &after_open[close_rel + 4..];
            let skip_nl = if after_close.starts_with("\r\n") {
                2
            } else if after_close.starts_with('\n') {
                1
            } else {
                0
            };
            offset + close_rel + 4 + skip_nl
        } else {
            0
        }
    } else {
        0
    };

    let mut out = String::with_capacity(prefix_len + body_stub.len());
    out.push_str(&with_locked_meta[..prefix_len]);
    out.push_str(&body_stub);
    Ok(out)
}

pub fn unlock_note_markdown(
    locked_markdown: &str,
    passphrase: &str,
) -> Result<String, StorageError> {
    if !is_note_locked(locked_markdown) {
        return Ok(locked_markdown.to_owned());
    }
    let (_, body) = split_note_metadata(locked_markdown);
    let marker_pos = body
        .find("```folio-locked")
        .ok_or_else(|| StorageError::Sync("Missing locked payload block".into()))?;
    let after_fence = &body[marker_pos + "```folio-locked".len()..];
    let after_nl = after_fence
        .strip_prefix("\r\n")
        .or_else(|| after_fence.strip_prefix('\n'))
        .ok_or_else(|| StorageError::Sync("Malformed locked block".into()))?;
    let close_pos = after_nl
        .find("```")
        .ok_or_else(|| StorageError::Sync("Unclosed locked payload block".into()))?;
    let json_str = after_nl[..close_pos].trim();
    let envelope: LockedPayloadEnvelope = serde_json::from_str(json_str)
        .map_err(|e| StorageError::Sync(format!("Invalid locked payload: {e}")))?;

    let salt = B64
        .decode(&envelope.salt)
        .map_err(|_| StorageError::Sync("Invalid salt".into()))?;
    let nonce_vec = B64
        .decode(&envelope.nonce)
        .map_err(|_| StorageError::Sync("Invalid nonce".into()))?;
    let nonce24: [u8; 24] = nonce_vec
        .try_into()
        .map_err(|_| StorageError::Sync("Invalid 24-byte XChaCha20 nonce".into()))?;
    let ct = B64
        .decode(&envelope.ct)
        .map_err(|_| StorageError::Sync("Invalid ciphertext".into()))?;
    let iters = NonZeroU32::new(envelope.iter.max(1)).unwrap();

    let mut key = Zeroizing::new([0u8; 32]);
    pbkdf2_derive(
        PBKDF2_HMAC_SHA256,
        iters,
        &salt,
        passphrase.as_bytes(),
        &mut *key,
    );
    let plain_bytes = xchacha20_open(&key, &nonce24, &ct)?;
    let plain_body = String::from_utf8(plain_bytes)
        .map_err(|_| StorageError::Sync("Decrypted payload is not valid UTF-8".into()))?;

    let unlocked_frontmatter = apply_note_metadata_patch(
        locked_markdown,
        &NoteMetadataPatch {
            locked: Some(false),
            ..Default::default()
        },
    );
    let prefix_len = if let Some(after_open) = unlocked_frontmatter
        .strip_prefix("---\n")
        .or_else(|| unlocked_frontmatter.strip_prefix("---\r\n"))
    {
        let offset = unlocked_frontmatter.len() - after_open.len();
        if let Some(close_rel) = after_open.find("\n---") {
            let after_close = &after_open[close_rel + 4..];
            let skip_nl = if after_close.starts_with("\r\n") {
                2
            } else if after_close.starts_with('\n') {
                1
            } else {
                0
            };
            offset + close_rel + 4 + skip_nl
        } else {
            0
        }
    } else {
        0
    };

    let mut out = String::with_capacity(prefix_len + plain_body.len());
    out.push_str(&unlocked_frontmatter[..prefix_len]);
    out.push_str(&plain_body);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::metadata::{NoteColor, split_note_metadata};

    #[test]
    fn sets_verifies_and_clears_salted_app_pin() {
        let mut cfg = AppLockConfig::default();
        assert!(!verify_app_pin(&cfg, "1234"));

        assert!(set_app_pin(&mut cfg, "12").is_err());
        set_app_pin(&mut cfg, "4829").unwrap();
        assert!(cfg.enabled);
        assert!(cfg.pin_hash_b64.is_some());
        assert!(cfg.pin_salt_b64.is_some());

        assert!(verify_app_pin(&cfg, "4829"));
        assert!(!verify_app_pin(&cfg, "0000"));

        clear_app_pin(&mut cfg);
        assert!(!cfg.enabled);
        assert!(!verify_app_pin(&cfg, "4829"));
    }

    #[test]
    fn locks_and_unlocks_note_preserving_frontmatter_and_rejecting_wrong_passphrase() {
        let plain = "---\ntags: [private, finance]\ncolor: purple\npinned: true\n---\n# Tax Notes\n\nSecret account #12345.\n\n<!-- folio:meta {\"v\":1,\"styles\":[{\"start\":13,\"end\":19,\"bold\":true}]} -->\n";
        let locked = lock_note_markdown(plain, "correct-horse-battery-staple").unwrap();

        assert!(is_note_locked(&locked));
        assert!(!locked.contains("Secret account #12345"));
        assert!(locked.contains("# Tax Notes"));
        assert!(locked.contains(LOCKED_MARKER));

        // Frontmatter metadata remains filterable while locked
        let (meta, _) = split_note_metadata(&locked);
        assert!(meta.locked);
        assert!(meta.pinned);
        assert_eq!(meta.color, Some(NoteColor::Purple));
        assert_eq!(meta.tags, vec!["private".to_owned(), "finance".to_owned()]);

        // Wrong passphrase cleanly errors
        assert!(unlock_note_markdown(&locked, "wrong-pass").is_err());

        // Right passphrase restores exact plaintext + folio:meta + unlocked frontmatter
        let unlocked = unlock_note_markdown(&locked, "correct-horse-battery-staple").unwrap();
        assert!(!is_note_locked(&unlocked));
        assert!(unlocked.contains("Secret account #12345."));
        assert!(unlocked.contains("<!-- folio:meta"));
        let (unlocked_meta, _) = split_note_metadata(&unlocked);
        assert!(!unlocked_meta.locked);
        assert!(unlocked_meta.pinned);
        assert_eq!(unlocked_meta.color, Some(NoteColor::Purple));

        // Verify WorkspaceIndex keeps title/tags filterable while redacting snippet & ciphertext
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("tax.md"), &locked).unwrap();
        let idx = crate::index::WorkspaceIndex::scan(dir.path(), &[]);
        let card = &idx.entries[0];
        assert!(card.locked);
        assert_eq!(card.title, "Tax Notes");
        assert_eq!(card.snippet, "🔒 Locked note");
        assert_eq!(card.word_count, 0);
        assert_eq!(card.tags, vec!["private".to_owned(), "finance".to_owned()]);
    }
}
