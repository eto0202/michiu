use crate::{Entity, LayoutPoint, LayoutRect, Rect, Val};
use michiu_view::{ViewStore, view_cols};

mod system;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResizeDirection {
    Top,
    Right,
    Bottom,
    Left,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

#[derive(Debug, Clone)]
pub struct ResizingState {
    pub entity_id: Entity,
    pub direction: ResizeDirection,
    pub start_mouse_pos: LayoutPoint,
    pub start_rect: LayoutRect,
    pub start_inset: Rect<Val>,
}

view_cols! {
    #[derive(Debug, Clone)]
    pub ResizeCurrentState(pub Option<ResizingState>);

    #[derive(Debug, Clone, Copy)]
    pub ResizeActiveHover(pub Option<(Entity, ResizeDirection)>);
}

#[derive(ViewStore)]
pub(crate) struct ResizeStore {
    pub(crate) res_resizing_state: ResizeCurrentState,
    pub(crate) res_active_resize_hover: ResizeActiveHover,
}

impl Default for ResizeStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ResizeStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            res_resizing_state: None.into(),
            res_active_resize_hover: None.into(),
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.res_resizing_state = None.into();
        self.res_active_resize_hover = None.into();
    }
}
