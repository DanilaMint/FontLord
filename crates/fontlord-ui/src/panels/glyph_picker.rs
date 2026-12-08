//! Панель выбора глифа: поиск по символу, коду Unicode и названию блока.
//!
//! Список блоков Unicode — статическая таблица: полный перечень блоков не
//! помещается в панель, поэтому здесь только набор распространённых диапазонов.

use std::cell::RefCell;

use fontlord_core::document::Language;
use gpui::{
    App, Entity, FocusHandle, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::panels::{FieldSetter, FieldSpec, t, text_field};
use crate::state::AppState;
use crate::theme::Theme;

/// Блок Unicode: диапазон кодов и название.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnicodeBlock {
    /// Название блока (английское, служит и для поиска).
    pub name: &'static str,
    /// Ключ перевода названия блока (без префикса `unicode-block-`).
    pub key: &'static str,
    /// Первый код блока включительно.
    pub start: u32,
    /// Последний код блока включительно.
    pub end: u32,
}

impl UnicodeBlock {
    /// Первый печатный символ блока.
    pub fn first_char(&self) -> Option<char> {
        block_symbols(self, 0).first().copied()
    }
}

/// Таблица блоков Unicode, доступных в панели выбора глифа.
#[rustfmt::skip]
pub const UNICODE_BLOCKS: &[UnicodeBlock] = &[
    UnicodeBlock { name: "Basic Latin", key: "basic-latin", start: 0x0000, end: 0x007F },
    UnicodeBlock { name: "Latin-1 Supplement", key: "latin-1-supplement", start: 0x0080, end: 0x00FF },
    UnicodeBlock { name: "Latin Extended-A", key: "latin-extended-a", start: 0x0100, end: 0x017F },
    UnicodeBlock { name: "Latin Extended-B", key: "latin-extended-b", start: 0x0180, end: 0x024F },
    UnicodeBlock { name: "IPA Extensions", key: "ipa-extensions", start: 0x0250, end: 0x02AF },
    UnicodeBlock { name: "Greek and Coptic", key: "greek-and-coptic", start: 0x0370, end: 0x03FF },
    UnicodeBlock { name: "Cyrillic", key: "cyrillic", start: 0x0400, end: 0x04FF },
    UnicodeBlock { name: "Cyrillic Supplement", key: "cyrillic-supplement", start: 0x0500, end: 0x052F },
    UnicodeBlock { name: "Armenian", key: "armenian", start: 0x0530, end: 0x058F },
    UnicodeBlock { name: "Hebrew", key: "hebrew", start: 0x0590, end: 0x05FF },
    UnicodeBlock { name: "Arabic", key: "arabic", start: 0x0600, end: 0x06FF },
    UnicodeBlock { name: "Devanagari", key: "devanagari", start: 0x0900, end: 0x097F },
    UnicodeBlock { name: "Thai", key: "thai", start: 0x0E00, end: 0x0E7F },
    UnicodeBlock { name: "Georgian", key: "georgian", start: 0x10A0, end: 0x10FF },
    UnicodeBlock { name: "Latin Extended Additional", key: "latin-extended-additional", start: 0x1E00, end: 0x1EFF },
    UnicodeBlock { name: "Greek Extended", key: "greek-extended", start: 0x1F00, end: 0x1FFF },
    UnicodeBlock { name: "General Punctuation", key: "general-punctuation", start: 0x2000, end: 0x206F },
    UnicodeBlock { name: "Superscripts and Subscripts", key: "superscripts-and-subscripts", start: 0x2070, end: 0x209F },
    UnicodeBlock { name: "Currency Symbols", key: "currency-symbols", start: 0x20A0, end: 0x20CF },
    UnicodeBlock { name: "Letterlike Symbols", key: "letterlike-symbols", start: 0x2100, end: 0x214F },
    UnicodeBlock { name: "Number Forms", key: "number-forms", start: 0x2150, end: 0x218F },
    UnicodeBlock { name: "Arrows", key: "arrows", start: 0x2190, end: 0x21FF },
    UnicodeBlock { name: "Mathematical Operators", key: "mathematical-operators", start: 0x2200, end: 0x22FF },
    UnicodeBlock { name: "Box Drawing", key: "box-drawing", start: 0x2500, end: 0x257F },
    UnicodeBlock { name: "Geometric Shapes", key: "geometric-shapes", start: 0x25A0, end: 0x25FF },
    UnicodeBlock { name: "Miscellaneous Symbols", key: "miscellaneous-symbols", start: 0x2600, end: 0x26FF },
    UnicodeBlock { name: "Dingbats", key: "dingbats", start: 0x2700, end: 0x27BF },
    UnicodeBlock { name: "Braille Patterns", key: "braille-patterns", start: 0x2800, end: 0x28FF },
    UnicodeBlock { name: "CJK Symbols and Punctuation", key: "cjk-symbols-and-punctuation", start: 0x3000, end: 0x303F },
    UnicodeBlock { name: "Hiragana", key: "hiragana", start: 0x3040, end: 0x309F },
    UnicodeBlock { name: "Katakana", key: "katakana", start: 0x30A0, end: 0x30FF },
    UnicodeBlock { name: "CJK Unified Ideographs", key: "cjk-unified-ideographs", start: 0x4E00, end: 0x9FFF },
    UnicodeBlock { name: "Hangul Syllables", key: "hangul-syllables", start: 0xAC00, end: 0xD7AF },
    UnicodeBlock { name: "Arabic Presentation Forms-A", key: "arabic-presentation-forms-a", start: 0xFB50, end: 0xFDFF },
    UnicodeBlock { name: "Hebrew Presentation Forms", key: "hebrew-presentation-forms", start: 0xFB1D, end: 0xFB4F },
    UnicodeBlock { name: "Emoji", key: "emoji", start: 0x1F300, end: 0x1F5FF },
    UnicodeBlock { name: "Private Use Area", key: "pua", start: 0xE000, end: 0xF8FF },
    UnicodeBlock { name: "Supplementary Private Use Area-A", key: "supplementary-pua-a", start: 0xF0000, end: 0xFFFFD },
    UnicodeBlock { name: "Supplementary Private Use Area-B", key: "supplementary-pua-b", start: 0x100000, end: 0x10FFFD },
];

