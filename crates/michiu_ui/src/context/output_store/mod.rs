use crate::{CapacityConfig, Entity, LayoutRect, define_secondary};
use michiu_view::ViewStore;
use slotmap::SecondaryMap;

pub(crate) use system::ResolvedGeometry;

mod system;

define_secondary!(pub struct OutRects(LayoutRect));
define_secondary!(pub struct OutClipRects(LayoutRect));
define_secondary!(pub struct OutPrevRects(LayoutRect));
define_secondary!(pub struct OutPrevClipRects(LayoutRect));

#[derive(ViewStore)]
pub struct OutputStore {
    pub(crate) out_rects: OutRects,
    pub(crate) out_clip_rects: OutClipRects,
    pub(crate) out_prev_rects: OutPrevRects,
    pub(crate) out_prev_clip_rects: OutPrevClipRects,
}

impl Default for OutputStore {
    fn default() -> Self {
        Self::new()
    }
}

impl OutputStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            out_rects: OutRects(SecondaryMap::new()),
            out_clip_rects: OutClipRects(SecondaryMap::new()),
            out_prev_rects: OutPrevRects(SecondaryMap::new()),
            out_prev_clip_rects: OutPrevClipRects(SecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            out_rects: OutRects(SecondaryMap::with_capacity(c.out_rects)),
            out_clip_rects: OutClipRects(SecondaryMap::with_capacity(c.out_clip_rects)),
            out_prev_rects: OutPrevRects(SecondaryMap::with_capacity(c.out_prev_rects)),
            out_prev_clip_rects: OutPrevClipRects(SecondaryMap::with_capacity(
                c.out_prev_clip_rects,
            )),
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.out_rects.clear();
        self.out_clip_rects.clear();
        self.out_prev_rects.clear();
        self.out_prev_clip_rects.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.out_rects.remove(id);
        self.out_clip_rects.remove(id);
        self.out_prev_rects.remove(id);
        self.out_prev_clip_rects.remove(id);
    }

    #[inline]
    #[must_use]
    pub fn clip_rects(&self) -> &OutClipRects {
        &self.out_clip_rects
    }
    #[inline]
    #[must_use]
    pub fn prev_clip_rects(&self) -> &OutPrevClipRects {
        &self.out_prev_clip_rects
    }
    #[inline]
    #[must_use]
    pub fn prev_rects(&self) -> &OutPrevRects {
        &self.out_prev_rects
    }
    #[inline]
    #[must_use]
    pub fn rects(&self) -> &OutRects {
        &self.out_rects
    }

    #[inline]
    pub fn clip_rects_mut(&mut self) -> &mut OutClipRects {
        &mut self.out_clip_rects
    }
    #[inline]
    pub fn prev_clip_rects_mut(&mut self) -> &mut OutPrevClipRects {
        &mut self.out_prev_clip_rects
    }
    #[inline]
    pub fn prev_rects_mut(&mut self) -> &mut OutPrevRects {
        &mut self.out_prev_rects
    }
    #[inline]
    pub fn rects_mut(&mut self) -> &mut OutRects {
        &mut self.out_rects
    }
}

#[cfg(test)]
mod tests;
