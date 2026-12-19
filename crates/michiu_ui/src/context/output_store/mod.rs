use crate::{CapacityConfig, Entity, LayoutRect, define_secondary};
use michiu_view::ViewStore;
use slotmap::SecondaryMap;

pub(crate) use system::ResolvedGeometry;

mod system;

define_secondary!(pub struct OutRectsSecondary(LayoutRect));
define_secondary!(pub struct OutClipRectsSecondary(LayoutRect));
define_secondary!(pub struct OutPrevRectsSecondary(LayoutRect));
define_secondary!(pub struct OutPrevClipRectsSecondary(LayoutRect));

#[derive(ViewStore)]
pub struct OutputStore {
    pub(crate) out_rects: OutRectsSecondary,
    pub(crate) out_clip_rects: OutClipRectsSecondary,
    pub(crate) out_prev_rects: OutPrevRectsSecondary,
    pub(crate) out_prev_clip_rects: OutPrevClipRectsSecondary,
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
            out_rects: OutRectsSecondary(SecondaryMap::new()),
            out_clip_rects: OutClipRectsSecondary(SecondaryMap::new()),
            out_prev_rects: OutPrevRectsSecondary(SecondaryMap::new()),
            out_prev_clip_rects: OutPrevClipRectsSecondary(SecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            out_rects: OutRectsSecondary(SecondaryMap::with_capacity(c.out_rects)),
            out_clip_rects: OutClipRectsSecondary(SecondaryMap::with_capacity(c.out_clip_rects)),
            out_prev_rects: OutPrevRectsSecondary(SecondaryMap::with_capacity(c.out_prev_rects)),
            out_prev_clip_rects: OutPrevClipRectsSecondary(SecondaryMap::with_capacity(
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
    pub fn clip_rects(&self) -> &OutClipRectsSecondary {
        &self.out_clip_rects
    }
    #[inline]
    #[must_use]
    pub fn prev_clip_rects(&self) -> &OutPrevClipRectsSecondary {
        &self.out_prev_clip_rects
    }
    #[inline]
    #[must_use]
    pub fn prev_rects(&self) -> &OutPrevRectsSecondary {
        &self.out_prev_rects
    }
    #[inline]
    #[must_use]
    pub fn rects(&self) -> &OutRectsSecondary {
        &self.out_rects
    }

    #[inline]
    pub fn clip_rects_mut(&mut self) -> &mut OutClipRectsSecondary {
        &mut self.out_clip_rects
    }
    #[inline]
    pub fn prev_clip_rects_mut(&mut self) -> &mut OutPrevClipRectsSecondary {
        &mut self.out_prev_clip_rects
    }
    #[inline]
    pub fn prev_rects_mut(&mut self) -> &mut OutPrevRectsSecondary {
        &mut self.out_prev_rects
    }
    #[inline]
    pub fn rects_mut(&mut self) -> &mut OutRectsSecondary {
        &mut self.out_rects
    }
}

#[cfg(test)]
mod tests;
