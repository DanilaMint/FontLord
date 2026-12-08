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
use std::rc::Rc;

use fontlord_core::document::Language;
use gpui::{
    AnyElement, App, Bounds, DivFrameState, Element, Entity, FocusHandle, GlobalElementId, Hitbox,
    InputHandler, InspectorElementId, InteractiveElement, IntoElement, KeyDownEvent, LayoutId,
    ParentElement, Pixels, Point, SharedString, StatefulInteractiveElement, Styled, UTF16Selection,
    Window, div, px,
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
pub type FieldSetter = Box<dyn Fn(&mut AppState, String) + 'static>;

/// Чтение текущего значения текстового поля из состояния.
pub type FieldGetter = Box<dyn Fn(&AppState) -> String + 'static>;

/// Замыкание, читающее значение поля (разделяемое между обработчиками).
type GetterFn = Rc<dyn Fn(&AppState) -> String>;

/// Замыкание, записывающее значение поля (разделяемое между обработчиками).
type SetterFn = Rc<dyn Fn(&mut AppState, String)>;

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
/// значение, `setter` записывает новое. Текст приходит через системный
/// обработчик ввода (он же приносит символы, набранные через IME), поэтому
/// клавиши ввода сюда не дублируются: здесь обрабатываются только
/// служебные клавиши вроде Backspace.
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
    let getter: GetterFn = Rc::new(spec.getter);
    let setter: SetterFn = Rc::new(spec.setter);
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
    let field = div()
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
        .on_key_down({
            let state = state.clone();
            let getter = getter.clone();
            let setter = setter.clone();
            move |event, window, cx| {
                let current = {
                    let snapshot = state.read(cx);
                    getter(snapshot)
                };
                let Some(next) = next_value(&current, event) else {
                    return;
                };
                state.update(cx, |state, _| setter(state, next));
                window.refresh();
            }
        })
        .on_click(move |_, window, _| {
            window.focus(&focus_for_click);
        })
        .child(content)
        .track_focus(&spec.focus);

    // Обработчик системного ввода нужен, чтобы поле получало текст, набранный
    // через IME (кириллица и другие раскладки).
    InputField {
        content: field,
        focus: spec.focus.clone(),
        handler: std::rc::Rc::new(FieldInput {
            state,
            getter,
            setter,
            marked: Rc::new(RefCell::new(0)),
            bounds: Rc::new(RefCell::new(None)),
        }),
    }
}

/// Обработчик системного ввода текстового поля.
///
/// Через него приходит и обычный набор символов, и текст, набранный через
/// IME. Курсор в поле всегда в конце текста, выделения нет.
struct FieldInput {
    /// Состояние приложения со значением поля.
    state: Entity<AppState>,
    /// Чтение значения поля.
    getter: GetterFn,
    /// Запись значения поля.
    setter: SetterFn,
    /// Сколько символов в конце значения занимает текущая композиция IME.
    marked: Rc<RefCell<usize>>,
    /// Границы поля в окне: нужны для позиционирования окна IME.
    bounds: Rc<RefCell<Option<Bounds<Pixels>>>>,
}

impl Clone for FieldInput {
    fn clone(&self) -> Self {
        Self {
            state: self.state.clone(),
            getter: self.getter.clone(),
            setter: self.setter.clone(),
            marked: self.marked.clone(),
            bounds: self.bounds.clone(),
        }
    }
}

impl FieldInput {
    /// Заменяет хвост значения (составленную IME часть) новым текстом.
    fn replace_tail(&self, text: &str, window: &mut Window, cx: &mut App) {
        let current = {
            let snapshot = self.state.read(cx);
            (self.getter)(snapshot)
        };
        let mut chars: Vec<char> = current.chars().collect();
        let cut = chars.len().saturating_sub(*self.marked.borrow());
        chars.truncate(cut);
        chars.extend(text.chars());
        let value: String = chars.into_iter().collect();
        *self.marked.borrow_mut() = 0;
        self.state
            .update(cx, |state, _| (self.setter)(state, value));
        window.refresh();
    }

    /// Текущее значение поля.
    fn value(&self, cx: &App) -> String {
        let snapshot = self.state.read(cx);
        (self.getter)(snapshot)
    }
}

impl InputHandler for FieldInput {
    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<UTF16Selection> {
        let end = utf16_len(&self.value(cx));
        Some(UTF16Selection {
            range: end..end,
            reversed: false,
        })
    }

