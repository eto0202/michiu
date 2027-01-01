use crate::{
    AlignItems, DEFAULT_BASIC, DebugStore, EdgeInsets, Entity, EventCurrentPointerPos,
    EventInteractionStates, LayoutBasics, LayoutPoint, LayoutRect, LayoutResolvedBasics,
    LayoutSize, LayoutStore, LayoutTaffyNodes, LayoutTaffyTree, MichiuSoA, OutClipRects,
    OutPrevClipRects, OutPrevRects, OutRects, OutputStore, Position, RenderVisuals, ScrollOffsets,
    TextAlign, TextLayoutSize, TopoMasks, TopoParents, UserSelect, Val, WindowLastSize,
    WindowVisibilityMargin,
};
use michiu_view::{ViewMut, ViewRef, view_fn};

impl OutputStore {
    #[inline]
    pub(crate) fn swap_buffer(
        v_mut: ViewMut<(OutRects, OutPrevRects, OutClipRects, OutPrevClipRects)>,
    ) {
        let (rects, prev_rects, clip, prev_clip) = v_mut.unpack();
        std::mem::swap(&mut rects.0, &mut prev_rects.0);
        std::mem::swap(&mut clip.0, &mut prev_clip.0);
        rects.clear();
        clip.clear();
    }

    #[track_caller]
    #[inline]
    pub(crate) fn has_parent_changed(
        e: Entity,
        v_ref: ViewRef<(
            TopoMasks,
            TopoParents,
            OutRects,
            OutClipRects,
            OutPrevRects,
            OutPrevClipRects,
        )>,
    ) -> bool {
        let (masks, parents, rects, clip, p_rects, p_clip) = v_ref.unpack();
        let Some(parent_id) = *parents.at(e) else {
            return false;
        };

        p_rects.find(parent_id) != rects.find(parent_id)
            || p_clip.find(parent_id) != clip.find(parent_id)
            || masks.at(parent_id).has_queued_layout()
    }

    /// ウィンドウ範囲内に要素の可視領域が一部でも重なっているか（可視かどうか）
    #[inline]
    pub(crate) fn intersects_window(
        e: Entity,
        visibility_margin: WindowVisibilityMargin,
        v_ref: ViewRef<(WindowLastSize, OutRects)>,
    ) -> bool {
        let (window_size, rects) = v_ref.unpack();
        let Some(self_rect) = rects.find(e) else {
            return false;
        };

        let size = window_size.unwrap_or_default();

        // 幅・高さが0以下ならそもそも見えない
        if self_rect.width <= 0.0
            || self_rect.height <= 0.0
            || size.width <= 0.0
            || size.height <= 0.0
        {
            return false;
        }

        let m = visibility_margin.unwrap_or_default();

        let window_rect = LayoutRect {
            x: 0.0,
            y: 0.0,
            width: size.width + m.width,
            height: size.height + m.height,
        };

        self_rect.intersect(&window_rect).has_area()
    }

    /// 指定の要素（target）の可視領域と一部でも重なっているか
    #[inline]
    pub(crate) fn intersects_rect(
        e: Entity,
        target: Entity,
        visibility_margin: WindowVisibilityMargin,
        rects: ViewRef<OutRects>,
    ) -> bool {
        let Some(self_rect) = rects.find(e) else {
            return false;
        };
        let Some(target_rect) = rects.find(target) else {
            return false;
        };

        if self_rect.width <= 0.0
            || self_rect.height <= 0.0
            || target_rect.width <= 0.0
            || target_rect.height <= 0.0
        {
            return false;
        }

        let m = visibility_margin.unwrap_or_default();

        let margin_rect = LayoutRect {
            x: target_rect.x,
            y: target_rect.y,
            width: target_rect.width + m.width,
            height: target_rect.height + m.height,
        };

        self_rect.intersect(&margin_rect).has_area()
    }

    #[track_caller]
    #[view_fn]
    pub(crate) fn calc_local_rect(
        e: Entity,
        v_ref: ViewRef<(
            WindowLastSize,
            TopoParents,
            LayoutTaffyTree,
            LayoutTaffyNodes,
            LayoutBasics,
            OutRects,
            OutClipRects,
            ScrollOffsets,
            DebugStore,
        )>,
    ) -> (LayoutRect, LayoutRect) {
        let window_size = v_ref.window_last_size.unwrap_or_default();
        let initial_clip = LayoutRect::new(0.0, 0.0, window_size.width, window_size.height);
        let local_rect = LayoutStore::local_rect_from_taffy(e, v_ref.narrow());

        let position = v_ref
            .layout_basics
            .find(e)
            .map_or(Position::default(), |l| l.position);

        // Fixed の場合は親を一切無視し、ウィンドウ原点・ウィンドウクリップを即座に返す
        if position == Position::Fixed {
            return (local_rect, initial_clip);
        }

        let is_absolute = position == Position::Absolute;

        // 基準となる親を決定
        let target_parent_id = if is_absolute {
            // Absolute の場合、Static 以外の直近の祖先を遡って探す
            let mut curr = *v_ref.topo_parents.at(e);
            loop {
                match curr {
                    Some(p) => {
                        let pos = v_ref
                            .layout_basics
                            .find(p)
                            .map_or(Position::default(), |l| l.position);
                        if pos != Position::Static {
                            break Some(p);
                        }
                        curr = *v_ref.topo_parents.at(p);
                    }
                    None => break None,
                }
            }
        } else {
            // 通常フローは直近の親
            *v_ref.topo_parents.at(e)
        };

        // ルート要素、または Absolute で祖先に Static 以外がない場合
        let Some(parent) = target_parent_id else {
            return (local_rect, initial_clip);
        };

        let (Some(&parent_rect), Some(&parent_clip)) = (
            v_ref.out_rects.find(parent),
            v_ref.out_clip_rects.find(parent),
        ) else {
            return (local_rect, initial_clip);
        };

        // Absolute の場合はスクロールオフセットを直近親から引かない
        let parent_scroll = if is_absolute {
            LayoutPoint::ZERO
        } else {
            v_ref
                .scroll_offsets
                .find_or_default(parent, v_ref.debug_store)
        };

        let abs_x = parent_rect.x + local_rect.x - parent_scroll.x;
        let abs_y = parent_rect.y + local_rect.y - parent_scroll.y;

        let abs_rect = LayoutRect::new(abs_x, abs_y, local_rect.width, local_rect.height);

        (abs_rect, parent_clip)
    }

