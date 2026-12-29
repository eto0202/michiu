use crate::{CapacityConfig, Entity, LayoutPoint, LayoutSize, define_secondary};
use michiu_view::ViewStore;
use slotmap::SecondaryMap;

mod system;

define_secondary!(pub struct ScrollOffsets(LayoutPoint));
define_secondary!(pub struct ScrollSizes(LayoutSize));

#[derive(ViewStore)]
pub(crate) struct ScrollStore {
    pub(crate) sc_offsets: ScrollOffsets,
    pub(crate) sc_sizes: ScrollSizes,
}

impl Default for ScrollStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            sc_offsets: ScrollOffsets(SecondaryMap::new()),
            sc_sizes: ScrollSizes(SecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            sc_offsets: ScrollOffsets(SecondaryMap::with_capacity(c.sc_offsets)),
            sc_sizes: ScrollSizes(SecondaryMap::with_capacity(c.sc_sizes)),
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.sc_offsets.clear();
        self.sc_sizes.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.sc_offsets.remove(id);
        self.sc_sizes.remove(id);
    }
}