/// Число символов на странице сетки выбора глифа.
const PAGE_SIZE: usize = 32;

/// Число кодов-переводов строки (суррогатов) с кодом не больше `code`.
fn surrogates_upto(code: u32) -> u32 {
    if code >= 0xDFFF {
        0x800
    } else if code >= 0xD800 {
        code - 0xD800 + 1
    } else {
        0
    }
}

/// Число управляющих кодов с кодом не больше `code`.
///
/// Управляющие символы Unicode — это ровно диапазоны `U+0000..=U+001F` и
/// `U+007F..=U+009F`.
fn controls_upto(code: u32) -> u32 {
    let mut count = 0;
    if code >= 0x1F {
        count += 0x20;
    }
    if code >= 0x9F {
        count += 0x21;
    } else if code >= 0x7F {
        count += code - 0x7F + 1;
    }
    count
}

/// Число печатных символов с кодом не больше `code`.
fn printable_upto(code: u32) -> u64 {
    let total = code as u64 + 1;
    total - surrogates_upto(code) as u64 - controls_upto(code) as u64
}

/// Число печатных символов в диапазоне кодов.
fn printable_count(start: u32, end: u32) -> usize {
    if start > end {
        return 0;
    }
    let base = if start == 0 {
        0
    } else {
        printable_upto(start - 1)
    };
    (printable_upto(end) - base) as usize
}

