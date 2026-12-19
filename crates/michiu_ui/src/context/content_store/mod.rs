use crate::{
    CapacityConfig, Entity, ExternalMask, ExternalTexture, ExternalVisual, InputContents,
    MichiuString, TextSpan, define_sparse_secondary, soa::MichiuSoA,
};
use derive_more::{Deref, DerefMut, IntoIterator};
use michiu_view::{ViewCol, ViewStore, view_cols};
use slotmap::SparseSecondaryMap;
use std::sync::Arc;

mod system;

define_sparse_secondary!(pub struct ContTextSparse(MichiuString));
define_sparse_secondary!(pub struct ContTextSpansSparse(Vec<TextSpan>));
define_sparse_secondary!(pub struct ContInputSparse(InputContents));

#[derive(Default, Clone, Deref, DerefMut, IntoIterator, ViewCol)]
#[into_iterator(owned, ref, ref_mut)]
pub struct ContExternalTextureSparse(pub SparseSecondaryMap<Entity, Arc<dyn ExternalTexture>>);

impl MichiuSoA for ContExternalTextureSparse {
    type Item = Arc<dyn ExternalTexture>;
    #[inline]
    fn find(&self, e: Entity) -> Option<&Self::Item> {
        self.0.get(e)
    }
    #[inline]
    fn find_mut(&mut self, id: Entity) -> Option<&mut Self::Item> {
        self.0.get_mut(id)
    }
}
impl std::fmt::Debug for ContExternalTextureSparse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut map = f.debug_map();
        for (id, tex) in &self.0 {
            map.entry(
                &id,
                &format_args!(
                    "ExternalTexture {{ ptr: {:p}, meta: {:?} }}",
                    Arc::as_ptr(tex),
                    tex.metadata()
                ),
            );
        }
        map.finish()
    }
}

#[derive(Default, Clone, Deref, DerefMut, IntoIterator, ViewCol)]
#[into_iterator(owned, ref, ref_mut)]
pub struct ContExternalVisualSparse(pub SparseSecondaryMap<Entity, Arc<dyn ExternalVisual>>);

impl MichiuSoA for ContExternalVisualSparse {
    type Item = Arc<dyn ExternalVisual>;
    #[inline]
    fn find(&self, id: Entity) -> Option<&Self::Item> {
        self.0.get(id)
    }
    #[inline]
    fn find_mut(&mut self, id: Entity) -> Option<&mut Self::Item> {
        self.0.get_mut(id)
    }
}
impl std::fmt::Debug for ContExternalVisualSparse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut map = f.debug_map();
        for (id, tex) in &self.0 {
            map.entry(
                &id,
                &format_args!(
                    "ExternalVisual {{ ptr: {:p}, meta: {:?} }}",
                    Arc::as_ptr(tex),
                    tex.metadata()
                ),
            );
        }
        map.finish()
    }
}

#[derive(Default, Clone, Deref, DerefMut, IntoIterator, ViewCol)]
#[into_iterator(owned, ref, ref_mut)]
pub struct ContExternalMaskSparse(pub SparseSecondaryMap<Entity, Arc<dyn ExternalMask>>);

impl MichiuSoA for ContExternalMaskSparse {
    type Item = Arc<dyn ExternalMask>;
    #[inline]
    fn find(&self, e: Entity) -> Option<&Self::Item> {
        self.0.get(e)
    }
    #[inline]
    fn find_mut(&mut self, id: Entity) -> Option<&mut Self::Item> {
        self.0.get_mut(id)
    }
}
impl std::fmt::Debug for ContExternalMaskSparse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut map = f.debug_map();
        for (id, tex) in &self.0 {
            map.entry(
                &id,
                &format_args!(
                    "ContExternalMaskSparse {{ ptr: {:p}, meta: {:?} }}",
                    Arc::as_ptr(tex),
                    tex.metadata()
                ),
            );
        }
        map.finish()
    }
}

view_cols! {
    #[derive(Debug, Default, Clone)]
    pub ContCutText(pub Option<MichiuString>);
}

#[derive(ViewStore)]
pub struct ContentStore {
    pub(crate) cont_text_contents: ContTextSparse,
    pub(crate) cont_text_spans: ContTextSpansSparse,
    pub(crate) cont_input_contents: ContInputSparse,
    pub(crate) cont_external_textures: ContExternalTextureSparse,
    pub(crate) cont_external_visual: ContExternalVisualSparse,
    pub(crate) cont_external_masks: ContExternalMaskSparse,
    pub(crate) cont_cut_text: ContCutText,
}

