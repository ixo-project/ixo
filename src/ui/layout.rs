use crate::config::SidebarMode;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LayoutRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiLayout {
    pub mode: SidebarMode,
    pub is_autohide_revealed: bool,
}

impl UiLayout {
    pub fn new(mode: SidebarMode) -> Self {
        Self {
            mode,
            is_autohide_revealed: false,
        }
    }

    pub fn sidebar_width(&self) -> f64 {
        match self.mode {
            SidebarMode::Expanded => 250.0,
            SidebarMode::Compact => 48.0,
            SidebarMode::Hidden => 0.0,
            SidebarMode::Autohide => {
                if self.is_autohide_revealed {
                    250.0
                } else {
                    0.0
                }
            }
        }
    }

    pub fn is_sidebar_visible(&self) -> bool {
        self.sidebar_width() > 0.0
    }

    pub fn toggle_mode(&mut self) -> SidebarMode {
        self.mode = match self.mode {
            SidebarMode::Expanded => SidebarMode::Compact,
            SidebarMode::Compact => SidebarMode::Expanded,
            SidebarMode::Hidden => SidebarMode::Expanded,
            SidebarMode::Autohide => SidebarMode::Expanded,
        };
        self.mode
    }

    pub fn toggle_hidden(&mut self) -> SidebarMode {
        self.mode = match self.mode {
            SidebarMode::Hidden => SidebarMode::Expanded,
            _ => SidebarMode::Hidden,
        };
        self.mode
    }

    pub fn compute_bounds(
        &self,
        window_width: f64,
        window_height: f64,
    ) -> (LayoutRect, LayoutRect) {
        let sb_width = self.sidebar_width();
        let content_width = (window_width - sb_width).max(0.0);

        let sidebar_rect = LayoutRect {
            x: 0.0,
            y: 0.0,
            width: sb_width,
            height: window_height,
        };

        let content_rect = LayoutRect {
            x: sb_width,
            y: 0.0,
            width: content_width,
            height: window_height,
        };

        (sidebar_rect, content_rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_layout_widths() {
        let mut layout = UiLayout::new(SidebarMode::Expanded);
        assert_eq!(layout.sidebar_width(), 250.0);
        assert!(layout.is_sidebar_visible());

        layout.mode = SidebarMode::Compact;
        assert_eq!(layout.sidebar_width(), 48.0);
        assert!(layout.is_sidebar_visible());

        layout.mode = SidebarMode::Hidden;
        assert_eq!(layout.sidebar_width(), 0.0);
        assert!(!layout.is_sidebar_visible());

        layout.mode = SidebarMode::Autohide;
        layout.is_autohide_revealed = false;
        assert_eq!(layout.sidebar_width(), 0.0);
        layout.is_autohide_revealed = true;
        assert_eq!(layout.sidebar_width(), 250.0);
    }

    #[test]
    fn test_layout_toggle_cycle() {
        let mut layout = UiLayout::new(SidebarMode::Expanded);
        assert_eq!(layout.toggle_mode(), SidebarMode::Compact);
        assert_eq!(layout.toggle_mode(), SidebarMode::Expanded);
        assert_eq!(layout.toggle_mode(), SidebarMode::Compact);
    }

    #[test]
    fn test_layout_toggle_hidden() {
        let mut layout = UiLayout::new(SidebarMode::Expanded);
        assert_eq!(layout.toggle_hidden(), SidebarMode::Hidden);
        assert_eq!(layout.sidebar_width(), 0.0);
        assert!(!layout.is_sidebar_visible());

        assert_eq!(layout.toggle_hidden(), SidebarMode::Expanded);
        assert_eq!(layout.sidebar_width(), 250.0);
        assert!(layout.is_sidebar_visible());
    }

    #[test]
    fn test_compute_bounds() {
        let layout = UiLayout::new(SidebarMode::Expanded);
        let (sb, content) = layout.compute_bounds(1280.0, 800.0);
        assert_eq!(sb.width, 250.0);
        assert_eq!(content.x, 250.0);
        assert_eq!(content.width, 1030.0);
        assert_eq!(content.height, 800.0);
    }
}
