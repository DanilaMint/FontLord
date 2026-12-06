//! Панель выбора глифа: поиск по символу, коду Unicode и названию блока.
//!
//! Список блоков Unicode — статическая таблица: полный перечень блоков не
//! помещается в панель, поэтому здесь только набор распространённых диапазонов.

use gpui::{
    div, px, App, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window,
};

use crate::panels::{t, text_field, FieldSetter, FieldSpec};
use crate::state::AppState;
use crate::theme::Theme;

/// Блок Unicode: диапазон кодов и название.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnicodeBlock {
    /// Название блока (английское, служит и для поиска).
    pub name: &'static str,
    /// Первый код блока включительно.
    pub start: u32,
    /// Последний код блока включительно.
    pub end: u32,
}

impl UnicodeBlock {
    /// Первый печатный символ блока.
    pub fn first_char(&self) -> Option<char> {
        block_symbols(self).first().copied()
    }
}

/// Таблица блоков Unicode, доступных в панели выбора глифа.
#[rustfmt::skip]
pub const UNICODE_BLOCKS: &[UnicodeBlock] = &[
    UnicodeBlock { name: "Basic Latin", start: 0x0000, end: 0x007F },
    UnicodeBlock { name: "Latin-1 Supplement", start: 0x0080, end: 0x00FF },
    UnicodeBlock { name: "Latin Extended-A", start: 0x0100, end: 0x017F },
    UnicodeBlock { name: "Latin Extended-B", start: 0x0180, end: 0x024F },
    UnicodeBlock { name: "IPA Extensions", start: 0x0250, end: 0x02AF },
    UnicodeBlock { name: "Greek and Coptic", start: 0x0370, end: 0x03FF },
    UnicodeBlock { name: "Cyrillic", start: 0x0400, end: 0x04FF },
    UnicodeBlock { name: "Cyrillic Supplement", start: 0x0500, end: 0x052F },
    UnicodeBlock { name: "Armenian", start: 0x0530, end: 0x058F },
    UnicodeBlock { name: "Hebrew", start: 0x0590, end: 0x05FF },
    UnicodeBlock { name: "Arabic", start: 0x0600, end: 0x06FF },
    UnicodeBlock { name: "Devanagari", start: 0x0900, end: 0x097F },
    UnicodeBlock { name: "Thai", start: 0x0E00, end: 0x0E7F },
    UnicodeBlock { name: "Georgian", start: 0x10A0, end: 0x10FF },
    UnicodeBlock { name: "Latin Extended Additional", start: 0x1E00, end: 0x1EFF },
    UnicodeBlock { name: "Greek Extended", start: 0x1F00, end: 0x1FFF },
    UnicodeBlock { name: "General Punctuation", start: 0x2000, end: 0x206F },
    UnicodeBlock { name: "Superscripts and Subscripts", start: 0x2070, end: 0x209F },
    UnicodeBlock { name: "Currency Symbols", start: 0x20A0, end: 0x20CF },
    UnicodeBlock { name: "Letterlike Symbols", start: 0x2100, end: 0x214F },
    UnicodeBlock { name: "Number Forms", start: 0x2150, end: 0x218F },
    UnicodeBlock { name: "Arrows", start: 0x2190, end: 0x21FF },
    UnicodeBlock { name: "Mathematical Operators", start: 0x2200, end: 0x22FF },
    UnicodeBlock { name: "Box Drawing", start: 0x2500, end: 0x257F },
    UnicodeBlock { name: "Geometric Shapes", start: 0x25A0, end: 0x25FF },
    UnicodeBlock { name: "Miscellaneous Symbols", start: 0x2600, end: 0x26FF },
    UnicodeBlock { name: "Dingbats", start: 0x2700, end: 0x27BF },
    UnicodeBlock { name: "Braille Patterns", start: 0x2800, end: 0x28FF },
    UnicodeBlock { name: "CJK Symbols and Punctuation", start: 0x3000, end: 0x303F },
    UnicodeBlock { name: "Hiragana", start: 0x3040, end: 0x309F },
    UnicodeBlock { name: "Katakana", start: 0x30A0, end: 0x30FF },
    UnicodeBlock { name: "CJK Unified Ideographs", start: 0x4E00, end: 0x9FFF },
    UnicodeBlock { name: "Hangul Syllables", start: 0xAC00, end: 0xD7AF },
    UnicodeBlock { name: "Arabic Presentation Forms-A", start: 0xFB50, end: 0xFDFF },
    UnicodeBlock { name: "Hebrew Presentation Forms", start: 0xFB1D, end: 0xFB4F },
    UnicodeBlock { name: "Emoji", start: 0x1F300, end: 0x1F5FF },
];

/// Число символов блока, показываемых в сетке выбора.
const BLOCK_PAGE: usize = 128;

/// Число печатных символов блока (без управляющих).
fn block_symbols(block: &UnicodeBlock) -> Vec<char> {
    let mut result = Vec::new();
    for code in block.start..=block.end {
        let Some(character) = char::from_u32(code) else {
            continue;
        };
        if character.is_control() {
            continue;
        }
        result.push(character);
        if result.len() >= BLOCK_PAGE {
            break;
        }
    }
    result
}

/// Блок по названию (поиск без учёта регистра).
pub fn find_block(query: &str) -> Option<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return None;
    }
    UNICODE_BLOCKS
        .iter()
        .position(|block| block.name.to_lowercase().contains(&query))
}