/// Код `index`-го печатного символа диапазона (нумерация с нуля).
///
/// Возвращает `None`, если символа с таким номером в диапазоне нет.
fn nth_printable_code(start: u32, end: u32, index: usize) -> Option<u32> {
    if start > end || index >= printable_count(start, end) {
        return None;
    }
    let base = if start == 0 {
        0
    } else {
        printable_upto(start - 1)
    };
    let target = base + index as u64 + 1;
    // Ищем наименьший код, для которого накопленное число печатных символов
    // достигает `target`: это и есть нужный символ.
    let mut low = start;
    let mut high = end;
    while low < high {
        let middle = low + (high - low) / 2;
        if printable_upto(middle) >= target {
            high = middle;
        } else {
            low = middle + 1;
        }
    }
    char::from_u32(low).map(|_| low)
}

/// Свойства диапазона кодов, вычисляемые один раз и кэшируемые.
#[derive(Clone, Copy)]
struct RangeInfo {
    /// Число печатных символов в диапазоне.
    printable: usize,
    /// Число страниц сетки.
    pages: usize,
}

thread_local! {
    /// Кэш свойств последнего запрошенного диапазона кодов.
    ///
    /// Ключ кэша — пара «начало, конец» диапазона; при смене диапазона
    /// значения пересчитываются. Сам перебор кодов не выполняется: число
    /// печатных символов считается аналитически (см. `printable_count`),
    /// поэтому кэш — это O(1)-замена повторных вычислений, а не снимок
    /// всего диапазона.
    static RANGE_INFO: RefCell<Option<((u32, u32), RangeInfo)>> = const { RefCell::new(None) };
}

/// Свойства диапазона кодов: из кэша или пересчитанные.
fn range_info(range: (u32, u32)) -> RangeInfo {
    RANGE_INFO.with(|cache| {
        let mut cache = cache.borrow_mut();
        if let Some((key, info)) = *cache
            && key == range
        {
            return info;
        }
        let printable = printable_count(range.0, range.1);
        let info = RangeInfo {
            printable,
            pages: printable.div_ceil(PAGE_SIZE).max(1),
        };
        *cache = Some((range, info));
        info
    })
}

/// Печатные символы страницы диапазона кодов Unicode.
fn range_symbols(range: (u32, u32), page: usize) -> Vec<char> {
    let printable = range_info(range).printable;
    let start_index = page * PAGE_SIZE;
    if start_index >= printable {
        return Vec::new();
    }
    let count = PAGE_SIZE.min(printable - start_index);
    (0..count)
        .filter_map(|offset| {
            nth_printable_code(range.0, range.1, start_index + offset).and_then(char::from_u32)
        })
        .collect()
}

/// Число страниц диапазона кодов Unicode.
fn range_pages(range: (u32, u32)) -> usize {
    range_info(range).pages
}

/// Символы страницы блока Unicode (без управляющих).
fn block_symbols(block: &UnicodeBlock, page: usize) -> Vec<char> {
    let printable = printable_count(block.start, block.end);
    let start_index = page * PAGE_SIZE;
    if start_index >= printable {
        return Vec::new();
    }
    let count = PAGE_SIZE.min(printable - start_index);
    (0..count)
        .filter_map(|offset| {
            nth_printable_code(block.start, block.end, start_index + offset)
                .and_then(char::from_u32)
        })
        .collect()
}

/// Число страниц блока Unicode.
fn block_pages(block: &UnicodeBlock) -> usize {
    printable_count(block.start, block.end)
        .div_ceil(PAGE_SIZE)
        .max(1)
}

/// Поля выбора диапазона кодов Unicode.
#[derive(Default)]
struct RangeInput {
    /// Текст поля «от».
    from: String,
    /// Текст поля «до».
    to: String,
    /// Фокус поля «от».
    from_focus: Option<FocusHandle>,
    /// Фокус поля «до».
    to_focus: Option<FocusHandle>,
}

thread_local! {
    /// Поля диапазона: сам диапазон и страница хранятся в `AppState`, а текст
    /// полей и их фокус — здесь, так как в состоянии для них нет отдельных полей.
    static RANGE_INPUT: RefCell<RangeInput> = RefCell::new(RangeInput::default());
}

