pub mod html;
pub mod vfont;
pub mod engine;

pub use engine::{GlyphSpan, LayoutConfig, PageLayout, ThoughtBadge, paginate, render_page_y8};
pub use html::{BlockKind, TextBlock, parse_weread_html};
pub use vfont::{GlyphBitmap, VFontAtlas, encode_vfont};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn html_parse_basic() {
        assert_eq!(parse_weread_html("<h1>章</h1><p>你好</p>").len(), 2);
    }

    #[test]
    fn vfont_encode_parse_roundtrip() {
        let data = encode_vfont(28, 22, 6, &[('A', 12, 16, 14, 1, 14, vec![0xff; 12 * 16])]);
        let atlas = VFontAtlas::parse(&data).unwrap();
        assert_eq!(atlas.glyph('A').width, 12);
    }

    #[test]
    fn paginate_and_hit_test() {
        let font = VFontAtlas::builtin_fallback(28);
        let b = TextBlock { kind: BlockKind::Paragraph, text: "你好，世界。".into(), char_start: 0, thought_count: 2 };
        let pages = paginate(&[b], &font, &LayoutConfig::default());
        let r = pages[0].glyphs[0].rect;
        assert!(pages[0].hit_test(r.x, r.y).is_some() && !pages[0].badges.is_empty());
    }

    #[test]
    fn render_page_draws_ink() {
        let font = VFontAtlas::builtin_fallback(28);
        let b = TextBlock { kind: BlockKind::Paragraph, text: "你好，世界。".into(), char_start: 0, thought_count: 2 };
        let pages = paginate(&[b], &font, &LayoutConfig::default());
        let mut buf = vec![255u8; (vmini_core::PANEL_WIDTH * vmini_core::PANEL_HEIGHT) as usize];
        render_page_y8(&pages[0], &font, &[], &mut buf);
        assert!(buf.iter().any(|&p| p != 255));
    }
}
