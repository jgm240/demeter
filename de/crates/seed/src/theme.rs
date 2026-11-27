//! The shared look: light and dark palettes that follow the user's accent colour.
use crate::canvas::Color;
use crate::settings;

/// Pure white, for text and glyphs on coloured fills.
pub const WHITE: Color = Color::rgb(255, 255, 255);
const BLACK: Color = Color::rgb(0, 0, 0);

pub fn dark() -> bool {
    settings::dark()
}
pub fn accent() -> Color {
    settings::accent()
}
/// The accent, adjusted so it reads well as text or a stroke on the window background.
pub fn accent_dark() -> Color {
    if dark() { accent().lerp(WHITE, 0.25) } else { accent().lerp(BLACK, 0.35) }
}
/// A faint accent wash for selections and chips.
pub fn accent_soft() -> Color {
    bg().lerp(accent(), if dark() { 0.30 } else { 0.24 })
}
/// Text or glyph colour that is readable on a solid accent fill.
pub fn on_accent() -> Color {
    if accent().luma() > 0.62 { Color::rgb(28, 32, 28) } else { WHITE }
}
/// Window background.
pub fn bg() -> Color {
    if dark() { Color::rgb(17, 22, 36) } else { Color::rgb(245, 247, 245) }
}
/// Cards and lists, one step above the background.
pub fn surface() -> Color {
    if dark() { Color::rgb(27, 34, 54) } else { WHITE }
}
/// Toolbars and headers.
pub fn panel() -> Color {
    if dark() { Color::rgb(23, 29, 47) } else { Color::rgb(236, 240, 236) }
}
pub fn border() -> Color {
    if dark() { Color::rgb(43, 54, 84) } else { Color::rgb(217, 224, 218) }
}
pub fn text() -> Color {
    if dark() { Color::rgb(232, 237, 250) } else { Color::rgb(28, 36, 30) }
}
pub fn text_dim() -> Color {
    if dark() { Color::rgb(139, 150, 180) } else { Color::rgb(108, 120, 111) }
}
pub fn select() -> Color {
    accent_soft()
}
/// Alias kept for older drawing code.
pub fn window_bg() -> Color {
    bg()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palettes_follow_mode_and_accent() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        let light = (bg(), text(), surface());
        settings::set_dark(true);
        let dk = (bg(), text(), surface());
        assert_ne!(light, dk);
        assert!(dk.0.luma() < 0.2 && dk.1.luma() > 0.6, "dark mode: dark background, light text");
        assert!(light.0.luma() > 0.8 && light.1.luma() < 0.3);
        settings::set_accent(Color::rgb(255, 214, 10)); // yellow
        assert_eq!(on_accent(), Color::rgb(28, 32, 28), "dark text on a light accent");
        settings::set_accent(Color::rgb(30, 60, 200));
        assert_eq!(on_accent(), WHITE, "white text on a dark accent");
        assert_ne!(accent_soft(), bg());
        settings::reset_for_tests();
    }

    #[test]
    fn accent_text_stays_legible_on_the_background() {
        let _g = settings::TEST_GUARD.lock().unwrap_or_else(|e| e.into_inner());
        settings::reset_for_tests();
        for dark_mode in [false, true] {
            settings::set_dark(dark_mode);
            for c in [Color::rgb(76, 175, 80), Color::rgb(255, 214, 10), Color::rgb(0, 122, 255), Color::rgb(255, 55, 95)] {
                settings::set_accent(c);
                let contrast = (accent_dark().luma() - bg().luma()).abs();
                assert!(contrast > 0.18, "dark={} accent={:?} contrast {}", dark_mode, c, contrast);
            }
        }
        settings::reset_for_tests();
    }
}