/// Постраничное состояние сетки символов блока.
///
/// В `AppState` для страницы блока нет отдельного поля (а `AppState` вне
/// области правки этой панели), поэтому страница хранится здесь, в потоке
/// интерфейса, вместе с индексом блока, к которому она относится.
#[derive(Default)]
struct BlockPageState {
    /// Индекс блока, для которого задана страница.
    block_index: Option<usize>,
    /// Номер текущей страницы.
    page: usize,
}

thread_local! {
    /// Страница сетки символов выбранного блока.
    static BLOCK_PAGE_STATE: RefCell<BlockPageState> = RefCell::new(BlockPageState::default());
}

/// Текущая страница сетки символов блока (при смене блока страница сбрасывается).
fn block_page(block_index: usize) -> usize {
    BLOCK_PAGE_STATE.with(|state| {
        let mut state = state.borrow_mut();
        if state.block_index != Some(block_index) {
            state.block_index = Some(block_index);
            state.page = 0;
        }
        state.page
    })
}

/// Задаёт страницу сетки символов блока.
fn set_block_page(block_index: usize, page: usize) {
    BLOCK_PAGE_STATE.with(|state| {
        let mut state = state.borrow_mut();
        state.block_index = Some(block_index);
        state.page = page;
    });
}

/// Текст поля «от».
fn range_from() -> String {
    RANGE_INPUT.with(|input| input.borrow().from.clone())
}

/// Текст поля «до».
fn range_to() -> String {
    RANGE_INPUT.with(|input| input.borrow().to.clone())
}

/// Записывает текст полей диапазона.
fn set_range_text(from: &str, to: &str) {
    RANGE_INPUT.with(|input| {
        let mut input = input.borrow_mut();
        input.from = from.to_string();
        input.to = to.to_string();
    });
}

/// Применяет введённый диапазон кодов к состоянию.
///
/// Если коды введены неверно или «от» больше «до», диапазон сбрасывается.
fn apply_range(state: &mut AppState) {
    let (from, to) = (range_from(), range_to());
    let from_code = parse_code(&from);
    let to_code = parse_code(&to);
    match (from_code, to_code) {
        (Some(from), Some(to)) if from <= to => {
            state.glyph_range = Some((from, to));
            state.glyph_range_page = 0;
        }
        _ => {
            state.glyph_range = None;
        }
    }
}

/// Локализованное название блока Unicode.
pub fn block_label(language: Language, block: &UnicodeBlock) -> String {
    t(language, &format!("unicode-block-{}", block.key))
}

/// Блок по названию (поиск без учёта регистра) по английскому названию.
pub fn find_block(query: &str) -> Option<usize> {
    find_block_index(query, None)
}

/// Блок по названию: ищется и английское, и локализованное название.
pub fn find_block_localized(language: Language, query: &str) -> Option<usize> {
    find_block_index(query, Some(language))
}

/// Поиск блока по английскому и (при наличии) локализованному названию.
fn find_block_index(query: &str, language: Option<Language>) -> Option<usize> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return None;
    }
    UNICODE_BLOCKS.iter().position(|block| {
        if block.name.to_lowercase().contains(&query) {
            return true;
        }
        match language {
            Some(language) => block_label(language, block).to_lowercase().contains(&query),
            None => false,
        }
    })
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

/// Символ по строке поиска: сам символ, код Unicode или английское название блока.
pub fn search_symbol(query: &str) -> Option<char> {
    search_symbol_index(query, None)
}

/// Символ по строке поиска: учитывается и локализованное название блока.
pub fn search_symbol_localized(language: Language, query: &str) -> Option<char> {
    search_symbol_index(query, Some(language))
}

/// Поиск символа по строке запроса.
fn search_symbol_index(query: &str, language: Option<Language>) -> Option<char> {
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
    let index = match language {
        Some(language) => find_block_localized(language, trimmed),
        None => find_block(trimmed),
    };
    index.and_then(|index| UNICODE_BLOCKS[index].first_char())
}

