use std::rc::Rc;

use crate::{
    CaretBlinkState, ContInputs, ContTextSpans, ContentStore, Entity, EventInteractionStates,
    LayoutRect, RenderVisuals, SysTextEngine, TextLayoutSize, TextSpan, TopoMasks, soa::MichiuSoA,
};
use cosmic_text::Buffer;
use michiu_view::{ViewMut, ViewRef, view_split};

impl ContTextSpans {
    pub(crate) fn span(&self, e: Entity) -> &[TextSpan] {
        self.find(e).map_or(&[][..], Vec::as_slice)
    }
}

impl ContentStore {
    #[inline]
    pub(crate) fn last_caret_state(
        e: Entity,
        view: ViewRef<ContInputs>,
    ) -> Option<CaretBlinkState> {
        view.find(e)?.last_caret_visible
    }

    #[inline]
    pub(crate) fn current_caret_state(
        e: Entity,
        view: ViewRef<ContInputs>,
    ) -> Option<CaretBlinkState> {
        let state = view.find(e)?.caret_blink_state();
        Some(state)
    }

    #[inline]
    pub(crate) fn clear_caret_state(e: Entity, view: ViewMut<ContInputs>) {
        if let Some(c) = view.unpack().find_mut(e) {
            c.last_caret_visible = None;
        }
    }

    #[inline]
    pub(crate) fn sync_caret_state(
        mut inputs: ViewMut<ContInputs>,
        states: ViewRef<EventInteractionStates>,
    ) -> bool {
        let Some(e) = states.focused else {
            return false;
        };
        let Some(c) = inputs.find_mut(e) else {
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

    /// テキストやインプットのサイズを cosmic-text を用いて計測し、Taffy 向けサイズを返す。
    ///
    /// F の第一引数は `auto_wrap`, 第二引数は Option<`max_width`> 。
    pub(crate) fn measure_content<F>(
        e: Entity,
        known_dimensions: taffy::Size<Option<f32>>,
        available_space: taffy::Size<taffy::AvailableSpace>,
        mut inputs: ViewMut<ContInputs>,
        view: ViewRef<(TopoMasks, RenderVisuals)>,
        measure_text: F,
    ) -> taffy::LayoutOutput
    where
        F: FnOnce(Option<f32>) -> TextLayoutSize,
    {
        view_split!(view => { masks: ref TopoMasks, visuals: ref RenderVisuals });
        let mask = masks.at(e);
        let has_input = mask.has_input_content();
        let has_text = mask.has_text_content();

        // キャッシュの取得
        let last_layout = if has_input {
            // has_input が true なら Some のはず
            inputs.at(e).last_layout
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
        let auto_wrap = visuals.auto_wrap(e);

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

        let size = measure_text(max_width);

        // 計測した文字自体の正確なサイズをここでインプット要素にキャッシュする
        if has_input {
            // has_input が true なら Some のはず
            let contents = inputs.at_mut(e);
            contents.last_layout = Some(LayoutRect::new(0.0, 0.0, size.width, size.height));
        }

        // 文字のみのサイズを返す
        taffy::LayoutOutput::from_outer_size(taffy::Size {
            width: known_dimensions.width.unwrap_or(size.width),
            height: known_dimensions.height.unwrap_or(size.height),
        })
    }

    pub(crate) fn text_size(
        e: Entity,
        buffer: &Rc<Buffer>,
        inputs: ViewRef<ContInputs>,
    ) -> TextLayoutSize {
        if let Some(c) = inputs.find(e) {
            c.last_layout.map_or(TextLayoutSize::DEFAULT, |r| {
                TextLayoutSize::new(r.width, r.height, Some(c.is_multiline))
            })
        } else {
            SysTextEngine::get_layout_size(buffer).set_multiline(Some(false))
        }
    }
}
