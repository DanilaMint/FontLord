//! Панель лигатур: список лигатур проекта, создание и удаление.

use fontlord_core::document::{Glyph, Ligature};
use gpui::{
    App, Entity, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, Window, div,
};

use crate::panels::{FieldSetter, FieldSpec, preview::glyph_canvas, t, text_field};
use crate::state::AppState;
use crate::theme::Theme;

/// Размер превью глифа лигатуры в пунктах.
const LIGATURE_PREVIEW_PT: u32 = 64;

/// Отрисовка панели лигатур.
pub fn render(state: &Entity<AppState>, window: &mut Window, cx: &mut App) -> impl IntoElement {
    let theme = Theme::new(state.read(cx).theme);
    let language = state.read(cx).language;
    let sequence = state.read(cx).ligature_sequence.clone();
    let selected = state.read(cx).selected_ligature;
    // Из лигатур берём только лёгкие данные списка и глиф выбранной лигатуры:
    // копировать все лигатуры целиком не нужно.
    let (summaries, selected_ligature, units_per_em, ascender) = {
        let snapshot = state.read(cx);
        let units_per_em = snapshot.project.units_per_em;
        let ascender = snapshot.project.ascender;
        let summaries: Vec<LigatureSummary> = snapshot
            .project
            .ligatures
            .iter()
            .map(|ligature| LigatureSummary {
                name: ligature.name.clone(),
                components: ligature.components.iter().collect(),
            })
            .collect();
        let selected_ligature = selected
            .and_then(|index| snapshot.project.ligatures.get(index))
            .cloned();
        (summaries, selected_ligature, units_per_em, ascender)
    };

    let sequence_placeholder = t(language, "ligature-sequence-placeholder");
    let focus = state.update(cx, |state, cx| {
        state
            .ligature_sequence_focus
            .get_or_insert_with(|| cx.focus_handle())
            .clone()
    });

    div()
        .flex()
        .flex_col()
        .gap_2()
        .p_2()
        .w_full()
        .child(ligature_list(state, &summaries, selected, language, theme))
        .child(text_field(
            state,
            FieldSpec {
                selector: "ligature-sequence",
                value: sequence,
                placeholder: sequence_placeholder,
                focus,
                getter: Box::new(|state: &AppState| state.ligature_sequence.clone()),
                setter: Box::new(|state: &mut AppState, value: String| {
                    state.ligature_sequence = value;
                }) as FieldSetter,
            },
            theme,
            window,
            cx,
        ))
        .child(action_row(state, language, theme))
        .child(selected_glyph(
            selected_ligature.as_ref(),
            units_per_em,
            ascender,
            theme,
        ))
}

/// Лёгкие данные лигатуры для списка: имя и символы-компоненты.
struct LigatureSummary {
    /// Имя лигатуры.
    name: String,
    /// Символы, из которых собрана лигатура.
    components: String,
}

/// Список лигатур проекта.
fn ligature_list(
    state: &Entity<AppState>,
    summaries: &[LigatureSummary],
    selected: Option<usize>,
    language: fontlord_core::document::Language,
    theme: Theme,
) -> impl IntoElement {
    let mut list = div().flex().flex_col().gap_1().w_full();
    if summaries.is_empty() {
        return list.child(
            div()
                .text_sm()
                .text_color(theme.text_muted)
                .child(t(language, "ligature-empty")),
        );
    }
    for (index, summary) in summaries.iter().enumerate() {
        let state = state.clone();
        let is_selected = selected == Some(index);
        list = list.child(
            div()
                .id(SharedString::from(format!("ligature-{index}")))
                .debug_selector(move || format!("ligature-{index}"))
                .w_full()
                .px_2()
                .py_1()
                .flex()
                .items_center()
                .justify_between()
                .rounded_sm()
                .border_1()
                .border_color(theme.border)
                .bg(if is_selected {
                    theme.accent
                } else {
                    theme.elevated
                })
                .text_sm()
                .text_color(theme.text)
                .cursor_pointer()
                .on_click(move |_, window, cx| {
                    state.update(cx, |state, _| state.selected_ligature = Some(index));
                    window.refresh();
                })
                .child(summary.name.clone())
                .child(summary.components.clone()),
        );
    }
    list
}

/// Кнопки «создать» и «удалить».
fn action_row(
    state: &Entity<AppState>,
    language: fontlord_core::document::Language,
    theme: Theme,
) -> impl IntoElement {
    div()
        .flex()
        .flex_row()
        .gap_1()
        .w_full()
        .child(action_button(
            state,
            "ligature-create",
            t(language, "ligature-create"),
            theme,
            Box::new(|state: &mut AppState| {
                let sequence: Vec<char> = state.ligature_sequence.chars().collect();
                let Some(first) = sequence.first().copied() else {
                    return;
                };
                let name = format!("liga_{}", sequence.iter().collect::<String>());
                let mut glyph = Glyph::new(first);
                glyph.name = name.clone();
                state.project.ligatures.push(Ligature {
                    name,
                    components: sequence,
                    glyph,
                });
                state.selected_ligature = Some(state.project.ligatures.len().saturating_sub(1));
            }),
        ))
        .child(action_button(
            state,
            "ligature-delete",
            t(language, "ligature-delete"),
            theme,
            Box::new(|state: &mut AppState| {
                let Some(index) = state.selected_ligature else {
                    return;
                };
                if index < state.project.ligatures.len() {
                    state.project.ligatures.remove(index);
                }
                state.selected_ligature = None;
            }),
        ))
}

/// Кнопка действия панели.
fn action_button(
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
        .on_click(move |_, window, cx| {
            state.update(cx, |state, _| action(state));
            window.refresh();
        })
        .child(label)
}

/// Глиф выбранной лигатуры.
fn selected_glyph(
    ligature: Option<&Ligature>,
    units_per_em: u16,
    ascender: i16,
    theme: Theme,
) -> impl IntoElement {
    let Some(ligature) = ligature else {
        return div();
    };
    div()
        .flex()
        .flex_col()
        .gap_1()
        .w_full()
        .child(
            div()
                .text_sm()
                .text_color(theme.text_muted)
                .child(ligature.name.clone()),
        )
        .child(glyph_canvas(
            &ligature.glyph,
            units_per_em,
            ascender,
            LIGATURE_PREVIEW_PT,
            theme,
        ))
}
