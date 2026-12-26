use crate::{
    CapacityConfig, Entity, ExternalMask, ExternalTexture, ExternalVisual, InputContents,
    MichiuString, TextSpan, define_sparse_secondary, soa::MichiuSoA,
};
use derive_more::{Deref, DerefMut, IntoIterator};
use michiu_view::{ViewCol, ViewStore, view_cols};
use slotmap::SparseSecondaryMap;
use std::sync::Arc;

mod system;

define_sparse_secondary!(pub struct ContTexts(MichiuString));
define_sparse_secondary!(pub struct ContTextSpans(Vec<TextSpan>));
define_sparse_secondary!(pub struct ContInputs(InputContents));

#[derive(Default, Clone, Deref, DerefMut, IntoIterator, ViewCol)]
#[into_iterator(owned, ref, ref_mut)]
pub struct ContExternalTextures(pub SparseSecondaryMap<Entity, Arc<dyn ExternalTexture>>);

impl MichiuSoA for ContExternalTextures {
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
impl std::fmt::Debug for ContExternalTextures {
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
pub struct ContExternalVisuals(pub SparseSecondaryMap<Entity, Arc<dyn ExternalVisual>>);

impl MichiuSoA for ContExternalVisuals {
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
impl std::fmt::Debug for ContExternalVisuals {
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
pub struct ContExternalMasks(pub SparseSecondaryMap<Entity, Arc<dyn ExternalMask>>);

impl MichiuSoA for ContExternalMasks {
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
impl std::fmt::Debug for ContExternalMasks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut map = f.debug_map();
        for (id, tex) in &self.0 {
            map.entry(
                &id,
                &format_args!(
                    "ContExternalMasks {{ ptr: {:p}, meta: {:?} }}",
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
    pub(crate) cont_text_contents: ContTexts,
    pub(crate) cont_text_spans: ContTextSpans,
    pub(crate) cont_input_contents: ContInputs,
    pub(crate) cont_external_textures: ContExternalTextures,
    pub(crate) cont_external_visual: ContExternalVisuals,
    pub(crate) cont_external_masks: ContExternalMasks,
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
            cont_text_contents: ContTexts(SparseSecondaryMap::new()),
            cont_text_spans: ContTextSpans(SparseSecondaryMap::new()),
            cont_input_contents: ContInputs(SparseSecondaryMap::new()),
            cont_external_textures: ContExternalTextures(SparseSecondaryMap::new()),
            cont_external_visual: ContExternalVisuals(SparseSecondaryMap::new()),
            cont_external_masks: ContExternalMasks(SparseSecondaryMap::new()),
            cont_cut_text: None.into(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            cont_text_contents: ContTexts(SparseSecondaryMap::with_capacity(c.edit_selections)),
            cont_text_spans: ContTextSpans(SparseSecondaryMap::with_capacity(c.cont_text_spans)),
            cont_input_contents: ContInputs(SparseSecondaryMap::with_capacity(
                c.cont_input_contents,
            )),
            cont_external_textures: ContExternalTextures(SparseSecondaryMap::with_capacity(
                c.cont_external_textures,
            )),
            cont_external_visual: ContExternalVisuals(SparseSecondaryMap::with_capacity(
                c.cont_external_visual,
            )),
            cont_external_masks: ContExternalMasks(SparseSecondaryMap::with_capacity(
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
    pub fn external_textures(&self) -> &ContExternalTextures {
        &self.cont_external_textures
    }
    #[inline]
    #[must_use]
    pub fn input_contents(&self) -> &ContInputs {
        &self.cont_input_contents
    }
    #[inline]
    #[must_use]
    pub fn text_contents(&self) -> &ContTexts {
        &self.cont_text_contents
    }
    #[inline]
    #[must_use]
    pub fn text_spans(&self) -> &ContTextSpans {
        &self.cont_text_spans
    }
    #[inline]
    #[must_use]
    pub fn external_visual(&self) -> &ContExternalVisuals {
        &self.cont_external_visual
    }
    #[inline]
    #[must_use]
    pub fn external_masks(&self) -> &ContExternalMasks {
        &self.cont_external_masks
    }

    #[inline]
    pub fn cut_text_mut(&mut self) -> &mut Option<MichiuString> {
        &mut self.cont_cut_text
    }
    #[inline]
    pub fn external_textures_mut(&mut self) -> &mut ContExternalTextures {
        &mut self.cont_external_textures
    }
    #[inline]
    pub fn input_contents_mut(&mut self) -> &mut ContInputs {
        &mut self.cont_input_contents
    }
    #[inline]
    pub fn text_contents_mut(&mut self) -> &mut ContTexts {
        &mut self.cont_text_contents
    }
    #[inline]
    pub fn text_spans_mut(&mut self) -> &mut ContTextSpans {
        &mut self.cont_text_spans
    }
    #[inline]
    pub fn external_visual_mut(&mut self) -> &mut ContExternalVisuals {
        &mut self.cont_external_visual
    }
    #[inline]
    pub fn external_masks_mut(&mut self) -> &mut ContExternalMasks {
        &mut self.cont_external_masks
    }
}

#[cfg(test)]
mod tests;