/// Код Unicode из строки вида `0041`, `U+0041` или `0x41`.
fn parse_code(query: &str) -> Option<u32> {
    let text = query.trim();
    let text = text
        .strip_prefix("U+")
        .or_else(|| text.strip_prefix("u+"))
        .unwrap_or(text);
    let text = text
        .strip_prefix("0x")
        .or_else(|| text.strip_prefix("0X"))
        .unwrap_or(text);
    if text.is_empty() || text.len() > 6 || !text.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(text, 16).ok()
}

/// Символ по строке поиска: сам символ, код Unicode или название блока.
pub fn search_symbol(query: &str) -> Option<char> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut chars = trimmed.chars();
    if let (Some(single), None) = (chars.next(), chars.next()) {
        return Some(single);
    }
    if let Some(code) = parse_code(trimmed) {
        return char::from_u32(code);
    }
    find_block(trimmed).and_then(|index| UNICODE_BLOCKS[index].first_char())
}

/// Отрисовка панели выбора глифа.
pub fn render(state: &Entity<AppState>, _window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = Theme::new(state.read(cx).theme);
    let language = state.read(cx).language;
    let search = state.read(cx).glyph_search.clone();
    let blocks_open = state.read(cx).glyph_blocks_open;
    let block_index = state
        .read(cx)
        .glyph_block
        .min(UNICODE_BLOCKS.len().saturating_sub(1));

    let search_placeholder = t(language, "glyph-search-placeholder");
    let focus = state.update(cx, |state, cx| {
        state
            .glyph_search_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    });

    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_2()
        .w_full()
        .child(text_field(
            state,
            FieldSpec {
                selector: "glyph-search",
                value: search.clone(),
                placeholder: search_placeholder,
                focus,
                getter: Box::new(|state: &AppState| state.glyph_search.clone()),
                setter: Box::new(|state: &mut AppState, value: String| {
                    state.glyph_search = value;
                }) as FieldSetter,
            },
            theme,
        ))
        .child(search_results(state, &search, theme))
        .child(block_selector(state, block_index, blocks_open, theme))
        .child(block_list(state, block_index, blocks_open, theme))
        .child(symbol_grid(state, block_index, theme))
}

/// Результаты поиска: найденные символы.
fn search_results(state: &Entity<AppState>, query: &str, theme: Theme) -> impl IntoElement {
    let mut row = div().flex().flex_row().flex_wrap().gap_1();
    if let Some(symbol) = search_symbol(query) {
        row = row.child(symbol_chip(state, symbol, theme));
    }
    row
}

/// Плитка одного символа: клик открывает глиф.
fn symbol_chip(state: &Entity<AppState>, symbol: char, theme: Theme) -> impl IntoElement {
    let state = state.clone();
    div()
        .id(SharedString::from(format!("glyph-{symbol}")))
        .debug_selector(move || format!("glyph-{symbol}"))
        .w(px(28.0))
        .h(px(28.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(theme.elevated)
        .text_color(theme.text)
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            state.update(cx, |state, _| state.open_glyph(symbol));
            window.refresh();
        })
        .child(symbol.to_string())
}

/// Кнопка выбора блока Unicode: раскрывает список блоков.
fn block_selector(
    state: &Entity<AppState>,
    block_index: usize,
    blocks_open: bool,
    theme: Theme,
) -> impl IntoElement {
    let state = state.clone();
    let name = UNICODE_BLOCKS
        .get(block_index)
        .map(|block| block.name.to_string())
        .unwrap_or_default();

    div()
        .id(SharedString::from("unicode-block"))
        .debug_selector(|| "unicode-block".to_string())
        .w_full()
        .h(px(24.0))
        .px_2()
        .flex()
        .items_center()
        .justify_between()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(theme.elevated)
        .text_sm()
        .text_color(theme.text)
        .cursor_pointer()
        .on_click(move |_, window, cx| {
            state.update(cx, |state, _| state.glyph_blocks_open = !blocks_open);
            window.refresh();
        })
        .child(name)
        .child(if blocks_open { "▲" } else { "▼" })
}

/// Раскрытый список блоков Unicode.
fn block_list(
    state: &Entity<AppState>,
    block_index: usize,
    blocks_open: bool,
    theme: Theme,
) -> impl IntoElement {
    if !blocks_open {
        return div().id(SharedString::from("unicode-block-list"));
    }
    let mut list = div()
        .id(SharedString::from("unicode-block-list"))
        .debug_selector(|| "unicode-block-list".to_string())
        .flex()
        .flex_col()
        .max_h(px(180.0))
        .overflow_y_scroll()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(theme.elevated);
    for (index, block) in UNICODE_BLOCKS.iter().enumerate() {
        let state = state.clone();
        let selected = index == block_index;
        list = list.child(
            div()
                .id(SharedString::from(format!("block-{index}")))
                .debug_selector(move || format!("block-{index}"))
                .w_full()
                .px_2()
                .py_1()
                .text_sm()
                .text_color(if selected { theme.accent } else { theme.text })
                .cursor_pointer()
                .on_click(move |_, window, cx| {
                    state.update(cx, |state, _| {
                        state.glyph_block = index;
                        state.glyph_blocks_open = false;
                    });
                    window.refresh();
                })
                .child(block.name),
        );
    }
    list
}

/// Сетка символов выбранного блока.
fn symbol_grid(state: &Entity<AppState>, block_index: usize, theme: Theme) -> impl IntoElement {
    let Some(block) = UNICODE_BLOCKS.get(block_index) else {
        return div();
    };
    let mut grid = div().flex().flex_row().flex_wrap().gap_1();
    for symbol in block_symbols(block) {
        grid = grid.child(symbol_chip(state, symbol, theme));
    }
    grid
}
