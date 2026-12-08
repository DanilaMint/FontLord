//! Панели интерфейса: рисование, инструменты, выбор глифа, превью, лигатуры.
//!
//! Здесь же собраны общие для панелей помощники: перевод строк и текстовое
//! поле ввода, которым пользуются панели выбора глифа, превью и лигатур.

pub mod drawing;
pub mod glyph_picker;
pub mod icons;
pub mod ligatures;
pub mod preview;
pub mod tools;

use std::cell::RefCell;

use fontlord_core::document::Language;
use gpui::{
    AnyElement, App, Entity, FocusHandle, InteractiveElement, IntoElement, KeyDownEvent,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, Window, div, px,
};

use crate::dock::PanelId;
use crate::l10n::Localizer;
use crate::state::AppState;
use crate::theme::Theme;

thread_local! {
    /// Кэш локализаторов: перевод не пересобирается при каждой отрисовке панели.
    static LOCALIZER: RefCell<Option<(Language, Localizer)>> = const { RefCell::new(None) };
}

/// Отрисовка панели по её идентификатору.
pub fn render_panel(
    panel: PanelId,
    state: &Entity<AppState>,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    match panel {
        PanelId::Drawing => drawing::render(state, window, cx).into_any_element(),
        PanelId::Tools => tools::render(state, window, cx).into_any_element(),
        PanelId::GlyphPicker => glyph_picker::render(state, window, cx).into_any_element(),
        PanelId::Preview => preview::render(state, window, cx).into_any_element(),
        PanelId::Ligatures => ligatures::render(state, window, cx).into_any_element(),
    }
}

/// Перевод строки по ключу для указанного языка интерфейса.
///
/// Если перевод недоступен, возвращается сам ключ.
pub fn t(language: Language, key: &str) -> String {
    LOCALIZER.with(|cache| {
        let mut cache = cache.borrow_mut();
        let outdated = cache
            .as_ref()
            .map(|(cached, _)| *cached != language)
            .unwrap_or(true);
        if outdated {
            let localizer = Localizer::new(language)
                .ok()
                .or_else(|| Localizer::new(Language::English).ok());
            *cache = localizer.map(|localizer| (language, localizer));
        }
        cache
            .as_ref()
            .map(|(_, localizer)| localizer.t(key))
            .unwrap_or_else(|| key.to_string())
    })
}

/// Обработчик изменения значения текстового поля.
pub type FieldSetter = Box<dyn Fn(&mut AppState, String)>;

/// Чтение текущего значения текстового поля из состояния.
pub type FieldGetter = Box<dyn Fn(&AppState) -> String>;

/// Описание текстового поля панели.
pub struct FieldSpec {
    /// Идентификатор поля (используется в тестах и отладке).
    pub selector: &'static str,
    /// Текущее значение поля.
    pub value: String,
    /// Подсказка, когда поле пустое.
    pub placeholder: String,
    /// Дескриптор фокуса поля.
    pub focus: FocusHandle,
    /// Чтение значения из состояния.
    pub getter: FieldGetter,
    /// Запись значения в состояние.
    pub setter: FieldSetter,
}

/// Ширина курсора в текстовом поле.
const CARET_WIDTH: f32 = 1.5;

/// Высота курсора в текстовом поле.
const CARET_HEIGHT: f32 = 14.0;

/// Однострочное текстовое поле ввода.
///
/// Значение хранится в состоянии приложения: `getter` читает текущее
/// значение, `setter` записывает новое. Клавиши ввода обрабатываются
/// напрямую, без системного обработчика текста.
///
/// У сфокусированного поля показывается курсор: вертикальная черта сразу
/// после текста, а в пустом поле — перед плейсхолдером.
pub fn text_field(
    state: &Entity<AppState>,
    spec: FieldSpec,
    theme: Theme,
    window: &mut Window,
    cx: &mut App,
) -> impl IntoElement {
    let state = state.clone();
    let focus_for_click = spec.focus.clone();
    let getter = spec.getter;
    let setter = spec.setter;
    let selector = spec.selector;
    let value = spec.value;
    let placeholder = spec.placeholder;
    // Курсор показывается только в том поле, которому принадлежит фокус.
    let focused = window
        .focused(cx)
        .is_some_and(|focused| focused == spec.focus.clone());
    let caret_visible = focused && state.read(cx).caret_visible;
    // В пустом поле каретка стоит перед плейсхолдером, в заполненном — после
    // текста.
    let mut content = div()
        .flex()
        .flex_row()
        .items_center()
        .overflow_hidden()
        .whitespace_nowrap();
    if value.is_empty() {
        if caret_visible {
            content = content.child(caret(selector, theme));
        }
        content = content.child(
            div()
                .overflow_hidden()
                .text_color(theme.text_muted)
                .child(placeholder),
        );
    } else {
        content = content.child(div().overflow_hidden().child(value));
        if caret_visible {
            content = content.child(caret(selector, theme));
        } else {
            content = content.child(div().id(SharedString::from(format!("{selector}-caret-off"))));
        }
    }
    div()
        .id(SharedString::from(format!("{selector}-field")))
        .debug_selector(move || format!("{selector}-field"))
        .h(px(26.0))
        .w_full()
        .px_2()
        .flex()
        .items_center()
        .overflow_hidden()
        .rounded_sm()
        .border_1()
        .border_color(theme.border)
        .bg(theme.elevated)
        .text_sm()
        .text_color(theme.text)
        .cursor_text()
        .track_focus(&spec.focus)
        .on_key_down(move |event, window, cx| {
            let current = {
                let snapshot = state.read(cx);
                getter(snapshot)
            };
            let Some(next) = next_value(&current, event) else {
                return;
            };
            state.update(cx, |state, _| setter(state, next));
            window.refresh();
        })
        .on_click(move |_, window, _| {
            window.focus(&focus_for_click);
        })
        .child(content)
}

/// Каретка текстового поля.
fn caret(selector: &str, theme: Theme) -> impl IntoElement {
    div()
        .id(SharedString::from(format!("{selector}-caret")))
        .debug_selector(move || format!("{selector}-caret"))
        .w(px(CARET_WIDTH))
        .h(px(CARET_HEIGHT))
        .bg(theme.text)
        .flex_none()
}

/// Новое значение текстового поля по нажатой клавише.
///
/// `None` означает, что клавиша не изменяет содержимое поля.
fn next_value(current: &str, event: &KeyDownEvent) -> Option<String> {
    let stroke = &event.keystroke;
    if stroke.modifiers.control || stroke.modifiers.secondary() {
        return None;
    }
    match stroke.key.as_str() {
        "backspace" => {
            let mut chars = current.chars();
            chars.next_back();
            Some(chars.as_str().to_string())
        }
        _ => {
            let character = stroke.key_char.as_ref()?.chars().next()?;
            if character.is_control() {
                return None;
            }
            Some(format!("{current}{character}"))
        }
    }
}