    fn marked_text_range(
        &mut self,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<std::ops::Range<usize>> {
        None
    }

    fn text_for_range(
        &mut self,
        range_utf16: std::ops::Range<usize>,
        adjusted_range: &mut Option<std::ops::Range<usize>>,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<String> {
        let value = self.value(cx);
        let chars: Vec<char> = value.chars().collect();
        let start = utf16_to_char_index(&chars, range_utf16.start);
        let end = utf16_to_char_index(&chars, range_utf16.end);
        adjusted_range.replace(start..end);
        Some(chars[start..end].iter().collect())
    }

    fn replace_text_in_range(
        &mut self,
        _replacement_range: Option<std::ops::Range<usize>>,
        text: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.replace_tail(text, window, cx);
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range_utf16: Option<std::ops::Range<usize>>,
        new_text: &str,
        _new_selected_range: Option<std::ops::Range<usize>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        // Составленная IME часть отмечается: следующий commit заменит её.
        *self.marked.borrow_mut() = new_text.chars().count();
        self.replace_tail(new_text, window, cx);
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut App) {
        *self.marked.borrow_mut() = 0;
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: std::ops::Range<usize>,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<Bounds<Pixels>> {
        *self.bounds.borrow()
    }

    fn character_index_for_point(
        &mut self,
        _point: Point<Pixels>,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<usize> {
        None
    }
}

/// Длина строки в единицах UTF-16.
fn utf16_len(text: &str) -> usize {
    text.chars().map(char::len_utf16).sum()
}

/// Индекс символа по индексу в единицах UTF-16.
fn utf16_to_char_index(chars: &[char], utf16_index: usize) -> usize {
    let mut used = 0usize;
    for (index, character) in chars.iter().enumerate() {
        if used >= utf16_index {
            return index;
        }
        used += character.len_utf16();
    }
    chars.len()
}

/// Текстовое поле с системным обработчиком ввода.
///
/// Элемент нужен ради одного: зарегистрировать обработчик ввода GPUI, чтобы
/// поле получало текст от IME. Регистрация возможна только в фазе
/// отрисовки, а текст поля рисуется обычным `div`.
struct InputField {
    /// Видимая часть поля.
    content: gpui::Stateful<gpui::Div>,
    /// Фокус поля: обработчик ввода работает только для сфокусированного.
    focus: FocusHandle,
    /// Обработчик системного ввода.
    handler: std::rc::Rc<FieldInput>,
}

impl IntoElement for InputField {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for InputField {
    type RequestLayoutState = DivFrameState;
    type PrepaintState = Option<Hitbox>;

    fn id(&self) -> Option<gpui::ElementId> {
        Element::id(&self.content)
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        self.content.source_location()
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        self.content.request_layout(id, inspector_id, window, cx)
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        self.content
            .prepaint(id, inspector_id, bounds, request_layout, window, cx)
    }

    fn paint(
        &mut self,
        id: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        request_layout: &mut Self::RequestLayoutState,
        prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        *self.handler.bounds.borrow_mut() = Some(bounds);
        // Обработчик ввода регистрируется только для сфокусированного поля.
        window.handle_input(&self.focus, self.handler.as_ref().clone(), cx);
        self.content.paint(
            id,
            inspector_id,
            bounds,
            request_layout,
            prepaint,
            window,
            cx,
        );
    }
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
/// Обычные символы сюда не попадают: их вставляет системный обработчик
/// ввода (он же приносит текст, набранный через IME). Здесь обрабатываются
/// только служебные клавиши.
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
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_length_counts_surrogate_pairs() {
        assert_eq!(utf16_len("abc"), 3);
        // Эмодзи занимают две единицы UTF-16.
        assert_eq!(utf16_len("😀"), 2);
        assert_eq!(utf16_len("Привет"), 6);
    }

    #[test]
    fn utf16_index_is_converted_to_char_index() {
        let chars: Vec<char> = "a😀b".chars().collect();
        assert_eq!(utf16_to_char_index(&chars, 0), 0);
        assert_eq!(utf16_to_char_index(&chars, 1), 1);
        assert_eq!(utf16_to_char_index(&chars, 3), 2);
        assert_eq!(utf16_to_char_index(&chars, 100), 3);
    }
}