/// Отрисовка панели выбора глифа.
pub fn render(state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> impl IntoElement {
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
        .id(SharedString::from("glyph-picker"))
        .debug_selector(|| "glyph-picker".to_string())
        .flex()
        .flex_col()
        .gap_2()
        .p_2()
        .w_full()
        // Панель прокручивается целиком: длинный список блоков и сетка символов
        // не должны выталкивать или обрезать содержимое друг друга.
        .flex_auto()
        .overflow_y_scroll()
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
            window,
            cx,
        ))
        .child(search_results(state, &search, language, theme))
        .child(block_selector(
            state,
            block_index,
            blocks_open,
            language,
            theme,
        ))
        .child(block_list(state, block_index, blocks_open, language, theme))
        .child(range_section(state, theme, window, cx))
        .child(symbol_grid(state, block_index, theme, cx))
}

/// Раздел выбора диапазона кодов Unicode: поля «от» и «до», пресет всего
/// диапазона и постраничный показ символов.
fn range_section(
    state: &Entity<AppState>,
    theme: Theme,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let language = state.read(cx).language;
    let from_text = range_from();
    let to_text = range_to();
    let (from_focus, to_focus) = RANGE_INPUT.with(|input| {
        let mut input = input.borrow_mut();
        let from_focus = input
            .from_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        let to_focus = input
            .to_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone();
        (from_focus, to_focus)
    });

    div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .flex_shrink_0()
        .child(
            div()
                .flex()
                .flex_row()
                .gap_1()
                .w_full()
                .child(text_field(
                    state,
                    FieldSpec {
                        selector: "glyph-range-from",
                        value: from_text,
                        placeholder: t(language, "panel-glyph-range-from"),
                        focus: from_focus,
                        getter: Box::new(|_state: &AppState| range_from()),
                        setter: Box::new(|state: &mut AppState, value: String| {
                            RANGE_INPUT.with(|input| input.borrow_mut().from = value);
                            apply_range(state);
                        }) as FieldSetter,
                    },
                    theme,
                    window,
                    cx,
                ))
                .child(text_field(
                    state,
                    FieldSpec {
                        selector: "glyph-range-to",
                        value: to_text,
                        placeholder: t(language, "panel-glyph-range-to"),
                        focus: to_focus,
                        getter: Box::new(|_state: &AppState| range_to()),
                        setter: Box::new(|state: &mut AppState, value: String| {
                            RANGE_INPUT.with(|input| input.borrow_mut().to = value);
                            apply_range(state);
                        }) as FieldSetter,
                    },
                    theme,
                    window,
                    cx,
                )),
        )
        .child(range_actions(state, language, theme, cx))
}

/// Кнопки пресета «весь диапазон» и постраничного перехода.
fn range_actions(
    state: &Entity<AppState>,
    language: Language,
    theme: Theme,
    cx: &mut App,
) -> impl IntoElement {
    let (range, page) = {
        let snapshot = state.read(cx);
        (snapshot.glyph_range, snapshot.glyph_range_page)
    };
    let pages = range.map(range_pages).unwrap_or(1);
    let page = page.min(pages.saturating_sub(1));

    div()
        .flex()
        .flex_row()
        .gap_1()
        .w_full()
        .child(range_button(
            state,
            "glyph-range-all",
            t(language, "panel-glyph-range-all"),
            theme,
            Box::new(|state: &mut AppState| {
                set_range_text("0000", "10FFFF");
                state.glyph_range = Some((0x0000, 0x10FFFF));
                state.glyph_range_page = 0;
            }),
        ))
        .child(range_button(
            state,
            "glyph-range-prev",
            "◀".to_string(),
            theme,
            Box::new(|state: &mut AppState| {
                state.glyph_range_page = state.glyph_range_page.saturating_sub(1);
            }),
        ))
        .child(
            div()
                .flex()
                .flex_1()
                .justify_center()
                .text_sm()
                .text_color(theme.text_muted)
                .child(format!("{} / {}", page + 1, pages)),
        )
        .child(range_button(
            state,
            "glyph-range-next",
            "▶".to_string(),
            theme,
            Box::new(|state: &mut AppState| {
                let pages = state.glyph_range.map(range_pages).unwrap_or(1);
                state.glyph_range_page = state
                    .glyph_range_page
                    .saturating_add(1)
                    .min(pages.saturating_sub(1));
            }),
        ))
}

