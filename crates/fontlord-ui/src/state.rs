//! Состояние приложения: проект, инструмент, выделение, история правок.
//!
//! Состояние хранится в одной `Entity<AppState>`, поэтому панели интерфейса
//! (в том числе вынесенные в отдельные окна) работают с одними и теми же
//! данными.

use fontlord_core::document::{
    Element, ElementId, ElementKind, Glyph, Language, Project, Settings, ThemeKind,
};
use fontlord_core::editing::selection::{self, Selection};
use fontlord_core::geometry::{Path, Point};
use fontlord_core::history::History;
use fontlord_core::tools::{OptimizationMode, Tool, ToolState};
use gpui::FocusHandle;

/// Масштаб холста по умолчанию (пикселей на единицу шрифта).
const DEFAULT_ZOOM: f32 = 0.4;

/// Состояние приложения.
pub struct AppState {
    /// Текущий проект шрифта.
    pub project: Project,
    /// Счётчик идентификаторов элементов.
    pub next_element_id: u64,
    /// Активный инструмент и настройки кисти.
    pub tool: ToolState,
    /// Выделенные элементы текущего глифа.
    pub selection: Selection,
    /// Символ открытого глифа.
    pub current_glyph: char,
    /// Открытые вкладки глифов (в порядке открытия).
    pub open_tabs: Vec<char>,
    /// Точки текущего росчерка кисти.
    pub brush_points: Vec<Point>,
    /// Элементы, скопированные в буфер обмена.
    pub clipboard: Vec<Element>,
    /// История правок текущего глифа.
    history: Option<History<Glyph>>,
    /// Язык интерфейса.
    pub language: Language,
    /// Тема оформления.
    pub theme: ThemeKind,
    /// Текст последнего уведомления (тоста).
    pub toast: Option<String>,
    /// Путь к файлу проекта, если он был сохранён.
    pub project_path: Option<std::path::PathBuf>,
    /// Текст поиска глифа (панель выбора глифа).
    pub glyph_search: String,
    /// Открыт ли список блоков Unicode.
    pub glyph_blocks_open: bool,
    /// Индекс выбранного блока Unicode в таблице блоков.
    pub glyph_block: usize,
    /// Текст строки превью.
    pub preview_text: String,
    /// Размер превью в пунктах (текст поля ввода).
    pub preview_size: String,
    /// Ширина кисти (текст поля ввода).
    pub brush_width: String,
    /// Сглаживание кисти (текст поля ввода).
    pub brush_smoothing: String,
    /// Последовательность символов новой лигатуры.
    pub ligature_sequence: String,
    /// Индекс выбранной лигатуры в списке проекта.
    pub selected_ligature: Option<usize>,
    /// Фокус поля поиска глифа.
    pub glyph_search_focus: Option<FocusHandle>,
    /// Фокус поля текста превью.
    pub preview_text_focus: Option<FocusHandle>,
    /// Фокус поля размера превью.
    pub preview_size_focus: Option<FocusHandle>,
    /// Фокус поля ширины кисти.
    pub brush_width_focus: Option<FocusHandle>,
    /// Фокус поля сглаживания кисти.
    pub brush_smoothing_focus: Option<FocusHandle>,
    /// Фокус поля последовательности лигатуры.
    pub ligature_sequence_focus: Option<FocusHandle>,
    /// Виден ли курсор в активном текстовом поле (мигание).
    pub caret_visible: bool,
    /// Фокус холста рисования.
    pub canvas_focus: Option<FocusHandle>,
    /// Масштаб холста: пикселей на единицу шрифта.
    pub zoom: f32,
    /// Смещение вида холста в единицах шрифта (левый нижний угол холста).
    pub pan: Point,
    /// Показывать ли направляющие линии на холсте.
    pub show_guidelines: bool,
    /// Занято ли приложение долгой операцией (сборка или импорт шрифта).
    pub busy: bool,
    /// Локализованная подпись текущей долгой операции (показывается в статус-баре).
    pub busy_label: Option<String>,
    /// Режим оптимизации росчерка кисти.
    pub optimization: OptimizationMode,
    /// Выбранный диапазон кодов Unicode (начало и конец включительно).
    pub glyph_range: Option<(u32, u32)>,
    /// Страница показа диапазона Unicode.
    pub glyph_range_page: usize,
    /// Инструмент, над которым наведён курсор (для подсказки с названием).
    pub hovered_tool: Option<Tool>,
    /// Счётчик изменений содержимого глифа.
    ///
    /// Увеличивается при любой правке контуров. По нему холст понимает, что
    /// перестроенные пути устарели, и не пересчитывает их заново на каждом
    /// кадре.
    pub content_revision: u64,
    /// Изменилось ли содержимое глифа в текущем перетаскивании.
    ///
    /// Флаг нужен, чтобы не писать в историю лишний снимок, когда
    /// пользователь просто кликнул, не перетащив объект.
    edit_changed: bool,
}

