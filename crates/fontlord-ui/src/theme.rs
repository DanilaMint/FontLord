//! Палитра интерфейса: тёмная, светлая и системная темы.

use fontlord_core::document::ThemeKind;
use gpui::{Hsla, Rgba, hsla, rgb};

/// Цвета интерфейса.
#[derive(Clone, Copy, Debug)]
pub struct Theme {
    /// Фон главного окна.
    pub background: Hsla,
    /// Фон панелей и меню.
    pub surface: Hsla,
    /// Фон полосы инструментов и вкладок.
    pub elevated: Hsla,
    /// Цвет границ.
    pub border: Hsla,
    /// Основной текст.
    pub text: Hsla,
    /// Приглушённый текст (подписи горячих клавиш, подсказки).
    pub text_muted: Hsla,
    /// Акцентный цвет (выделение, активный инструмент).
    pub accent: Hsla,
    /// Фон холста рисования.
    pub canvas_background: Hsla,
    /// Цвет нарисованных контуров на холсте.
    pub canvas_foreground: Hsla,
    /// Фон элемента под курсором (наведение).
    pub hover: Hsla,
    /// Фон выбранного элемента (активная панель, выбранный пункт).
    pub selected: Hsla,
    /// Фон панелей дока.
    pub panel_background: Hsla,
}

impl Theme {
    /// Палитра для выбранного варианта темы.
    pub fn new(kind: ThemeKind) -> Self {
        match kind {
            ThemeKind::Dark => Self::dark(),
            ThemeKind::Light => Self::light(),
            ThemeKind::System => Self::system(),
        }
    }

    fn dark() -> Self {
        Self {
            background: color(0x1e1e20),
            surface: color(0x252528),
            elevated: color(0x2d2d31),
            border: color(0x3a3a40),
            text: color(0xe6e6e6),
            text_muted: color(0x9a9a9a),
            accent: color(0x4c8bf5),
            canvas_background: color(0x1a1a1c),
            canvas_foreground: color(0xe6e6e6),
            hover: color(0x38383e),
            selected: color(0x2b3a52),
            panel_background: color(0x212124),
        }
    }

    fn light() -> Self {
        Self {
            background: color(0xf2f2f4),
            surface: color(0xffffff),
            elevated: color(0xe9e9ec),
            border: color(0xd0d0d6),
            text: color(0x1c1c1e),
            text_muted: color(0x74747c),
            accent: color(0x2f6fdd),
            canvas_background: color(0xffffff),
            canvas_foreground: color(0x1a1a1a),
            hover: color(0xeef0f4),
            selected: color(0xd6e3fb),
            panel_background: color(0xffffff),
        }
    }

    /// Системная тема: пока используем светлую палитру как базовую.
    fn system() -> Self {
        Self::light()
    }
}

/// Цвет из hex-значения в формате 0xRRGGBB.
fn color(hex: u32) -> Hsla {
    rgb(hex).into()
}

/// Полупрозрачный чёрный — для разделителей и подложек.
pub fn overlay(alpha: f32) -> Hsla {
    hsla(0.0, 0.0, 0.0, alpha)
}

/// Цвет с прозрачностью 50% — подложки и тени.
pub fn translucent(color: Rgba, alpha: f32) -> Hsla {
    let mut value: Hsla = color.into();
    value.a = alpha;
    value
}

#[cfg(test)]
mod tests {
    use super::*;

    /// В тёмной теме холст тёмный, а контуры на нём светлые.
    #[test]
    fn dark_theme_keeps_canvas_dark() {
        let theme = Theme::new(ThemeKind::Dark);
        assert!(
            theme.canvas_background.l < 0.2,
            "фон холста в тёмной теме тёмный"
        );
        assert!(
            theme.canvas_foreground.l > 0.7,
            "контуры в тёмной теме светлые"
        );
    }

    /// В светлой теме холст остаётся светлым.
    #[test]
    fn light_theme_keeps_canvas_light() {
        let theme = Theme::new(ThemeKind::Light);
        assert!(
            theme.canvas_background.l > 0.8,
            "фон холста в светлой теме светлый"
        );
        assert!(
            theme.canvas_foreground.l < 0.2,
            "контуры в светлой теме тёмные"
        );
    }
}