/// Кнопка раздела диапазона.
fn range_button(
    state: &Entity<AppState>,
    selector: &'static str,
    label: String,
    theme: Theme,
    action: Box<dyn Fn(&mut AppState)>,
) -> impl IntoElement {
    let state = state.clone();
    div()
        .id(SharedString::from(selector))
        .debug_selector(move || selector.to_string())
        .px_2()
        .py_1()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(theme.elevated)
        .text_sm()
        .text_color(theme.text)
        .cursor_pointer()
        .overflow_hidden()
        .on_click(move |_, window, cx| {
            state.update(cx, |state, _| action(state));
            window.refresh();
        })
        .child(label)
}

/// Результаты поиска: найденные символы.
fn search_results(
    state: &Entity<AppState>,
    query: &str,
    language: Language,
    theme: Theme,
) -> impl IntoElement {
    let mut row = div().flex().flex_row().flex_wrap().gap_1();
    if let Some(symbol) = search_symbol_localized(language, query) {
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
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .overflow_hidden()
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
    language: Language,
    theme: Theme,
) -> impl IntoElement {
    let state = state.clone();
    let name = UNICODE_BLOCKS
        .get(block_index)
        .map(|block| block_label(language, block))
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
        .flex_shrink_0()
        .overflow_hidden()
        .on_click(move |_, window, cx| {
            state.update(cx, |state, _| state.glyph_blocks_open = !blocks_open);
            window.refresh();
        })
        .child(div().truncate().child(name))
        .child(if blocks_open { "▲" } else { "▼" })
}

/// Раскрытый список блоков Unicode.
fn block_list(
    state: &Entity<AppState>,
    block_index: usize,
    blocks_open: bool,
    language: Language,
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
        .w_full()
        .max_h(px(180.0))
        .overflow_y_scroll()
        // Список не сжимается по высоте: иначе строки с названиями схлопываются.
        .flex_shrink_0()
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
                // Строка сохраняет естественную высоту, название переносится по словам.
                .flex_none()
                .whitespace_normal()
                .on_click(move |_, window, cx| {
                    state.update(cx, |state, _| {
                        state.glyph_block = index;
                        state.glyph_blocks_open = false;
                        // Выбор блока отменяет выбор диапазона кодов.
                        state.glyph_range = None;
                        state.glyph_range_page = 0;
                    });
                    window.refresh();
                })
                .child(
                    div()
                        .id(SharedString::from(format!("block-label-{index}")))
                        .debug_selector(move || format!("block-label-{index}"))
                        .w_full()
                        .child(block_label(language, block)),
                ),
        );
    }
    list
}

/// Сетка символов: либо страница выбранного диапазона кодов, либо символы блока.
fn symbol_grid(
    state: &Entity<AppState>,
    block_index: usize,
    theme: Theme,
    cx: &mut App,
) -> impl IntoElement {
    let (range, page) = {
        let snapshot = state.read(cx);
        (snapshot.glyph_range, snapshot.glyph_range_page)
    };
    let (symbols, block_page_info) = match range {
        Some(range) => (range_symbols(range, page), None),
        None => {
            let block = UNICODE_BLOCKS.get(block_index);
            let current = block_page(block_index);
            let symbols = block
                .map(|block| block_symbols(block, current))
                .unwrap_or_default();
            let info = block.map(|block| (current, block_pages(block)));
            (symbols, info)
        }
    };
    let mut grid = div()
        .id(SharedString::from("glyph-symbols"))
        .debug_selector(|| "glyph-symbols".to_string())
        .flex()
        .flex_row()
        .flex_wrap()
        .gap_1()
        .w_full()
        .max_h(px(220.0))
        .overflow_y_scroll()
        .flex_shrink_0();
    for symbol in symbols {
        grid = grid.child(symbol_chip(state, symbol, theme));
    }
    match block_page_info {
        Some((current, pages)) => {
            let actions = block_page_actions(state, block_index, current, pages, theme);
            div()
                .flex()
                .flex_col()
                .gap_1()
                .w_full()
                .child(grid)
                .child(actions)
        }
        None => div().flex().flex_col().gap_1().w_full().child(grid),
    }
}

