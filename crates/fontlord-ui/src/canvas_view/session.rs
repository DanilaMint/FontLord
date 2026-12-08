//! Непостоянное состояние взаимодействия с холстом.
//!
//! Состояние живёт в потоке, а не в [`AppState`]: оно описывает текущий жест
//! мыши и не должно попадать в историю правок.

use std::cell::RefCell;
use std::collections::HashMap;

use gpui::{Path as GpuiPath, Pixels};

use fontlord_core::document::ElementId;
use fontlord_core::geometry::{Path, Point};

use super::tools_logic::{TransformHandle, ViewTransform};

/// Исходное состояние выделенных элементов перед трансформацией.
///
/// Хранится, чтобы жест можно было пересчитывать целиком: смена режима
/// (Shift) посреди перетаскивания не искажает результат.
#[derive(Clone, Debug)]
pub struct TransformOrigin {
    /// Пути выделенных элементов до трансформации.
    pub paths: Vec<(ElementId, Path)>,
}

/// Действие, начатое мышью на холсте.
#[derive(Clone, Debug)]
pub enum CanvasAction {
    /// Ничего не происходит.
    Idle,
    /// Панорамирование холста (средняя кнопка мыши).
    Pan {
        /// Последняя позиция мыши в единицах шрифта.
        last: Point,
    },
    /// Рисование примитива «резинкой».
    Draw {
        /// Точка нажатия.
        from: Point,
        /// Текущая позиция мыши.
        to: Point,
    },
    /// Перемещение выделенных элементов.
    MoveSelection {
        /// Последняя позиция мыши в единицах шрифта.
        last: Point,
    },
    /// Перемещение опорной точки кривой.
    MoveNode {
        /// Элемент, у которого перетаскивается узел.
        element: ElementId,
        /// Номер контура внутри элемента.
        contour: usize,
        /// Номер узла внутри контура.
        node: usize,
        /// Последняя позиция мыши в единицах шрифта.
        last: Point,
    },
    /// «Резиковая» рамка выделения.
    RubberBand {
        /// Точка нажатия.
        from: Point,
        /// Текущая позиция мыши.
        to: Point,
    },
    /// Масштабирование выделения маркером рамки трансформации.
    TransformScale {
        /// Перетаскиваемый маркер.
        handle: TransformHandle,
        /// Неподвижная точка отсчёта (противоположный угол или середина стороны).
        anchor: Point,
        /// Исходное положение маркера.
        origin: Point,
        /// Исходное состояние выделения.
        original: TransformOrigin,
    },
    /// Поворот выделения вокруг центра рамки.
    TransformRotate {
        /// Центр вращения.
        center: Point,
        /// Исходное состояние выделения.
        original: TransformOrigin,
        /// Угол указателя в начале жеста.
        start_angle: f32,
    },
}

/// Ключ кэша тесселированных путей холста.
///
/// Кэш действителен, пока не изменились содержимое глифа (счётчик правок и
/// открытый символ) и вид холста (зум, панорама, положение и размер).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathCacheKey {
    /// Счётчик изменений содержимого глифа.
    pub content_revision: u64,
    /// Открытый глиф.
    pub glyph: char,
    /// Текущий вид холста.
    pub transform: ViewTransform,
}

/// Тесселированный путь элемента вместе с отпечатком его содержимого.
#[derive(Clone, Debug)]
struct CachedPath {
    /// Отпечаток содержимого пути в единицах шрифта.
    content_hash: u64,
    /// Готовый путь в экранных координатах.
    path: GpuiPath<Pixels>,
}

/// Кэш тесселированных экранных путей элементов глифа.
///
/// GPUI тесселирует контуры (превращает их в треугольники) при построении
/// пути, поэтому готовые пути переиспользуются между кадрами: заново они
/// строятся только при изменении содержимого глифа или вида холста.
#[derive(Clone, Debug, Default)]
pub struct PathCache {
    /// Ключ, для которого собраны пути.
    key: Option<PathCacheKey>,
    /// Пути по идентификаторам элементов.
    paths: HashMap<ElementId, CachedPath>,
}

