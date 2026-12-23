use crate::{ByteIndex, CapacityConfig, Entity, LayoutRect, define_sparse_secondary};
use michiu_view::ViewStore;
use slotmap::SparseSecondaryMap;
use std::ops::Range;

mod system;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InputOp {
    // 初期化用
    Init,
    // シグナル監視エフェクト同期用
    TextEffect,
    MousePress,
    ArrowMove,
    SelectAll,
    CharTyped,
    Backspace,
    Delete,
    ImeUpdated,
    Paste,
    Cut,
    Undo,
    Redo,
}

define_sparse_secondary!(pub struct EditSelectedRects(Vec<LayoutRect>));
define_sparse_secondary!(pub struct EditTextSelections(Range<ByteIndex>));
define_sparse_secondary!(pub struct EditSelectionStartIndices(ByteIndex));

#[derive(ViewStore)]
pub(crate) struct TextEditStore {
    pub(crate) edit_selections: EditTextSelections,
    pub(crate) edit_selection_start_index: EditSelectionStartIndices,
    pub(crate) edit_selected_rects: EditSelectedRects,
}

impl Default for TextEditStore {
    fn default() -> Self {
        Self::new()
    }
}

impl TextEditStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            edit_selections: EditTextSelections(SparseSecondaryMap::new()),
            edit_selection_start_index: EditSelectionStartIndices(SparseSecondaryMap::new()),
            edit_selected_rects: EditSelectedRects(SparseSecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            edit_selections: EditTextSelections(SparseSecondaryMap::with_capacity(
                c.edit_selections,
            )),
            edit_selected_rects: EditSelectedRects(SparseSecondaryMap::with_capacity(
                c.edit_selected_rects,
            )),
            edit_selection_start_index: EditSelectionStartIndices(
                SparseSecondaryMap::with_capacity(c.edit_selection_start_index),
            ),
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.edit_selections.clear();
        self.edit_selection_start_index.clear();
        self.edit_selected_rects.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.edit_selections.remove(id);
        self.edit_selection_start_index.remove(id);
        self.edit_selected_rects.remove(id);
    }
}
