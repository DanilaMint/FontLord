//! Headless-тесты панелей интерфейса: отрисовка, выбор инструмента, поиск глифа.

use fontlord_ui::dock::PanelId;
use fontlord_ui::panels::glyph_picker::{UNICODE_BLOCKS, find_block, search_symbol};
use fontlord_ui::state::AppState;
use gpui::prelude::*;
use gpui::{Context, Entity, IntoElement, Render, TestAppContext, VisualTestContext};

/// Корень тестового окна: отрисовывает одну панель.
struct PanelView {
    state: Entity<AppState>,
    panel: PanelId,
}

impl Render for PanelView {
    fn render(&mut self, window: &mut gpui::Window, cx: &mut Context<Self>) -> impl IntoElement {
        fontlord_ui::panels::render_panel(self.panel, &self.state, window, cx)
    }
}

/// Панели, которые проверяются отрисовкой.
const PANELS: [PanelId; 4] = [
    PanelId::Tools,
    PanelId::GlyphPicker,
    PanelId::Preview,
    PanelId::Ligatures,
];

#[gpui::test]
fn panels_render_without_panic(cx: &mut TestAppContext) {
    for panel in PANELS {
        let _window = cx.add_window(|_, cx| {
            let state = cx.new(|_| AppState::new());
            PanelView { state, panel }
        });
        cx.run_until_parked();
    }
}

#[gpui::test]
fn clicking_tool_button_switches_active_tool(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|_| AppState::new());
        PanelView {
            state,
            panel: PanelId::Tools,
        }
    });

    let state = view.read_with(cx, |view: &PanelView, _| view.state.clone());
    cx.run_until_parked();

    let bounds = cx
        .debug_bounds("tool-brush")
        .expect("кнопка кисти должна быть на экране");
    let position = bounds.center();
    cx.simulate_click(position, gpui::Modifiers::none());
    cx.run_until_parked();

    state.update(cx, |state, _| {
        assert_eq!(state.tool.active, fontlord_core::tools::Tool::Brush);
    });
}

#[gpui::test]
fn typing_in_search_field_updates_state(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|_| AppState::new());
        PanelView {
            state,
            panel: PanelId::GlyphPicker,
        }
    });

    let state = view.read_with(cx, |view: &PanelView, _| view.state.clone());
    cx.run_until_parked();

    let bounds = cx
        .debug_bounds("glyph-search-field")
        .expect("поле поиска должно быть на экране");
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_input("0041");
    cx.run_until_parked();

    state.update(cx, |state, _| {
        assert_eq!(state.glyph_search, "0041");
    });
}

#[gpui::test]
fn typing_word_in_preview_field_updates_state(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|_| AppState::new());
        PanelView {
            state,
            panel: PanelId::Preview,
        }
    });

    let state = view.read_with(cx, |view: &PanelView, _| view.state.clone());
    cx.run_until_parked();

    let bounds = cx
        .debug_bounds("preview-text-field")
        .expect("поле превью должно быть на экране");
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    cx.simulate_input("Привет");
    cx.run_until_parked();

    state.update(cx, |state, _| {
        assert!(
            state.preview_text.ends_with("Привет"),
            "введённое слово должно попасть в поле: {:?}",
            state.preview_text
        );
    });
}

#[gpui::test]
fn focused_field_shows_caret(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|_| AppState::new());
        PanelView {
            state,
            panel: PanelId::Preview,
        }
    });

    let state = view.read_with(cx, |view: &PanelView, _| view.state.clone());
    cx.run_until_parked();

    let bounds = cx
        .debug_bounds("preview-text-field")
        .expect("поле превью должно быть на экране");
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    cx.run_until_parked();

    // Мигание выключаем: тест проверяет само наличие курсора.
    state.update(cx, |state, _| state.caret_visible = true);
    cx.update(|window, cx| {
        let _ = window.draw(cx);
    });
    assert!(
        cx.debug_bounds("preview-text-caret").is_some(),
        "у сфокусированного поля должен быть курсор"
    );
}

#[gpui::test]
fn creating_ligature_adds_it_to_project(cx: &mut TestAppContext) {
    let (view, cx) = cx.add_window_view(|_, cx| {
        let state = cx.new(|_| AppState::new());
        PanelView {
            state,
            panel: PanelId::Ligatures,
        }
    });

    let state = view.read_with(cx, |view: &PanelView, _| view.state.clone());
    state.update(cx, |state, _| {
        state.ligature_sequence = "fi".to_string();
    });
    cx.run_until_parked();

    let bounds = cx
        .debug_bounds("ligature-create")
        .expect("кнопка создания лигатуры должна быть на экране");
    cx.simulate_click(bounds.center(), gpui::Modifiers::none());
    cx.run_until_parked();

    state.update(cx, |state, _| {
        assert_eq!(state.project.ligatures.len(), 1);
        assert_eq!(state.project.ligatures[0].name, "liga_fi");
        assert_eq!(state.project.ligatures[0].components, vec!['f', 'i']);
    });
}

#[gpui::test]
fn search_finds_symbol_by_unicode_code(_cx: &mut TestAppContext) {
    assert_eq!(search_symbol("0041"), Some('A'));
    assert_eq!(search_symbol("U+0041"), Some('A'));
    assert_eq!(search_symbol("0410"), Some('А'));
    assert_eq!(search_symbol(""), None);
}

#[gpui::test]
fn search_finds_symbol_by_block_name(_cx: &mut TestAppContext) {
    assert_eq!(find_block("cyrillic"), Some(6));
    let greek = search_symbol("Greek").expect("символ греческого блока");
    assert_eq!(greek as u32, 0x0370);
}

#[gpui::test]
fn unicode_blocks_contain_expected_ranges(_cx: &mut TestAppContext) {
    let basic_latin = UNICODE_BLOCKS
        .iter()
        .find(|block| block.name == "Basic Latin")
        .expect("блок Basic Latin есть");
    assert_eq!(basic_latin.start, 0x0000);
    assert_eq!(basic_latin.end, 0x007F);

    let cyrillic = UNICODE_BLOCKS
        .iter()
        .find(|block| block.name == "Cyrillic")
        .expect("блок Cyrillic есть");
    assert_eq!(cyrillic.start, 0x0400);
    assert_eq!(cyrillic.end, 0x04FF);

    let cjk = UNICODE_BLOCKS
        .iter()
        .find(|block| block.name == "CJK Unified Ideographs")
        .expect("блок CJK есть");
    assert_eq!(cjk.start, 0x4E00);
    assert_eq!(cjk.end, 0x9FFF);
}

#[gpui::test]
fn visual_context_is_available(cx: &mut TestAppContext) {
    // Проверка, что визуальный контекст панели создаётся без ошибок.
    let mut context = VisualTestContext::from_window(
        cx.add_window(|_, cx| {
            let state = cx.new(|_| AppState::new());
            PanelView {
                state,
                panel: PanelId::Preview,
            }
        })
        .into(),
        cx,
    );
    context.run_until_parked();
    assert!(context.debug_bounds("preview-text-field").is_some());
}