impl PathCache {
    /// Готовый экранный путь элемента.
    ///
    /// Путь берётся из кэша, если совпадают ключ и отпечаток содержимого
    /// контура; иначе он строится заново и кладётся в кэш.
    pub fn get_or_build(
        &mut self,
        key: PathCacheKey,
        id: ElementId,
        content_hash: u64,
        build: impl FnOnce() -> Option<GpuiPath<Pixels>>,
    ) -> Option<GpuiPath<Pixels>> {
        if self.key != Some(key) {
            self.key = Some(key);
            self.paths.clear();
        }
        if let Some(cached) = self.paths.get(&id)
            && cached.content_hash == content_hash
        {
            return Some(cached.path.clone());
        }
        let path = build()?;
        self.paths.insert(
            id,
            CachedPath {
                content_hash,
                path: path.clone(),
            },
        );
        Some(path)
    }

    /// Оставляет в кэше только перечисленные элементы.
    ///
    /// Нужен, чтобы кэш не разрастался при удалении элементов глифа.
    pub fn retain_only(&mut self, ids: &std::collections::HashSet<ElementId>) {
        self.paths.retain(|id, _| ids.contains(id));
    }
}

/// Кэш предпросмотра росчерка кисти.
///
/// Живой предпросмотр строится из всех точек росчерка, а сам росчерок
/// меняется на каждом кадре. Без кэша контур перестраивался бы постоянно
/// (поиск самопересечений и тесселяция — самая дорогая часть отрисовки),
/// поэтому фигура пересобирается не чаще заданного интервала.
#[derive(Clone, Debug, Default)]
pub struct PreviewCache {
    /// Число точек в последней собранной фигуре.
    points: usize,
    /// Параметры последней собранной фигуры.
    params: Option<PreviewParams>,
    /// Время последней сборки.
    built_at: Option<std::time::Instant>,
    /// Собранная фигура.
    path: Option<Path>,
}

/// Параметры предпросмотра, при которых фигура собиралась в последний раз.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PreviewParams {
    /// Режим оптимизации.
    pub mode: fontlord_core::tools::OptimizationMode,
    /// Ширина кисти.
    pub width: f32,
    /// Сглаживание ввода.
    pub smoothing: u32,
    /// Размер пикселя экрана в единицах шрифта.
    pub pixel_size: f32,
}

impl PreviewCache {
    /// Нужно ли пересобирать фигуру предпросмотра.
    ///
    /// Фигура пересобирается, если изменились параметры, изменилось число
    /// точек или прошло достаточно времени с прошлой сборки.
    pub fn needs_rebuild(
        &self,
        points: usize,
        params: PreviewParams,
        min_interval: std::time::Duration,
    ) -> bool {
        if self.params != Some(params) {
            return true;
        }
        // Главное ограничение — интервал: пока прошло мало времени, фигура
        // не пересобирается, даже если пришла новая точка.
        match self.built_at {
            Some(built_at) if built_at.elapsed() < min_interval => return false,
            _ => {}
        }
        points != self.points
    }

    /// Запоминает собранную фигуру предпросмотра.
    pub fn store(&mut self, points: usize, params: PreviewParams, path: Path) {
        self.points = points;
        self.params = Some(params);
        self.built_at = Some(std::time::Instant::now());
        self.path = Some(path);
    }

    /// Последняя собранная фигура.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_ref()
    }
}

/// Состояние взаимодействия с холстом.
#[derive(Clone, Debug)]
pub struct CanvasSession {
    /// Текущее действие мыши.
    pub action: CanvasAction,
    /// Границы холста в окне: левый верхний угол и размер.
    pub bounds: Option<(Point, f32, f32)>,
    /// Последняя позиция мыши в экранных координатах окна.
    pub last_mouse: Option<Point>,
    /// Кэш тесселированных экранных путей элементов глифа.
    pub path_cache: PathCache,
    /// Кэш фигуры предпросмотра росчерка.
    pub preview_cache: PreviewCache,
}

impl CanvasSession {
    /// Новое пустое состояние.
    pub fn new() -> Self {
        Self {
            action: CanvasAction::Idle,
            bounds: None,
            last_mouse: None,
            path_cache: PathCache::default(),
            preview_cache: PreviewCache::default(),
        }
    }
}

impl Default for CanvasSession {
    fn default() -> Self {
        Self::new()
    }
}

thread_local! {
    static SESSION: RefCell<CanvasSession> = RefCell::new(CanvasSession::new());
}

/// Выполняет действие над состоянием взаимодействия с холстом.
pub fn with_session<R>(action: impl FnOnce(&mut CanvasSession) -> R) -> R {
    SESSION.with(|cell| action(&mut cell.borrow_mut()))
}

