//! Контекстные курсоры холста.
//!
//! Функция [`cursor_for`] чистая: она принимает состояние холста и возвращает
//! стиль курсора, который нужно применить к элементу холста.

use gpui::CursorStyle;

use fontlord_core::tools::Tool;

use super::tools_logic::TransformHandle;

/// Сведения о положении указателя относительно холста.
#[derive(Clone, Copy, Debug)]
pub struct CursorContext {
    /// Активный инструмент.
    pub tool: Tool,
    /// Указатель над выделенным элементом.
    pub over_selected: bool,
    /// Указатель над маркером рамки трансформации.
    pub over_handle: Option<TransformHandle>,
    /// Указатель рядом с рамкой трансформации (кольцо снаружи).
    pub near_frame: bool,
    /// Приложение занято долгой операцией.
    pub busy: bool,
}

impl Default for CursorContext {
    fn default() -> Self {
        Self {
            tool: Tool::Cursor,
            over_selected: false,
            over_handle: None,
            near_frame: false,
            busy: false,
        }
    }
}

/// Стиль курсора по контексту холста.
///
/// При Transform рядом с рамкой и при занятости приложения возвращается
/// [`CursorStyle::None`]: для этих случаев холст рисует собственную пиктограмму.
pub fn cursor_for(context: &CursorContext) -> CursorStyle {
    if context.busy {
        return CursorStyle::None;
    }
    if let Some(handle) = context.over_handle {
        return resize_cursor(handle);
    }
    if context.tool == Tool::Transform && context.near_frame {
        return CursorStyle::None;
    }
    if context.over_selected {
        return CursorStyle::ClosedHand;
    }
    CursorStyle::Crosshair
}

/// Курсор масштабирования по направлению маркера рамки.
pub fn resize_cursor(handle: TransformHandle) -> CursorStyle {
    match handle {
        TransformHandle::TopLeft | TransformHandle::BottomRight => {
            CursorStyle::ResizeUpLeftDownRight
        }
        TransformHandle::TopRight | TransformHandle::BottomLeft => {
            CursorStyle::ResizeUpRightDownLeft
        }
        TransformHandle::Top | TransformHandle::Bottom => CursorStyle::ResizeUpDown,
        TransformHandle::Left | TransformHandle::Right => CursorStyle::ResizeLeftRight,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cursor_over_selected_element_is_closed_hand() {
        let context = CursorContext {
            tool: Tool::Cursor,
            over_selected: true,
            ..CursorContext::default()
        };
        assert_eq!(cursor_for(&context), CursorStyle::ClosedHand);
    }

    #[test]
    fn cursor_over_empty_area_is_crosshair() {
        assert_eq!(
            cursor_for(&CursorContext::default()),
            CursorStyle::Crosshair
        );
    }

    #[test]
    fn transform_handle_gives_resize_cursor() {
        let context = CursorContext {
            tool: Tool::Transform,
            over_handle: Some(TransformHandle::BottomRight),
            ..CursorContext::default()
        };
        assert_eq!(cursor_for(&context), CursorStyle::ResizeUpLeftDownRight);
    }

    #[test]
    fn transform_near_frame_hides_system_cursor() {
        let context = CursorContext {
            tool: Tool::Transform,
            near_frame: true,
            ..CursorContext::default()
        };
        assert_eq!(cursor_for(&context), CursorStyle::None);
    }

    #[test]
    fn busy_state_hides_system_cursor() {
        let context = CursorContext {
            busy: true,
            over_selected: true,
            ..CursorContext::default()
        };
        assert_eq!(cursor_for(&context), CursorStyle::None);
    }
}
