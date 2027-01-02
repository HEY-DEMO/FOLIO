use gpui::{Global, Hsla, rgb, rgba};

use crate::app::metadata::NoteColor;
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
    pub bg_card: Hsla,
    pub bg_card_selected: Hsla,
    pub bg_elevated: Hsla,
    pub bg_tab_active: Hsla,
    pub bg_tab_hover: Hsla,
    pub bg_active_line: Hsla,
    pub bg_code_block: Hsla,
    pub bg_selection: Hsla,
    pub bg_modal_backdrop: Hsla,
    pub border_hairline: Hsla,
    pub border_subtle: Hsla,
    pub text_primary: Hsla,
    pub text_secondary: Hsla,
    pub text_muted: Hsla,
    pub accent_primary: Hsla,
    pub accent_soft: Hsla,
    pub accent_on_primary: Hsla,
    pub status_success: Hsla,
    pub status_warning: Hsla,
    pub status_error: Hsla,
    pub diff_added_bg: Hsla,
    pub diff_removed_bg: Hsla,
    pub syntax: SyntaxPalette,
}

impl Global for Theme {}

impl Theme {
    pub fn dark() -> Self {
        Self {
            is_dark: true,
            bg_canvas: rgb(0x131418).into(),
            bg_chrome: rgb(0x191b20).into(),
            bg_list_pane: rgb(0x16171c).into(),
            bg_card: rgb(0x1d1f26).into(),
            bg_card_selected: rgb(0x252834).into(),
            bg_elevated: rgb(0x22252e).into(),
            bg_tab_active: rgb(0x252834).into(),
            bg_tab_hover: rgb(0x232630).into(),
            bg_active_line: rgb(0x1b1d24).into(),
            bg_code_block: rgb(0x181a21).into(),
            bg_selection: rgba(0x3b82f64d).into(),
            bg_modal_backdrop: rgba(0x090a0ea8).into(),
            border_hairline: rgb(0x292c36).into(),
            border_subtle: rgb(0x22252e).into(),
            text_primary: rgb(0xeceef4).into(),
            text_secondary: rgb(0x9ca2b2).into(),
            text_muted: rgb(0x636978).into(),
            accent_primary: rgb(0x5b9df9).into(),
            accent_soft: rgba(0x5b9df924).into(),
            accent_on_primary: rgb(0x0b1324).into(),
            status_success: rgb(0x34d399).into(),
            status_warning: rgb(0xfbbf24).into(),
            status_error: rgb(0xf87171).into(),
            diff_added_bg: rgba(0x10b98126).into(),
            diff_removed_bg: rgba(0xef444426).into(),
            syntax: SyntaxPalette {
                plain: rgb(0xeceef4).into(),
                punctuation: rgb(0x5e6474).into(),
                heading: rgb(0xc4b5fd).into(),
                emphasis: rgb(0xfcd34d).into(),
                inline_code_fg: rgb(0x5eead4).into(),
                inline_code_bg: rgb(0x202731).into(),
                code_block: rgb(0xd4d4d8).into(),
                blockquote: rgb(0x94a3b8).into(),
                list_marker: rgb(0x5b9df9).into(),
                link_label: rgb(0x60a5fa).into(),
                link_url: rgb(0x727888).into(),
            },
        }
    }