/// Сбрасывает текущее действие мыши.
pub fn reset_action() {
    with_session(|session| session.action = CanvasAction::Idle);
}

/// Запоминает последнюю позицию мыши в экранных координатах окна.
pub fn set_last_mouse(point: Point) {
    with_session(|session| session.last_mouse = Some(point));
}

/// Последняя позиция мыши в экранных координатах окна.
pub fn last_mouse() -> Option<Point> {
    with_session(|session| session.last_mouse)
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashSet;

    use gpui::px;

    use super::*;
    use crate::canvas_view::tools_logic::ViewTransform;

    /// Ключ кэша для заданного вида.
    fn key(zoom: f32, revision: u64) -> PathCacheKey {
        PathCacheKey {
            content_revision: revision,
            glyph: 'A',
            transform: ViewTransform::new(
                zoom,
                Point::new(0.0, 0.0),
                Point::new(0.0, 0.0),
                800.0,
                600.0,
            ),
        }
    }

    /// Простой треугольник как путь GPUI.
    fn triangle() -> GpuiPath<Pixels> {
        let mut builder = gpui::PathBuilder::default();
        builder.move_to(gpui::point(px(0.0), px(0.0)));
        builder.line_to(gpui::point(px(10.0), px(0.0)));
        builder.line_to(gpui::point(px(0.0), px(10.0)));
        builder.close();
        builder.build().expect("путь строится")
    }

    /// Повторный запрос с тем же ключом и содержимым не перестраивает путь.
    #[test]
    fn cache_hit_reuses_path() {
        let mut cache = PathCache::default();
        let id = ElementId(1);
        let builds = Cell::new(0u32);
        let build = || {
            builds.set(builds.get() + 1);
            Some(triangle())
        };
        assert!(cache.get_or_build(key(1.0, 0), id, 42, build).is_some());
        assert!(cache.get_or_build(key(1.0, 0), id, 42, build).is_some());
        assert_eq!(builds.get(), 1, "путь построен один раз");
    }

    /// Изменившееся содержимое контура перестраивает путь.
    #[test]
    fn changed_content_rebuilds_path() {
        let mut cache = PathCache::default();
        let id = ElementId(1);
        let builds = Cell::new(0u32);
        let build = || {
            builds.set(builds.get() + 1);
            Some(triangle())
        };
        assert!(cache.get_or_build(key(1.0, 0), id, 42, build).is_some());
        assert!(cache.get_or_build(key(1.0, 0), id, 43, build).is_some());
        assert_eq!(builds.get(), 2, "путь перестроен после правки контура");
    }

    /// Смена вида холста очищает кэш.
    #[test]
    fn changed_view_clears_cache() {
        let mut cache = PathCache::default();
        let id = ElementId(1);
        let builds = Cell::new(0u32);
        let build = || {
            builds.set(builds.get() + 1);
            Some(triangle())
        };
        assert!(cache.get_or_build(key(1.0, 0), id, 42, build).is_some());
        assert!(cache.get_or_build(key(2.0, 0), id, 42, build).is_some());
        assert_eq!(builds.get(), 2, "путь перестроен после смены зума");
    }

    /// Смена содержимого глифа (счётчик правок) очищает кэш.
    #[test]
    fn changed_revision_clears_cache() {
        let mut cache = PathCache::default();
        let id = ElementId(1);
        let builds = Cell::new(0u32);
        let build = || {
            builds.set(builds.get() + 1);
            Some(triangle())
        };
        assert!(cache.get_or_build(key(1.0, 0), id, 42, build).is_some());
        assert!(cache.get_or_build(key(1.0, 1), id, 42, build).is_some());
        assert_eq!(builds.get(), 2, "путь перестроен после правки глифа");
    }

    /// Кэш не растёт за пределы текущего глифа.
    #[test]
    fn retain_only_drops_removed_elements() {
        let mut cache = PathCache::default();
        let build = || Some(triangle());
        let kept = ElementId(1);
        let removed = ElementId(2);
        assert!(cache.get_or_build(key(1.0, 0), kept, 1, build).is_some());
        assert!(cache.get_or_build(key(1.0, 0), removed, 1, build).is_some());
        let ids = HashSet::from([kept]);
        cache.retain_only(&ids);
        assert_eq!(
            cache.paths.len(),
            1,
            "в кэше остался только текущий элемент"
        );
    }
}