/// Кнопки постраничного перехода по символам блока.
fn block_page_actions(
    state: &Entity<AppState>,
    block_index: usize,
    page: usize,
    pages: usize,
    theme: Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_1()
        .w_full()
        .child(range_button(
            state,
            "glyph-block-prev",
            "◀".to_string(),
            theme,
            Box::new(move |_state: &mut AppState| {
                let page = block_page(block_index).saturating_sub(1);
                set_block_page(block_index, page);
            }),
        ))
        .child(
            div()
                .flex()
                .flex_1()
                .justify_center()
                .text_sm()
                .text_color(theme.text_muted)
                .child(format!("{} / {}", page + 1, pages)),
        )
        .child(range_button(
            state,
            "glyph-block-next",
            "▶".to_string(),
            theme,
            Box::new(move |_state: &mut AppState| {
                let page = block_page(block_index).saturating_add(1).min(pages - 1);
                set_block_page(block_index, page);
            }),
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Печатные символы диапазона перебором — эталон для аналитического счёта.
    fn brute_force_symbols(start: u32, end: u32) -> Vec<char> {
        (start..=end)
            .filter_map(char::from_u32)
            .filter(|character| !character.is_control())
            .collect()
    }

    #[test]
    fn printable_count_matches_brute_force() {
        for (start, end) in [
            (0x0000, 0x001F),
            (0x0000, 0x007F),
            (0x0020, 0x007E),
            (0x0041, 0x005A),
            (0x0590, 0x0600),
            (0xD7F0, 0xE010),
            (0x10FF00, 0x10FFFF),
            (0x0000, 0x10FFFF),
        ] {
            let expected = brute_force_symbols(start, end).len();
            assert_eq!(
                printable_count(start, end),
                expected,
                "диапазон {start:#06X}..={end:#06X}"
            );
        }
    }

    #[test]
    fn nth_printable_code_matches_brute_force() {
        for (start, end) in [(0x0000, 0x007F), (0x0400, 0x04FF), (0xFB00, 0xFBFF)] {
            let symbols = brute_force_symbols(start, end);
            for (index, character) in symbols.iter().enumerate() {
                let code =
                    nth_printable_code(start, end, index).expect("символ должен существовать");
                assert_eq!(char::from_u32(code), Some(*character));
            }
            assert_eq!(nth_printable_code(start, end, symbols.len()), None);
        }
    }

    #[test]
    fn range_symbols_returns_page_of_range() {
        let range = (0x0000, 0x10FFFF);
        let symbols = brute_force_symbols(range.0, range.1);
        let page = range_symbols(range, 3);
        assert_eq!(page, symbols[3 * PAGE_SIZE..4 * PAGE_SIZE].to_vec());
        assert_eq!(range_pages(range), symbols.len().div_ceil(PAGE_SIZE));
    }

    #[test]
    fn block_symbols_returns_page_of_block() {
        let block = UNICODE_BLOCKS[0];
        let symbols = brute_force_symbols(block.start, block.end);
        assert_eq!(block_symbols(&block, 0), symbols[..PAGE_SIZE].to_vec());
        assert_eq!(block_pages(&block), symbols.len().div_ceil(PAGE_SIZE));
    }
}
