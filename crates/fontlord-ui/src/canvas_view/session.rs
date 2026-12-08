//! Непостоянное состояние взаимодействия с холстом.
//!
//! Состояние живёт в потоке, а не в [`AppState`]: оно описывает текущий жест
//! мыши и не должно попадать в историю правок.

use std::cell::RefCell;

use fontlord_core::document::ElementId;
use fontlord_core::geometry::{Path, Point};

use super::tools_logic::TransformHandle;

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

/// Состояние взаимодействия с холстом.
#[derive(Clone, Debug)]
pub struct CanvasSession {
    /// Текущее действие мыши.
    pub action: CanvasAction,
    /// Границы холста в окне: левый верхний угол и размер.
    pub bounds: Option<(Point, f32, f32)>,
    /// Последняя позиция мыши в экранных координатах окна.
    pub last_mouse: Option<Point>,
}

impl CanvasSession {
    /// Новое пустое состояние.
    pub fn new() -> Self {
        Self {
            action: CanvasAction::Idle,
            bounds: None,
            last_mouse: None,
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