impl Default for AppState {
    fn default() -> Self {
        Self::new()
    }
}

impl AppState {
    /// Создаёт пустое состояние с одним глифом «A».
    pub fn new() -> Self {
        let mut project = Project::default();
        project.glyph_mut_or_create('A');
        Self {
            project,
            next_element_id: 1,
            tool: ToolState::default(),
            selection: Selection::new(),
            current_glyph: 'A',
            open_tabs: vec!['A'],
            brush_points: Vec::new(),
            clipboard: Vec::new(),
            history: None,
            language: Language::English,
            theme: ThemeKind::System,
            toast: None,
            project_path: None,
            glyph_search: String::new(),
            glyph_blocks_open: false,
            glyph_block: 0,
            preview_text: "Hamburgefonstiv".to_string(),
            preview_size: "24".to_string(),
            brush_width: "40".to_string(),
            brush_smoothing: "2".to_string(),
            ligature_sequence: String::new(),
            selected_ligature: None,
            glyph_search_focus: None,
            preview_text_focus: None,
            preview_size_focus: None,
            brush_width_focus: None,
            brush_smoothing_focus: None,
            ligature_sequence_focus: None,
            caret_visible: true,
            canvas_focus: None,
            zoom: DEFAULT_ZOOM,
            pan: Point::new(0.0, 0.0),
            show_guidelines: true,
            busy: false,
            busy_label: None,
            optimization: OptimizationMode::default(),
            glyph_range: None,
            glyph_range_page: 0,
            hovered_tool: None,
            content_revision: 0,
            edit_changed: false,
        }
    }

    /// Текущий глиф (только чтение).
    pub fn current_glyph(&self) -> Option<&Glyph> {
        self.project.glyph(self.current_glyph)
    }

    /// Снимок текущего глифа (для истории правок).
    fn current_glyph_snapshot(&self) -> Option<Glyph> {
        self.current_glyph().cloned()
    }

    /// Открывает глиф по символу, создавая его при необходимости.
    pub fn open_glyph(&mut self, codepoint: char) {
        self.current_glyph = codepoint;
        self.project.glyph_mut_or_create(codepoint);
        if !self.open_tabs.contains(&codepoint) {
            self.open_tabs.push(codepoint);
        }
        self.selection.clear();
        self.brush_points.clear();
        self.history = None;
    }

    /// Устанавливает активный инструмент.
    pub fn set_tool(&mut self, tool: Tool) {
        self.tool.active = tool;
        self.brush_points.clear();
    }

    /// Добавляет элемент в текущий глиф и записывает его в историю.
    pub fn add_element(&mut self, kind: ElementKind, path: Path) {
        if path.is_empty() {
            return;
        }
        let Some(before) = self.current_glyph_snapshot() else {
            return;
        };
        self.push_history_snapshot(before);

        let codepoint = self.current_glyph;
        let next_id = &mut self.next_element_id;
        let glyph = self.project.glyph_mut_or_create(codepoint);
        if let Some(id) = glyph.add_element(kind, path, next_id) {
            self.selection.select_only(id);
        }
        self.content_revision += 1;
        self.record_current_state();
    }

    /// Сохраняет снимок текущего глифа в истории (вызывать ДО изменения).
    pub fn push_history(&mut self, glyph: &Glyph) {
        let snapshot = glyph.clone();
        self.push_history_snapshot(snapshot);
    }

    /// Записывает текущее состояние глифа в историю (после изменения).
    fn record_current_state(&mut self) {
        if let Some(snapshot) = self.current_glyph_snapshot() {
            self.push_history_snapshot(snapshot);
        }
    }

    /// Сохраняет готовый снимок в истории.
    fn push_history_snapshot(&mut self, snapshot: Glyph) {
        match &mut self.history {
            Some(history) => history.push(snapshot),
            None => self.history = Some(History::new(snapshot)),
        }
    }

