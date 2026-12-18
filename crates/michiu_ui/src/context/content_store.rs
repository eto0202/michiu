use crate::{
    ActiveInteractionStates, ActiveMasksSecondary, CapacityConfig, CaretBlinkState, Entity,
    ExternalMask, ExternalTexture, ExternalVisual, InputContents, LayoutRect, MichiuString,
    TextLayoutSize, TextSpan, VisualPropertiesSecondary, define_sparse_secondary, soa::MichiuSoA,
};
use derive_more::{Deref, DerefMut, IntoIterator};
use michiu_view::{DodCol, DodStore, dod_cols};
use slotmap::SparseSecondaryMap;
use std::sync::Arc;

define_sparse_secondary!(pub struct ContTextSparse(MichiuString));
define_sparse_secondary!(pub struct ContTextSpansSparse(Vec<TextSpan>));
define_sparse_secondary!(pub struct ContInputSparse(InputContents));

impl ContInputSparse {
    /// テキストやインプットのサイズを cosmic-text を用いて計測し、Taffy 向けサイズを返す。\n\
    /// F の第一引数は `auto_wrap`, 第二引数は Option<`max_width`> 。
    pub(crate) fn measure_content<F>(
        &mut self,
        id: Entity,
        known_dimensions: taffy::Size<Option<f32>>,
        available_space: taffy::Size<taffy::AvailableSpace>,
        topo_active_masks: &ActiveMasksSecondary,
        rnd_visual: &VisualPropertiesSecondary,
        measure_text: F,
    ) -> taffy::LayoutOutput
    where
        F: FnOnce(bool, Option<f32>) -> TextLayoutSize,
    {
        let mask = topo_active_masks.at(id);
        let has_input = mask.has_input_content();
        let has_text = mask.has_text_content();

        // キャッシュの取得
        let last_layout = if has_input {
            // has_input が true なら Some のはず
            self.at(id).last_layout
        } else {
            None
        };

        // キャッシュがなく、かつテキストも持たない場合
        if last_layout.is_none() && !has_text {
            return taffy::LayoutOutput::from_outer_size(taffy::Size {
                width: known_dimensions.width.unwrap_or(0.0),
                height: known_dimensions.height.unwrap_or(0.0),
            });
        }

        // 折り返し設定と最大幅
        let auto_wrap = rnd_visual.auto_wrap(id);

        let max_width = if auto_wrap {
            known_dimensions.width.or({
                if let taffy::AvailableSpace::Definite(w) = available_space.width {
                    Some(w)
                } else {
                    None
                }
            })
        } else {
            None
        };

        // 自動折り返しがない（1行入力、または折り返し無効の複数行）場合
        // 文字が変わらない限りサイズは絶対に変わらないので、前回のサイズを即座に返す
        if !auto_wrap && let Some(layout) = last_layout {
            return taffy::LayoutOutput::from_outer_size(taffy::Size {
                width: known_dimensions.width.unwrap_or(layout.width),
                height: known_dimensions.height.unwrap_or(layout.height),
            });
        }

        // キャッシュが存在し、かつ幅が変わっていない場合
        if let Some(layout) = last_layout {
            // 制限幅が確定していない、または前回計測時と同じなら再利用
            if max_width.is_none() {
                return taffy::LayoutOutput::from_outer_size(taffy::Size {
                    width: known_dimensions.width.unwrap_or(layout.width),
                    height: known_dimensions.height.unwrap_or(layout.height),
                });
            }
        }

        // キャッシュが無効（幅が変更された）で、かつテキストを持たない場合
        if !has_text {
            return taffy::LayoutOutput::from_outer_size(taffy::Size {
                width: known_dimensions.width.unwrap_or(0.0),
                height: known_dimensions.height.unwrap_or(0.0),
            });
        }

        let size = measure_text(auto_wrap, max_width);

        // 計測した文字自体の正確なサイズをここでインプット要素にキャッシュする
        if has_input {
            // has_input が true なら Some のはず
            let contents = self.at_mut(id);
            contents.last_layout = Some(LayoutRect::new(0.0, 0.0, size.width, size.height));
        }

        // 文字のみのサイズを返す

        taffy::LayoutOutput::from_outer_size(taffy::Size {
            width: known_dimensions.width.unwrap_or(size.width),
            height: known_dimensions.height.unwrap_or(size.height),
        })
    }
}

impl ContTextSpansSparse {
    pub(crate) fn span(&self, e: Entity) -> &[TextSpan] {
        self.find(e).map_or(&[][..], Vec::as_slice)
    }
}

#[derive(Default, Clone, Deref, DerefMut, IntoIterator, DodCol)]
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

#[derive(Default, Clone, Deref, DerefMut, IntoIterator, DodCol)]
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

#[derive(Default, Clone, Deref, DerefMut, IntoIterator, DodCol)]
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

dod_cols! {
    #[derive(Debug, Default, Clone)]
    pub ContentCutText(pub Option<MichiuString>);
}

#[derive(DodStore)]
pub struct ContentStore {
    pub(crate) cont_text_contents: ContTextSparse,
    pub(crate) cont_text_spans: ContTextSpansSparse,
    pub(crate) cont_input_contents: ContInputSparse,
    pub(crate) cont_external_textures: ContExternalTextureSparse,
    pub(crate) cont_external_visual: ContExternalVisualSparse,
    pub(crate) cont_external_masks: ContExternalMaskSparse,
    pub(crate) cont_cut_text: ContentCutText,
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
    pub(crate) fn last_caret_state(
        e: Entity,
        cont_input_contents: &ContInputSparse,
    ) -> Option<CaretBlinkState> {
        cont_input_contents.find(e)?.last_caret_visible
    }

    #[inline]
    pub(crate) fn current_caret_state(
        e: Entity,
        cont_input_contents: &ContInputSparse,
    ) -> Option<CaretBlinkState> {
        let state = cont_input_contents.find(e)?.caret_blink_state();
        Some(state)
    }

    #[inline]
    pub(crate) fn clear_caret_state(e: Entity, cont_input_contents: &mut ContInputSparse) {
        if let Some(c) = cont_input_contents.find_mut(e) {
            c.last_caret_visible = None;
        }
    }

    #[inline]
    pub(crate) fn sync_caret_state(
        evt_interaction_states: &ActiveInteractionStates,
        cont_input_contents: &mut ContInputSparse,
    ) -> bool {
        let Some(e) = evt_interaction_states.focused else {
            return false;
        };
        let Some(c) = cont_input_contents.find_mut(e) else {
            return false;
        };
        let cur = Some(c.caret_blink_state());
        let last = c.last_caret_visible;
        if cur != last {
            c.last_caret_visible = cur;
            return true;
        }
        false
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