    pub fn light() -> Self {
        Self {
            is_dark: false,
            bg_canvas: rgb(0xfaf9f6).into(),
            bg_chrome: rgb(0xf2f1ed).into(),
            bg_list_pane: rgb(0xf6f5f1).into(),
            bg_card: rgb(0xffffff).into(),
            bg_card_selected: rgb(0xffffff).into(),
            bg_elevated: rgb(0xffffff).into(),
            bg_tab_active: rgb(0xffffff).into(),
            bg_tab_hover: rgb(0xeae8e2).into(),
            bg_active_line: rgb(0xf2f4f8).into(),
            bg_code_block: rgb(0xf1efea).into(),
            bg_selection: rgba(0x2563eb33).into(),
            bg_modal_backdrop: rgba(0x14151a66).into(),
            border_hairline: rgb(0xe5e3dc).into(),
            border_subtle: rgb(0xeeece6).into(),
            text_primary: rgb(0x18191d).into(),
            text_secondary: rgb(0x5b606e).into(),
            text_muted: rgb(0x9297a4).into(),
            accent_primary: rgb(0x2563eb).into(),
            accent_soft: rgba(0x2563eb1a).into(),
            accent_on_primary: rgb(0xffffff).into(),
            status_success: rgb(0x059669).into(),
            status_warning: rgb(0xd97706).into(),
            status_error: rgb(0xdc2626).into(),
            diff_added_bg: rgba(0x0596691f).into(),
            diff_removed_bg: rgba(0xdc26261f).into(),
            syntax: SyntaxPalette {
                plain: rgb(0x18191d).into(),
                punctuation: rgb(0x9aa0ae).into(),
                heading: rgb(0x6d28d9).into(),
                emphasis: rgb(0xb45309).into(),
                inline_code_fg: rgb(0x0f766e).into(),
                inline_code_bg: rgb(0xe6f3f0).into(),
                code_block: rgb(0x27272a).into(),
                blockquote: rgb(0x475569).into(),
                list_marker: rgb(0x2563eb).into(),
                link_label: rgb(0x2563eb).into(),
                link_url: rgb(0x787e8c).into(),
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

    pub fn mood_tint(&self, level: u8) -> Hsla {
        match (level, self.is_dark) {
            (1, true) => rgba(0xef444426).into(),
            (1, false) => rgb(0xfee2e2).into(),
            (2, true) => rgba(0xf9731626).into(),
            (2, false) => rgb(0xffedd5).into(),
            (3, true) => rgba(0xeab30826).into(),
            (3, false) => rgb(0xfef3c7).into(),
            (4, true) => rgba(0x22c55e26).into(),
            (4, false) => rgb(0xdcfce7).into(),
            (5, true) => rgba(0x3b82f626).into(),
            (5, false) => rgb(0xdbeafe).into(),
            _ => self.accent_soft,
        }
    }

    pub fn color_label_tint(&self, color: NoteColor) -> Hsla {
        match (color, self.is_dark) {
            (NoteColor::Red, true) => rgba(0xf8717122).into(),
            (NoteColor::Red, false) => rgb(0xfee2e2).into(),
            (NoteColor::Orange, true) => rgba(0xfb923c22).into(),
            (NoteColor::Orange, false) => rgb(0xffedd5).into(),
            (NoteColor::Yellow, true) => rgba(0xfacc1522).into(),
            (NoteColor::Yellow, false) => rgb(0xfef9c3).into(),
            (NoteColor::Green, true) => rgba(0x4ade8022).into(),
            (NoteColor::Green, false) => rgb(0xdcfce7).into(),
            (NoteColor::Blue, true) => rgba(0x60a5fa22).into(),
            (NoteColor::Blue, false) => rgb(0xdbeafe).into(),
            (NoteColor::Purple, true) => rgba(0xc084fc22).into(),
            (NoteColor::Purple, false) => rgb(0xf3e8ff).into(),
            (NoteColor::Pink, true) => rgba(0xf472b622).into(),
            (NoteColor::Pink, false) => rgb(0xfce7f3).into(),
            (NoteColor::Gray, true) => rgba(0x94a3b822).into(),
            (NoteColor::Gray, false) => rgb(0xf1f5f9).into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dark_and_light_themes_expose_tonal_studio_and_semantic_tokens() {
        let dark = Theme::dark();
        assert_eq!(dark.bg_canvas, rgb(0x131418).into());
        assert_eq!(dark.bg_chrome, rgb(0x191b20).into());
        assert_eq!(dark.bg_list_pane, rgb(0x16171c).into());
        assert_eq!(dark.bg_card, rgb(0x1d1f26).into());
        assert_eq!(dark.bg_elevated, rgb(0x22252e).into());
        assert_eq!(dark.accent_primary, rgb(0x5b9df9).into());
        assert_eq!(dark.status_success, rgb(0x34d399).into());
        assert_eq!(dark.status_warning, rgb(0xfbbf24).into());

        let light = Theme::light();
        assert_eq!(light.bg_canvas, rgb(0xfaf9f6).into());
        assert_eq!(light.bg_chrome, rgb(0xf2f1ed).into());
        assert_eq!(light.bg_list_pane, rgb(0xf6f5f1).into());
        assert_eq!(light.bg_card, rgb(0xffffff).into());
        assert_eq!(light.accent_primary, rgb(0x2563eb).into());
        assert_ne!(dark.mood_tint(5), light.mood_tint(1));
    }
}