    /// Отменяет последнее изменение текущего глифа.
    pub fn undo(&mut self) -> bool {
        let Some(history) = &mut self.history else {
            return false;
        };
        if !history.undo() {
            return false;
        }
        let snapshot = history.current().clone();
        self.apply_snapshot(snapshot);
        true
    }

    /// Возвращает отменённое изменение.
    pub fn redo(&mut self) -> bool {
        let Some(history) = &mut self.history else {
            return false;
        };
        if !history.redo() {
            return false;
        }
        let snapshot = history.current().clone();
        self.apply_snapshot(snapshot);
        true
    }

    /// Повторяет последнее действие.
    pub fn repeat(&mut self) -> bool {
        let Some(history) = &mut self.history else {
            return false;
        };
        if !history.repeat() {
            return false;
        }
        let snapshot = history.current().clone();
        self.apply_snapshot(snapshot);
        true
    }

    /// Можно ли отменить последнее изменение.
    pub fn can_undo(&self) -> bool {
        self.history
            .as_ref()
            .is_some_and(|history| history.can_undo())
    }

    /// Можно ли вернуть отменённое изменение.
    pub fn can_redo(&self) -> bool {
        self.history
            .as_ref()
            .is_some_and(|history| history.can_redo())
    }

    /// Удаляет выделенные элементы.
    pub fn delete_selection(&mut self) {
        if self.selection.is_empty() {
            return;
        }
        let ids = self.selection.ids().to_vec();
        let Some(before) = self.current_glyph_snapshot() else {
            return;
        };
        self.push_history_snapshot(before);

        let codepoint = self.current_glyph;
        let glyph = self.project.glyph_mut_or_create(codepoint);
        selection::delete_elements(glyph, &ids);
        self.selection.clear();
        self.content_revision += 1;
        self.record_current_state();
    }

    /// Копирует выделенные элементы в буфер обмена.
    pub fn copy_selection(&mut self) {
        let Some(glyph) = self.current_glyph() else {
            return;
        };
        self.clipboard = selection::copy_elements(glyph, self.selection.ids());
    }

    /// Вырезает выделенные элементы в буфер обмена.
    pub fn cut_selection(&mut self) {
        self.copy_selection();
        self.delete_selection();
    }

    /// Вставляет элементы из буфера обмена со сдвигом на 20 единиц.
    pub fn paste(&mut self) {
        if self.clipboard.is_empty() {
            return;
        }
        let elements = self.clipboard.clone();
        let Some(before) = self.current_glyph_snapshot() else {
            return;
        };
        self.push_history_snapshot(before);

        let codepoint = self.current_glyph;
        let next_id = &mut self.next_element_id;
        let glyph = self.project.glyph_mut_or_create(codepoint);
        let inserted = selection::paste_elements(glyph, elements, Point::new(20.0, 20.0), next_id);
        self.content_revision += 1;
        self.selection.clear();
        for id in inserted {
            self.selection.add(id);
        }
        self.record_current_state();
    }

    /// Выделяет все элементы текущего глифа.
    pub fn select_all(&mut self) {
        if let Some(glyph) = self.current_glyph() {
            self.selection = selection::select_all(glyph);
        }
    }

    /// Начинает перетаскивание: записывает снимок глифа в историю.
    ///
    /// Снимок записывается один раз на всё перетаскивание, а не на каждое
    /// движение мыши: иначе история забивается пиксельными шагами, а
    /// перерисовка глифа становится дороже с каждым кадром.
    pub fn begin_edit(&mut self) {
        if let Some(before) = self.current_glyph_snapshot() {
            self.push_history_snapshot(before);
        }
        self.edit_changed = false;
    }

    /// Отмечает, что содержимое глифа изменилось в текущем перетаскивании.
    pub fn note_edit_changed(&mut self) {
        self.edit_changed = true;
    }

    /// Завершает перетаскивание: записывает итоговое состояние в историю.
    ///
    /// Если содержимое не менялось (обычный клик), лишний снимок не пишется.
    pub fn end_edit(&mut self) {
        if self.edit_changed {
            self.record_current_state();
        }
        self.edit_changed = false;
    }

    /// Перемещает выделенные элементы на вектор.
    pub fn move_selection(&mut self, delta: Point) {
        if self.selection.is_empty() || delta.length() < f32::EPSILON {
            return;
        }
        let ids = self.selection.ids().to_vec();
        let Some(before) = self.current_glyph_snapshot() else {
            return;
        };
        self.push_history_snapshot(before);

        let codepoint = self.current_glyph;
        let glyph = self.project.glyph_mut_or_create(codepoint);
        selection::move_elements(glyph, &ids, delta);
        self.content_revision += 1;
        self.record_current_state();
    }

