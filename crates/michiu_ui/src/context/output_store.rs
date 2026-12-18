use crate::{
    TopoMasksSecondary, AlignItems, CapacityConfig, DEFAULT_BASIC, DebugStore, EdgeInsets,
    Entity, EventCurrentPointerPos, EventInteractionStates, LastWindowSize, LayoutBasicSecondary,
    LayoutPoint, LayoutRect, LayoutResolvedBasicSecondary, LayoutSize, LayoutStore,
    LayoutTaffyNodesSecondary, LayoutTaffyTree, MichiuSoA, TopoParentsSecondary, Position,
    RenderVisualSecondary, ScrollOffsetsSecondary, TextAlign, TextLayoutSize, UserSelect, Val,
    WindowVisibilityMargin, define_secondary,
};
use michiu_view::DodStore;
use slotmap::SecondaryMap;

define_secondary!(pub struct OutRectsSecondary(LayoutRect));
define_secondary!(pub struct OutClipRectsSecondary(LayoutRect));
define_secondary!(pub struct OutPrevRectsSecondary(LayoutRect));
define_secondary!(pub struct OutPrevClipRectsSecondary(LayoutRect));

#[derive(DodStore)]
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
}

impl OutputStore {
    #[track_caller]
    pub(crate) fn has_parent_changed(
        id: Entity,
        topo_active_masks: &TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        out_rects: &OutRectsSecondary,
        out_clip_rects: &OutClipRectsSecondary,
        out_prev_rects: &OutPrevRectsSecondary,
        out_prev_clip_rects: &OutPrevClipRectsSecondary,
    ) -> bool {
        let Some(parent_id) = *topo_parents.at(id) else {
            return false;
        };

        out_prev_rects.find(parent_id) != out_rects.find(parent_id)
            || out_prev_clip_rects.find(parent_id) != out_clip_rects.find(parent_id)
            || topo_active_masks.at(parent_id).has_queued_layout()
    }

    /// ウィンドウ範囲内に要素の可視領域が一部でも重なっているか（可視かどうか）
    pub(crate) fn intersects_window(
        id: Entity,
        win_last_size: LastWindowSize,
        win_visibility_margin: WindowVisibilityMargin,
        out_rects: &OutRectsSecondary,
    ) -> bool {
        let Some(self_rect) = out_rects.find(id) else {
            return false;
        };

        let window_size = win_last_size.unwrap_or_default();

        // 幅・高さが0以下ならそもそも見えない
        if self_rect.width <= 0.0
            || self_rect.height <= 0.0
            || window_size.width <= 0.0
            || window_size.height <= 0.0
        {
            return false;
        }

        let m = win_visibility_margin.unwrap_or_default();

        let window_rect = LayoutRect {
            x: 0.0,
            y: 0.0,
            width: window_size.width + m.width,
            height: window_size.height + m.height,
        };

        self_rect.intersect(&window_rect).has_area()
    }

    /// 指定の要素（target）の可視領域と一部でも重なっているか
    pub(crate) fn intersects_rect(
        id: Entity,
        target: Entity,
        win_visibility_margin: WindowVisibilityMargin,
        out_rects: &OutRectsSecondary,
    ) -> bool {
        let Some(self_rect) = out_rects.find(id) else {
            return false;
        };
        let Some(target_rect) = out_rects.find(target) else {
            return false;
        };

        if self_rect.width <= 0.0
            || self_rect.height <= 0.0
            || target_rect.width <= 0.0
            || target_rect.height <= 0.0
        {
            return false;
        }

        let m = win_visibility_margin.unwrap_or_default();

        let margin_rect = LayoutRect {
            x: target_rect.x,
            y: target_rect.y,
            width: target_rect.width + m.width,
            height: target_rect.height + m.height,
        };

        self_rect.intersect(&margin_rect).has_area()
    }