    /// 単位（Px, Percent, Auto）を親要素のサイズまたはウィンドウ基準をベースに物理ピクセルへ解決します。
    #[track_caller]
    pub(crate) fn val_to_px(
        e: Entity,
        val: Val,
        is_width: bool,
        v_ref: ViewRef<(WindowLastSize, TopoParents, OutRects, DebugStore)>,
    ) -> f32 {
        let (window_size, parents, rects, debug) = v_ref.unpack();
        // 親要素（またはウィンドウ）の基準サイズを取得
        let get_parent_ref = || {
            let parent_size = parents
                .at(e)
                .and_then(|p_id| rects.find(p_id))
                .map(|r| LayoutSize::new(r.width, r.height));

            let ref_size = parent_size.or(window_size.0).unwrap_or_default();
            if is_width {
                ref_size.width
            } else {
                ref_size.height
            }
        };

        // 前フレームで確定している自身の Taffy 結果を取得
        let prev_size = rects
            .find(e)
            .map(|r| if is_width { r.width } else { r.height });

        match val {
            // 固定値・割合
            Val::Px(v) => v,
            Val::Percent(p) => get_parent_ref() * (p / 100.0),
            // 枠いっぱいに広げる
            Val::Stretch => prev_size.unwrap_or_else(get_parent_ref),
            // 前フレームの Taffy 計算値をベースにする
            Val::Auto | Val::Content => {
                let r = rects.find_or_default(e, debug);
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
    #[inline]
    #[view_fn]
    pub(crate) fn is_drag_autoscroll_active(
        v_ref: ViewRef<(
            EventInteractionStates,
            EventCurrentPointerPos,
            RenderVisuals,
            OutClipRects,
            DebugStore,
        )>,
    ) -> bool {
        let Some(e) = v_ref.event_interaction_states.pressed else {
            return false;
        };
        let Some(pointer_pos) = v_ref.event_current_pointer_pos.0 else {
            return false;
        };

        let clip = v_ref.out_clip_rects.find_or_default(e, v_ref.debug_store);
        let user_select = v_ref.render_visuals.user_select(e);

        if user_select != UserSelect::Text {
            return false;
        }

        // ポインタが可視クリップ範囲の上下左右からはみ出しているか検証
        let is_out_x = pointer_pos.x < clip.x || pointer_pos.x > clip.x + clip.width;
        let is_out_y = pointer_pos.y < clip.y || pointer_pos.y > clip.y + clip.height;
        is_out_x || is_out_y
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
    #[view_fn]
    pub(crate) fn resolved(
        e: Entity,
        v_ref: ViewRef<(ScrollOffsets, LayoutResolvedBasics, OutRects, DebugStore)>,
    ) -> Self {
        let debug = v_ref.debug_store;

        let basic = v_ref
            .layout_resolved_basics
            .find_or(e, &DEFAULT_BASIC, debug);
        let rect = v_ref.out_rects.find_or_default(e, debug);
        let scroll = v_ref.scroll_offsets.find_or_default(e, debug);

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
    pub(crate) fn content_height(&self) -> f32 {
        self.rect.height
            - self.border.top
            - self.border.bottom
            - self.padding.top
            - self.padding.bottom
    }

    #[inline]
    pub(crate) fn content_left(&self) -> f32 {
        self.rect.x + self.border.left + self.padding.left
    }

    #[inline]
    pub(crate) fn content_top(&self) -> f32 {
        self.rect.y + self.border.top + self.padding.top
    }

    /// 実際の可視サイズ
    #[inline]
    pub(crate) fn content_size(&self) -> LayoutSize {
        let content_w = self.content_width().max(0.0);
        let content_h = self.content_height().max(0.0);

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
        let content_width = self.content_width();
        (auto_wrap && content_width > 0.0).then_some(content_width)
    }

    #[inline]
    pub(crate) fn calc_align_offset(
        &self,
        text_size: TextLayoutSize,
        text_align: TextAlign,
        align_items: AlignItems,
    ) -> LayoutPoint {
        let content_w = self.content_width().max(0.0);
        let content_h = self.content_height().max(0.0);

        let align_offset_x = match text_align {
            TextAlign::Center => ((content_w - text_size.width) * 0.5).max(0.0),
            TextAlign::Right => (content_w - text_size.width).max(0.0),
            _ => 0.0,
        };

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
