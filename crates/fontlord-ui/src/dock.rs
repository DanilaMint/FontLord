//! Док-разметка интерфейса: три области и панели внутри них.

/// Панель интерфейса.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanelId {
    /// Основной холст рисования с вкладками глифов.
    Drawing,
    /// Сетка инструментов и настройки кисти.
    Tools,
    /// Выбор символа по названию и коду Unicode.
    GlyphPicker,
    /// Живой просмотр строки текста.
    Preview,
    /// Редактор лигатур.
    Ligatures,
}

impl PanelId {
    /// Ключ перевода названия панели.
    pub fn title_key(self) -> &'static str {
        match self {
            PanelId::Drawing => "panel-drawing",
            PanelId::Tools => "panel-tools",
            PanelId::GlyphPicker => "panel-glyph-picker",
            PanelId::Preview => "panel-preview",
            PanelId::Ligatures => "panel-ligatures",
        }
    }
}

/// Область дока.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockRegion {
    Left,
    Center,
    Right,
}

/// Раскладка дока: какие панели в каких областях и какова ширина областей.
#[derive(Clone, Debug, PartialEq)]
pub struct DockLayout {
    pub left: Vec<PanelId>,
    pub center: Vec<PanelId>,
    pub right: Vec<PanelId>,
    /// Доли ширины окна для левой, центральной и правой областей.
    pub ratios: [f32; 3],
}

impl Default for DockLayout {
    fn default() -> Self {
        Self {
            left: vec![PanelId::Tools, PanelId::GlyphPicker],
            center: vec![PanelId::Drawing],
            right: vec![PanelId::Preview, PanelId::Ligatures],
            ratios: [0.2, 0.55, 0.25],
        }
    }
}

impl DockLayout {
    /// Панели указанной области.
    pub fn panels(&self, region: DockRegion) -> &[PanelId] {
        match region {
            DockRegion::Left => &self.left,
            DockRegion::Center => &self.center,
            DockRegion::Right => &self.right,
        }
    }

    /// Переносит панель в другую область, сохраняя порядок.
    pub fn move_panel(&mut self, panel: PanelId, target: DockRegion) {
        for region in [DockRegion::Left, DockRegion::Center, DockRegion::Right] {
            if let Some(position) = self.panels(region).iter().position(|p| *p == panel) {
                self.panels_mut(region).remove(position);
                break;
            }
        }
        self.panels_mut(target).push(panel);
    }

    fn panels_mut(&mut self, region: DockRegion) -> &mut Vec<PanelId> {
        match region {
            DockRegion::Left => &mut self.left,
            DockRegion::Center => &mut self.center,
            DockRegion::Right => &mut self.right,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panel_can_be_moved_between_regions() {
        let mut layout = DockLayout::default();
        layout.move_panel(PanelId::Preview, DockRegion::Left);
        assert!(layout.left.contains(&PanelId::Preview));
        assert!(!layout.right.contains(&PanelId::Preview));
    }

    #[test]
    fn default_layout_has_drawing_in_center() {
        let layout = DockLayout::default();
        assert!(layout.center.contains(&PanelId::Drawing));
    }
}
