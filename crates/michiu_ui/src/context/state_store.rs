pub mod dnd;
pub mod edit;
pub mod focus;
pub mod resize;
pub mod scroll;

pub use dnd::*;
pub use edit::*;
pub use focus::*;
pub use resize::*;
pub use scroll::*;

use crate::{CapacityConfig, Entity};

pub struct StateStore {
    pub(crate) dnd: DndStore,
    pub(crate) resize: ResizeStore,
    pub(crate) scroll: ScrollStore,
    pub(crate) edit: TextEditStore,
    pub(crate) focus: FocusStore,
}

impl Default for StateStore {
    fn default() -> Self {
        Self::new()
    }
}

impl StateStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            dnd: DndStore::new(),
            resize: ResizeStore::new(),
            scroll: ScrollStore::new(),
            edit: TextEditStore::new(),
            focus: FocusStore::new(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            dnd: DndStore::with_capacity(c),
            scroll: ScrollStore::with_capacity(c),
            edit: TextEditStore::with_capacity(c),
            ..Default::default()
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.dnd.clear();
        self.resize.clear();
        self.scroll.clear();
        self.edit.clear();
        self.focus.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.dnd.despawn(id);
        self.scroll.despawn(id);
        self.edit.despawn(id);
    }

    #[inline]
    #[must_use]
    pub fn active_drag_state(&self) -> Option<&ActiveDragState> {
        self.dnd.dnd_active_drag_state.as_ref()
    }
    #[inline]
    #[must_use]
    pub fn drag_properties(&self) -> &DndDragPropertiesSparse {
        &self.dnd.dnd_drag_properties
    }
    #[inline]
    #[must_use]
    pub fn drop_properties(&self) -> &DndDropPropertiesSparse {
        &self.dnd.dnd_drop_properties
    }
    #[inline]
    #[must_use]
    pub fn selected_rects(&self) -> &SelectedRectsSparse {
        &self.edit.edit_selected_rects
    }
    #[inline]
    #[must_use]
    pub fn selection_start_index(&self) -> &SelectionStartIndexSparse {
        &self.edit.edit_selection_start_index
    }
    #[inline]
    #[must_use]
    pub fn selections(&self) -> &TextSelectionsSparse {
        &self.edit.edit_selections
    }
    #[inline]
    #[must_use]
    pub fn active_resize_hover(&self) -> Option<(Entity, ResizeDirection)> {
        self.resize.res_active_resize_hover
    }
    #[inline]
    #[must_use]
    pub fn resizing_state(&self) -> Option<&ResizingState> {
        self.resize.res_resizing_state.as_ref()
    }
    #[inline]
    #[must_use]
    pub fn scroll_offsets(&self) -> &ScrollOffsetsSecondary {
        &self.scroll.sc_offsets
    }
    #[inline]
    #[must_use]
    pub fn scroll_sizes(&self) -> &ScrollSizesSecondary {
        &self.scroll.sc_sizes
    }

    #[inline]
    pub fn active_drag_state_mut(&mut self) -> &mut Option<ActiveDragState> {
        &mut self.dnd.dnd_active_drag_state
    }
    #[inline]
    pub fn drag_properties_mut(&mut self) -> &mut DndDragPropertiesSparse {
        &mut self.dnd.dnd_drag_properties
    }
    #[inline]
    pub fn drop_properties_mut(&mut self) -> &mut DndDropPropertiesSparse {
        &mut self.dnd.dnd_drop_properties
    }
    #[inline]
    pub fn selected_rects_mut(&mut self) -> &mut SelectedRectsSparse {
        &mut self.edit.edit_selected_rects
    }
    #[inline]
    pub fn selection_start_index_mut(&mut self) -> &mut SelectionStartIndexSparse {
        &mut self.edit.edit_selection_start_index
    }
    #[inline]
    pub fn selections_mut(&mut self) -> &mut TextSelectionsSparse {
        &mut self.edit.edit_selections
    }
    #[inline]
    pub fn active_resize_hover_mut(&mut self) -> &mut Option<(Entity, ResizeDirection)> {
        &mut self.resize.res_active_resize_hover
    }
    #[inline]
    pub fn resizing_state_mut(&mut self) -> &mut Option<ResizingState> {
        &mut self.resize.res_resizing_state
    }
    #[inline]
    pub fn scroll_offsets_mut(&mut self) -> &mut ScrollOffsetsSecondary {
        &mut self.scroll.sc_offsets
    }
    #[inline]
    pub fn scroll_sizes_mut(&mut self) -> &mut ScrollSizesSecondary {
        &mut self.scroll.sc_sizes
    }
}

#[cfg(test)]
mod tests;