    /// Перемещает выделенные элементы без записи в историю.
    ///
    /// Используется во время перетаскивания: снимки в историю пишутся
    /// один раз при начале и один раз при конце перетаскивания.
    pub fn move_selection_quietly(&mut self, delta: Point) {
        if self.selection.is_empty() || delta.length() < f32::EPSILON {
            return;
        }
        self.edit_changed = true;
        let ids = self.selection.ids().to_vec();
        let codepoint = self.current_glyph;
        let glyph = self.project.glyph_mut_or_create(codepoint);
        selection::move_elements(glyph, &ids, delta);
        self.content_revision += 1;
    }

    /// Применяет снимок состояния к текущему глифу.
    fn apply_snapshot(&mut self, snapshot: Glyph) {
        let codepoint = self.current_glyph;
        let glyph = self.project.glyph_mut_or_create(codepoint);
        *glyph = snapshot;
        self.selection.clear();
        self.content_revision += 1;
    }

    /// Показывает уведомление в интерфейсе.
    pub fn notify(&mut self, message: impl Into<String>) {
        self.toast = Some(message.into());
    }

    /// Отмечает начало или конец долгой операции.
    ///
    /// `label` — локализованная подпись операции для статус-бара; `None`
    /// означает, что операция закончилась.
    pub fn set_busy(&mut self, label: Option<String>) {
        self.busy = label.is_some();
        self.busy_label = label;
    }

    /// Настройки проекта, отражающие состояние интерфейса.
    pub fn settings(&self) -> Settings {
        Settings {
            theme: self.theme,
            language: self.language,
        }
    }

    /// Сфокусировано ли одно из текстовых полей.
    pub fn is_text_field_focused(&self, handle: &FocusHandle) -> bool {
        [
            self.glyph_search_focus.as_ref(),
            self.preview_text_focus.as_ref(),
            self.preview_size_focus.as_ref(),
            self.brush_width_focus.as_ref(),
            self.brush_smoothing_focus.as_ref(),
            self.ligature_sequence_focus.as_ref(),
        ]
        .into_iter()
        .flatten()
        .any(|focus| focus == handle)
    }

    /// Следующий свободный идентификатор элемента.
    pub fn next_id(&mut self) -> ElementId {
        ElementId::next(&mut self.next_element_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fontlord_core::tools::shapes::rectangle;

    #[test]
    fn new_state_has_one_glyph() {
        let state = AppState::new();
        assert_eq!(state.open_tabs, vec!['A']);
        assert!(state.current_glyph().is_some());
    }

    #[test]
    fn adding_element_adds_to_current_glyph() {
        let mut state = AppState::new();
        let path = rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        state.add_element(ElementKind::Brush, path);
        let glyph = state.current_glyph().expect("глиф есть");
        assert_eq!(glyph.elements.len(), 1);
        assert_eq!(state.selection.len(), 1);
    }

    #[test]
    fn undo_and_redo_restore_glyph_state() {
        let mut state = AppState::new();
        let path = rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        state.add_element(ElementKind::Brush, path);
        assert_eq!(state.current_glyph().expect("глиф").elements.len(), 1);
        assert!(state.undo());
        assert_eq!(state.current_glyph().expect("глиф").elements.len(), 0);
        assert!(state.redo());
        assert_eq!(state.current_glyph().expect("глиф").elements.len(), 1);
    }

    #[test]
    fn copy_and_paste_duplicate_elements() {
        let mut state = AppState::new();
        let path = rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        state.add_element(ElementKind::Brush, path);
        state.copy_selection();
        state.paste();
        assert_eq!(state.current_glyph().expect("глиф").elements.len(), 2);
    }

    #[test]
    fn delete_removes_selected_elements() {
        let mut state = AppState::new();
        let path = rectangle(Point::new(0.0, 0.0), Point::new(100.0, 100.0));
        state.add_element(ElementKind::Brush, path);
        state.delete_selection();
        assert_eq!(state.current_glyph().expect("глиф").elements.len(), 0);
    }

    #[test]
    fn empty_path_is_not_added() {
        let mut state = AppState::new();
        state.add_element(ElementKind::Brush, Path::new());
        assert_eq!(state.current_glyph().expect("глиф").elements.len(), 0);
    }
}