    #[track_caller]
    pub(crate) fn calc_local_rect(
        id: Entity,
        win_last_size: LastWindowSize,
        topo_parents: &TopoParentsSecondary,
        lay_taffy_tree: &LayoutTaffyTree,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        lay_basic: &LayoutBasicSecondary,
        out_rects: &OutRectsSecondary,
        out_clip_rects: &OutClipRectsSecondary,
        sc_offsets: &ScrollOffsetsSecondary,
        debug: &DebugStore,
    ) -> (LayoutRect, LayoutRect) {
        let window_size = win_last_size.unwrap_or_default();
        let initial_clip = LayoutRect::new(0.0, 0.0, window_size.width, window_size.height);
        let local_rect = LayoutStore::local_rect_from_taffy(id, lay_taffy_tree, lay_taffy_nodes);

        let position = lay_basic
            .find(id)
            .map_or(Position::default(), |l| l.position);

        // Fixed の場合は親を一切無視し、ウィンドウ原点・ウィンドウクリップを即座に返す
        if position == Position::Fixed {
            return (local_rect, initial_clip);
        }

        let is_absolute = position == Position::Absolute;

        // 基準となる親を決定
        let target_parent_id = if is_absolute {
            // Absolute の場合、Static 以外の直近の祖先を遡って探す
            let mut curr = *topo_parents.at(id);
            loop {
                match curr {
                    Some(p_id) => {
                        let pos = lay_basic
                            .find(p_id)
                            .map_or(Position::default(), |l| l.position);
                        if pos != Position::Static {
                            break Some(p_id);
                        }
                        curr = *topo_parents.at(p_id);
                    }
                    None => break None,
                }
            }
        } else {
            // 通常フローは直近の親
            *topo_parents.at(id)
        };

        // ルート要素、または Absolute で祖先に Static 以外がない場合
        let Some(parent_id) = target_parent_id else {
            return (local_rect, initial_clip);
        };

        let (Some(&parent_rect), Some(&parent_clip)) =
            (out_rects.find(parent_id), out_clip_rects.find(parent_id))
        else {
            return (local_rect, initial_clip);
        };

        // Absolute の場合はスクロールオフセットを直近親から引かない
        let parent_scroll = if is_absolute {
            LayoutPoint::ZERO
        } else {
            sc_offsets.find_or_default(parent_id, debug)
        };

        let abs_x = parent_rect.x + local_rect.x - parent_scroll.x;
        let abs_y = parent_rect.y + local_rect.y - parent_scroll.y;

        let abs_rect = LayoutRect::new(abs_x, abs_y, local_rect.width, local_rect.height);

        (abs_rect, parent_clip)
    }

    /// 単位（Px, Percent, Auto）を親要素のサイズまたはウィンドウ基準をベースに物理ピクセルへ解決します。
    #[track_caller]
    pub(crate) fn val_to_px(
        id: Entity,
        val: Val,
        is_width: bool,
        win_last_size: LastWindowSize,
        topo_parents: &TopoParentsSecondary,
        out_rects: &OutRectsSecondary,
        debug: &DebugStore,
    ) -> f32 {
        // 親要素（またはウィンドウ）の基準サイズを取得
        let get_parent_ref = || {
            let parent_size = topo_parents
                .at(id)
                .and_then(|p_id| out_rects.find(p_id))
                .map(|r| LayoutSize::new(r.width, r.height));

            let ref_size = parent_size.or(win_last_size.0).unwrap_or_default();
            if is_width {
                ref_size.width
            } else {
                ref_size.height
            }
        };

        // 前フレームで確定している自身の Taffy 結果を取得
        let prev_size = out_rects
            .find(id)
            .map(|r| if is_width { r.width } else { r.height });

        match val {
            // 固定値・割合
            Val::Px(v) => v,
            Val::Percent(p) => get_parent_ref() * (p / 100.0),
            // 枠いっぱいに広げる
            Val::Stretch => prev_size.unwrap_or_else(get_parent_ref),
            // 前フレームの Taffy 計算値をベースにする
            Val::Auto | Val::Content => {
                let r = out_rects.find_or_default(id, debug);
                if is_width { r.width } else { r.height }
            }
            Val::MinContent => {
                // 未確定時は 0.0 を仮値にする
                prev_size.unwrap_or(0.0)
            }
            Val::MaxContent => {
                // 未確定時は親の全幅を仮値にする
                prev_size.unwrap_or_else(get_parent_ref)
            }
            Val::FitContent => {
                // 未確定時は親サイズを仮値にする
                prev_size.unwrap_or_else(get_parent_ref)
            }
            // 上限付き
            Val::FitContentPx(limit) => {
                // 前フレームのサイズと上限値 limit の小さい方を採用
                // 未確定時は limit を仮サイズにする
                prev_size.map_or(limit, |s| s.min(limit))
            }
            Val::FitContentPercent(p) => {
                let limit = get_parent_ref() * (p / 100.0);
                // 前フレームのサイズと計算したパーセント上限値の小さい方を採用
                prev_size.map_or(limit, |s| s.min(limit))
            }
        }
    }