impl Default for ContentStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ContentStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            cont_text_contents: ContTextSparse(SparseSecondaryMap::new()),
            cont_text_spans: ContTextSpansSparse(SparseSecondaryMap::new()),
            cont_input_contents: ContInputSparse(SparseSecondaryMap::new()),
            cont_external_textures: ContExternalTextureSparse(SparseSecondaryMap::new()),
            cont_external_visual: ContExternalVisualSparse(SparseSecondaryMap::new()),
            cont_external_masks: ContExternalMaskSparse(SparseSecondaryMap::new()),
            cont_cut_text: None.into(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            cont_text_contents: ContTextSparse(SparseSecondaryMap::with_capacity(
                c.edit_selections,
            )),
            cont_text_spans: ContTextSpansSparse(SparseSecondaryMap::with_capacity(
                c.cont_text_spans,
            )),
            cont_input_contents: ContInputSparse(SparseSecondaryMap::with_capacity(
                c.cont_input_contents,
            )),
            cont_external_textures: ContExternalTextureSparse(SparseSecondaryMap::with_capacity(
                c.cont_external_textures,
            )),
            cont_external_visual: ContExternalVisualSparse(SparseSecondaryMap::with_capacity(
                c.cont_external_visual,
            )),
            cont_external_masks: ContExternalMaskSparse(SparseSecondaryMap::with_capacity(
                c.cont_external_masks,
            )),
            ..Default::default()
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.cont_text_contents.clear();
        self.cont_text_spans.clear();
        self.cont_input_contents.clear();
        self.cont_external_textures.clear();
        self.cont_external_visual.clear();
        self.cont_external_masks.clear();
        self.cont_cut_text.0 = None;
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.cont_text_contents.remove(id);
        self.cont_text_spans.remove(id);
        self.cont_input_contents.remove(id);
        self.cont_external_textures.remove(id);
        self.cont_external_visual.remove(id);
        self.cont_external_masks.remove(id);
        self.cont_cut_text.0 = None;
    }

    #[inline]
    #[must_use]
    pub fn cut_text(&self) -> Option<&MichiuString> {
        self.cont_cut_text.as_ref()
    }
    #[inline]
    #[must_use]
    pub fn external_textures(&self) -> &ContExternalTextureSparse {
        &self.cont_external_textures
    }
    #[inline]
    #[must_use]
    pub fn input_contents(&self) -> &ContInputSparse {
        &self.cont_input_contents
    }
    #[inline]
    #[must_use]
    pub fn text_contents(&self) -> &ContTextSparse {
        &self.cont_text_contents
    }
    #[inline]
    #[must_use]
    pub fn text_spans(&self) -> &ContTextSpansSparse {
        &self.cont_text_spans
    }
    #[inline]
    #[must_use]
    pub fn external_visual(&self) -> &ContExternalVisualSparse {
        &self.cont_external_visual
    }
    #[inline]
    #[must_use]
    pub fn external_masks(&self) -> &ContExternalMaskSparse {
        &self.cont_external_masks
    }

    #[inline]
    pub fn cut_text_mut(&mut self) -> &mut Option<MichiuString> {
        &mut self.cont_cut_text
    }
    #[inline]
    pub fn external_textures_mut(&mut self) -> &mut ContExternalTextureSparse {
        &mut self.cont_external_textures
    }
    #[inline]
    pub fn input_contents_mut(&mut self) -> &mut ContInputSparse {
        &mut self.cont_input_contents
    }
    #[inline]
    pub fn text_contents_mut(&mut self) -> &mut ContTextSparse {
        &mut self.cont_text_contents
    }
    #[inline]
    pub fn text_spans_mut(&mut self) -> &mut ContTextSpansSparse {
        &mut self.cont_text_spans
    }
    #[inline]
    pub fn external_visual_mut(&mut self) -> &mut ContExternalVisualSparse {
        &mut self.cont_external_visual
    }
    #[inline]
    pub fn external_masks_mut(&mut self) -> &mut ContExternalMaskSparse {
        &mut self.cont_external_masks
    }
}

#[cfg(test)]
mod tests;
