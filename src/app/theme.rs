use gpui::{Global, Hsla, rgb, rgba};

use crate::core::markdown::TokenKind;
use crate::storage::config_store::StoredConfig;

pub fn parse_hex_hsla(hex: &str) -> Option<Hsla> {
    let clean = hex.trim().trim_start_matches('#');
    let raw_rgba = match clean.len() {
        3 => {
            let mut bytes = clean.bytes();
            let r = hex_nibble(bytes.next()?)?;
            let g = hex_nibble(bytes.next()?)?;
            let b = hex_nibble(bytes.next()?)?;
            u32::from_be_bytes([(r << 4) | r, (g << 4) | g, (b << 4) | b, 0xff])
        }
        6 => {
            let val = u32::from_str_radix(clean, 16).ok()?;
            (val << 8) | 0xff
        }
        8 => u32::from_str_radix(clean, 16).ok()?,
        _ => return None,
    };
    Some(rgba(raw_rgba).into())
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

/// Syntax token color palette derived from `ui-guide.md`.
#[derive(Clone, Copy, Debug)]
pub struct SyntaxPalette {
    pub plain: Hsla,
    pub punctuation: Hsla,
    pub heading: Hsla,
    pub emphasis: Hsla,
    pub inline_code_fg: Hsla,
    pub inline_code_bg: Hsla,
    pub code_block: Hsla,
    pub blockquote: Hsla,
    pub list_marker: Hsla,
    pub link_label: Hsla,
    pub link_url: Hsla,
}

/// Complete Dark/Light UI & syntax theme injected as a GPUI global.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    pub is_dark: bool,
    pub bg_canvas: Hsla,
    pub bg_chrome: Hsla,
    pub bg_list_pane: Hsla,
    pub bg_card_selected: Hsla,
    pub bg_tab_active: Hsla,
    pub bg_tab_hover: Hsla,
    pub bg_active_line: Hsla,
    pub bg_code_block: Hsla,
    pub bg_selection: Hsla,
    pub bg_modal_backdrop: Hsla,
    pub border_hairline: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent_primary: Hsla,
    pub status_error: Hsla,
    pub syntax: SyntaxPalette,
}

impl Global for Theme {}

impl Theme {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg_canvas: rgb(0x18181b).into(),
            bg_chrome: rgb(0x1f1f24).into(),
            bg_list_pane: rgb(0x1b1b20).into(),
            bg_card_selected: rgb(0x27272e).into(),
            bg_tab_active: rgb(0x27272e).into(),
            bg_tab_hover: rgb(0x23232a).into(),
            bg_active_line: rgb(0x202027).into(),
            bg_code_block: rgb(0x1d1e24).into(),
            bg_selection: rgba(0x3b82f670).into(),
            bg_modal_backdrop: rgba(0x09090b99).into(),
            border_hairline: rgb(0x2b2b33).into(),
            text_primary: rgb(0xe4e4e7).into(),
            text_secondary: rgb(0xa1a1aa).into(),
            text_muted: rgb(0x52525b).into(),
            accent_primary: rgb(0x60a5fa).into(),
            status_error: rgb(0xf87171).into(),
            syntax: SyntaxPalette {
                plain: rgb(0xe4e4e7).into(),
                punctuation: rgb(0x52525b).into(),
                heading: rgb(0xc4b5fd).into(),
                emphasis: rgb(0xfcd34d).into(),
                inline_code_fg: rgb(0x5eead4).into(),
                inline_code_bg: rgb(0x232931).into(),
                code_block: rgb(0xd4d4d8).into(),
                blockquote: rgb(0x94a3b8).into(),
                list_marker: rgb(0x60a5fa).into(),
                link_label: rgb(0x60a5fa).into(),
                link_url: rgb(0x71717a).into(),
            },
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg_canvas: rgb(0xfafafa).into(),
            bg_chrome: rgb(0xf1f2f4).into(),
            bg_list_pane: rgb(0xf6f7f9).into(),
            bg_card_selected: rgb(0xffffff).into(),
            bg_tab_active: rgb(0xffffff).into(),
            bg_tab_hover: rgb(0xe9eaee).into(),
            bg_active_line: rgb(0xf0f4f8).into(),
            bg_code_block: rgb(0xf2f4f7).into(),
            bg_selection: rgba(0x2563eb48).into(),
            bg_modal_backdrop: rgba(0x18181b66).into(),
            border_hairline: rgb(0xe4e4e7).into(),
            text_primary: rgb(0x18181b).into(),
            text_secondary: rgb(0x52525b).into(),
            text_muted: rgb(0xa1a1aa).into(),
            accent_primary: rgb(0x2563eb).into(),
            status_error: rgb(0xdc2626).into(),
            syntax: SyntaxPalette {
                plain: rgb(0x18181b).into(),
                punctuation: rgb(0xa1a1aa).into(),
                heading: rgb(0x6d28d9).into(),
                emphasis: rgb(0xb45309).into(),
                inline_code_fg: rgb(0x0f766e).into(),
                inline_code_bg: rgb(0xe6f4f1).into(),
                code_block: rgb(0x27272a).into(),
                blockquote: rgb(0x475569).into(),
                list_marker: rgb(0x2563eb).into(),
                link_label: rgb(0x2563eb).into(),
                link_url: rgb(0x71717a).into(),
            },
        }
    }

    pub fn with_config(cfg: &StoredConfig) -> Self {
        let mut theme = if cfg.dark_mode {
            Self::dark()
        } else {
            Self::light()
        };
        if let Some(hex) = &cfg.editor_text_color
            && let Some(c) = parse_hex_hsla(hex)
        {
            theme.text_primary = c;
            theme.syntax.plain = c;
        }
        if let Some(hex) = &cfg.editor_accent_color
            && let Some(c) = parse_hex_hsla(hex)
        {
            theme.accent_primary = c;
        }
        theme
    }

    pub fn token_color(&self, kind: TokenKind) -> Hsla {
        match kind {
            TokenKind::Plain => self.syntax.plain,
            TokenKind::Punctuation => self.syntax.punctuation,
            TokenKind::Heading => self.syntax.heading,
            TokenKind::Emphasis | TokenKind::Strong => self.syntax.emphasis,
            TokenKind::InlineCode => self.syntax.inline_code_fg,
            TokenKind::CodeBlock => self.syntax.code_block,
            TokenKind::Blockquote => self.syntax.blockquote,
            TokenKind::ListMarker => self.syntax.list_marker,
            TokenKind::LinkLabel => self.syntax.link_label,
            TokenKind::LinkUrl => self.syntax.link_url,
        }
    }
}