    // 累積計算用の行列乗算
    #[inline]
    pub(crate) fn mul_4x4(a: &[[f32; 4]; 4], b: &[[f32; 4]; 4]) -> [[f32; 4]; 4] {
        let mut out = [[0.0; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                out[i][j] =
                    a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j] + a[i][3] * b[3][j];
            }
        }
        out
    }

    /// 矩形にアフィン変換行列を適用した後の座標軸に平行な AABB を求める
    #[inline]
    pub(crate) fn calc_aabb(rect: LayoutRect, matrix: &[[f32; 4]; 4]) -> LayoutRect {
        // 矩形の4頂点
        let p0 = OutputStore::mul_vector(0.0, 0.0, matrix);
        let p1 = OutputStore::mul_vector(rect.width, 0.0, matrix);
        let p2 = OutputStore::mul_vector(rect.width, rect.height, matrix);
        let p3 = OutputStore::mul_vector(0.0, rect.height, matrix);

        let min_x = p0.0.min(p1.0).min(p2.0).min(p3.0);
        let max_x = p0.0.max(p1.0).max(p2.0).max(p3.0);
        let min_y = p0.1.min(p1.1).min(p2.1).min(p3.1);
        let max_y = p0.1.max(p1.1).max(p2.1).max(p3.1);

        // 親要素の原点からの絶対座標にアライメント
        LayoutRect::new(rect.x + min_x, rect.y + min_y, max_x - min_x, max_y - min_y)
    }

    /// 2D頂点に行列を適用
    #[inline]
    fn mul_vector(x: f32, y: f32, m: &[[f32; 4]; 4]) -> (f32, f32) {
        let out_x = m[0][0] * x + m[1][0] * y + m[3][0];
        let out_y = m[0][1] * x + m[1][1] * y + m[3][1];
        (out_x, out_y)
    }

    #[inline]
    pub(crate) fn drag_overhang_distance(
        pointer_pos: LayoutPoint,
        clip: LayoutRect,
    ) -> LayoutPoint {
        let mut dx = 0.0f32;
        let mut dy = 0.0f32;

        // はみ出し距離
        if pointer_pos.x < clip.x {
            dx = pointer_pos.x - clip.x; // 左はみ出し：負値
        } else if pointer_pos.x > clip.x + clip.width {
            dx = pointer_pos.x - (clip.x + clip.width); // 右はみ出し：正値
        }

        if pointer_pos.y < clip.y {
            dy = pointer_pos.y - clip.y;
        } else if pointer_pos.y > clip.y + clip.height {
            dy = pointer_pos.y - (clip.y + clip.height);
        }

        LayoutPoint { x: dx, y: dy }
    }

    /// 現在テキスト選択ドラッグ中かつ、マウスポインタが要素の可視境界外にあるかを判定
    #[track_caller]
    pub(crate) fn is_drag_autoscroll_active(
        evt_interaction_states: &EventInteractionStates,
        evt_current_pointer_position: &EventCurrentPointerPos,
        rnd_visual: &RenderVisualSecondary,
        out_clip_rects: &OutClipRectsSecondary,
        debug: &DebugStore,
    ) -> bool {
        let Some(id) = evt_interaction_states.pressed else {
            return false;
        };

        let Some(pointer_pos) = evt_current_pointer_position.0 else {
            return false;
        };

        let clip = out_clip_rects.find_or_default(id, debug);

        let user_select = rnd_visual.user_select(id);

        if user_select != UserSelect::Text {
            return false;
        }

        // ポインタが可視クリップ範囲の上下左右からはみ出しているか検証
        let is_out_x = pointer_pos.x < clip.x || pointer_pos.x > clip.x + clip.width;
        let is_out_y = pointer_pos.y < clip.y || pointer_pos.y > clip.y + clip.height;
        is_out_x || is_out_y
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

pub(crate) struct ResolvedGeometry {
    pub(crate) rect: LayoutRect,
    pub(crate) border: EdgeInsets,
    pub(crate) padding: EdgeInsets,
    pub(crate) scroll: LayoutPoint,
}

impl ResolvedGeometry {
    #[inline]
    pub(crate) fn resolved(
        id: Entity,
        sc_offsets: &ScrollOffsetsSecondary,
        lay_resolved_basic: &LayoutResolvedBasicSecondary,
        out_rects: &OutRectsSecondary,
        debug: &DebugStore,
    ) -> Self {
        let basic = lay_resolved_basic.find_or(id, &DEFAULT_BASIC, debug);
        let rect = out_rects.find_or_default(id, debug);
        let scroll = sc_offsets.find_or_default(id, debug);
        let (border, padding) =
            LayoutStore::get_physical_border_padding(rect, basic.border, basic.padding);
        Self {
            rect,
            border,
            padding,
            scroll,
        }
    }

    #[inline]
    pub(crate) fn content_width(&self) -> f32 {
        self.rect.width
            - self.border.right
            - self.border.left
            - self.padding.right
            - self.padding.left
    }

    #[inline]
    pub(crate) fn content_left(&self) -> f32 {
        self.rect.x + self.border.left + self.padding.left
    }

    #[inline]
    pub(crate) fn content_top(&self) -> f32 {
        self.rect.y + self.border.top + self.padding.top
    }

    #[inline]
    pub(crate) fn viewport_size(&self) -> LayoutSize {
        let rect = self.rect;
        let border = self.border;
        let padding = self.padding;
        let content_w =
            (rect.width - border.left - border.right - padding.left - padding.right).max(0.0);
        let content_h =
            (rect.height - border.top - border.bottom - padding.top - padding.bottom).max(0.0);

        LayoutSize::new(content_w, content_h)
    }

    /// 実際の可視サイズから、物理ボーダーとパディングの厚みを引いた内枠の有効表示可能サイズを算出。
    #[inline]
    pub(crate) fn inner_content_size(&self, visible_size: LayoutSize) -> LayoutSize {
        let border = self.border;
        let padding = self.padding;

        let content_w =
            (visible_size.width - border.left - border.right - padding.left - padding.right)
                .max(0.0);
        let content_h =
            (visible_size.height - border.top - border.bottom - padding.top - padding.bottom)
                .max(0.0);

        LayoutSize::new(content_w, content_h)
    }

    pub(crate) fn pressed_local_point(
        &self,
        logical_pos: LayoutPoint,
        text_align: TextAlign,
        align_items: AlignItems,
        text_size: TextLayoutSize,
    ) -> LayoutPoint {
        let align_offset = self.calc_align_offset(text_size, text_align, align_items);
        let rect = self.rect;
        let border = self.border;
        let padding = self.padding;
        let scroll = self.scroll;

        let local_x =
            logical_pos.x - (rect.x + border.left + padding.left + align_offset.x) + scroll.x;
        let local_y =
            logical_pos.y - (rect.y + border.top + padding.top + align_offset.y) + scroll.y;

        LayoutPoint {
            x: local_x,
            y: local_y,
        }
    }

    #[inline]
    pub(crate) fn calc_max_width(&self, auto_wrap: bool) -> Option<f32> {
        let rect = self.rect;
        let border = self.border;
        let padding = self.padding;
        let content_width = rect.width - border.right - border.left - padding.right - padding.left;

        (auto_wrap && content_width > 0.0).then_some(content_width)
    }

    #[inline]
    pub(crate) fn calc_align_offset(
        &self,
        text_size: TextLayoutSize,
        text_align: TextAlign,
        align_items: AlignItems,
    ) -> LayoutPoint {
        let rect = self.rect;
        let border = self.border;
        let padding = self.padding;

        let content_w =
            (rect.width - border.left - border.right - padding.left - padding.right).max(0.0);
        let align_offset_x = match text_align {
            TextAlign::Center => ((content_w - text_size.width) * 0.5).max(0.0),
            TextAlign::Right => (content_w - text_size.width).max(0.0),
            _ => 0.0,
        };

        let content_h =
            (rect.height - border.top - border.bottom - padding.top - padding.bottom).max(0.0);

        // 複数行入力時は標準で上端揃え、単一行は標準で中央揃えにフォールバック
        let align_items_resolved = match align_items {
            AlignItems::Normal if text_size.is_multiline.unwrap_or(false) => AlignItems::Start,
            AlignItems::Normal => AlignItems::Center,
            other => other,
        };

        let align_offset_y = match align_items_resolved {
            AlignItems::Start
            | AlignItems::FlexStart
            | AlignItems::SafeStart
            | AlignItems::SafeFlexStart => 0.0,
            AlignItems::End
            | AlignItems::FlexEnd
            | AlignItems::SafeEnd
            | AlignItems::SafeFlexEnd => (content_h - text_size.height).max(0.0),
            _ => ((content_h - text_size.height) * 0.5).max(0.0), // Center 等
        };

        LayoutPoint {
            x: align_offset_x,
            y: align_offset_y,
        }
    }
}

#[cfg(test)]
mod tests;
