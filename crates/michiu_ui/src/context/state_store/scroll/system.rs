use michiu_view::{ViewMut, ViewRef, prelude::ViewGroupExt, view_fn};

use crate::{
    ComponentMask, ContInputSparse, ContTextSpansSparse, ContTextSparse, DEFAULT_FLEX, DebugStore,
    Entity, EventCurrentPointerPos, FocusCurrentScrollReq, LayoutDirtyEntitiesVec, LayoutPoint,
    LayoutResolvedBasicSecondary, LayoutResolvedFlexSecondary, LayoutSize, LayoutStore,
    LayoutTaffyNodesSecondary, LayoutTaffyTree, MichiuSoA, OutClipRectsSecondary,
    OutRectsSecondary, OutputStore, Position, RenderDirtyEntitiesVec, RenderStore,
    RenderVisualSecondary, ResolvedGeometry, ScrollAlignment, ScrollOffsetsSecondary,
    ScrollSizesSecondary, ScrollStore, ScrollbarStylesSparse, SysTextBufferSparse, SysTextEngine,
    SystemStore, TopoChildrenSecondary, TopoMasksSecondary, TopoParentsSecondary, UserSelect, Val,
    WindowLastSize, WindowStore,
};
use std::time::Instant;

impl ScrollStore {
    /// スクロールオフセットを目標位置へクランプした上で代入。
    /// オフセットに変化が生じた場合は true を返し、レイアウトのDirtyマークを打つ。
    #[track_caller]
    #[view_fn]
    pub(crate) fn scroll_to(
        id: Entity,
        mut x: f32,
        mut y: f32,
        target: ViewMut<(
            TopoMasksSecondary,
            LayoutDirtyEntitiesVec,
            LayoutTaffyTree,
            ScrollbarStylesSparse,
            ScrollOffsetsSecondary,
        )>,
        deps: ViewRef<(
            WindowLastSize,
            TopoParentsSecondary,
            LayoutTaffyNodesSecondary,
            LayoutResolvedBasicSecondary,
            OutRectsSecondary,
            ScrollSizesSecondary,
            DebugStore,
        )>,
    ) -> bool {
        let debug = deps.debug_store;

        let rect = deps.out_rects_secondary.find_or_default(id, debug);
        let scroll_size = deps.scroll_sizes_secondary.find_or_default(id, debug);

        let sub_deps = (target.as_view_ref(), deps.as_view()).split_view();
        let resolved_geom = ResolvedGeometry::resolved_new(id, sub_deps);

        let visible_size = WindowStore::calc_visible_size(rect, *deps.window_last_size);
        let content_size = resolved_geom.inner_content_size(visible_size);

        // コンテンツサイズと内枠表示領域サイズの差分として、正確な最大スクロール量を算出
        let max_scroll_x = (scroll_size.width - content_size.width).max(0.0);
        let max_scroll_y = (scroll_size.height - content_size.height).max(0.0);

        x = x.clamp(0.0, max_scroll_x);
        y = y.clamp(0.0, max_scroll_y);

        // スロットが存在しない場合はあらかじめ挿入して初期化
        if !target.scroll_offsets_secondary.contains_key(id) {
            target
                .scroll_offsets_secondary
                .insert(id, LayoutPoint::ZERO);
        }
        // 上で入れたばっかなので Some のはず
        let current = target.scroll_offsets_secondary.at_mut(id);
        if (current.x - x).abs() > 0.01 || (current.y - y).abs() > 0.01 {
            current.x = x;
            current.y = y;

            // スクロールバー状態の最終スクロール時刻を更新
            if let Some(sb_state) = target.scrollbar_styles_sparse.find_mut(id) {
                sb_state.last_scroll_time = Some(Instant::now());
            }
            // オフセット変化に伴い、子孫全体の絶対座標を再同期させる
            LayoutStore::mark_layout_dirty(
                id,
                target.topo_masks_secondary,
                deps.topo_parents_secondary,
                target.layout_dirty_entities_vec,
                target.layout_taffy_tree,
                deps.layout_taffy_nodes_secondary,
                debug,
            );
            true
        } else {
            false
        }
    }

    #[inline]
    pub(crate) fn calc_scroll_delta_1d(
        target_min: f32,
        target_max: f32,
        view_min: f32,
        view_max: f32,
        margin: f32,
        alignment: ScrollAlignment,
    ) -> f32 {
        match alignment {
            ScrollAlignment::Nearest => {
                let padded_min = target_min - margin;
                let padded_max = target_max + margin;
                let target_len = padded_max - padded_min;
                let view_len = view_max - view_min;

                if target_len >= view_len {
                    if padded_min > view_min {
                        padded_min - view_min
                    } else if padded_max < view_max {
                        padded_max - view_max
                    } else {
                        0.0
                    }
                } else if padded_min < view_min {
                    padded_min - view_min
                } else if padded_max > view_max {
                    padded_max - view_max
                } else {
                    0.0
                }
            }
            ScrollAlignment::Start => (target_min - margin) - view_min,
            ScrollAlignment::End => (target_max + margin) - view_max,
            ScrollAlignment::Center => {
                let target_center = f32::midpoint(target_min, target_max);
                let view_center = f32::midpoint(view_min, view_max);
                target_center - view_center
            }
        }
    }

    #[view_fn]
    pub(crate) fn resolve_pending_scroll_into_view(
        target: ViewMut<(
            TopoMasksSecondary,
            LayoutDirtyEntitiesVec,
            LayoutTaffyTree,
            ScrollbarStylesSparse,
            ScrollOffsetsSecondary,
            FocusCurrentScrollReq,
        )>,
        deps: ViewRef<(
            WindowLastSize,
            TopoParentsSecondary,
            LayoutTaffyNodesSecondary,
            LayoutResolvedBasicSecondary,
            OutRectsSecondary,
            ScrollSizesSecondary,
            DebugStore,
        )>,
    ) -> bool {
        let Some(req) = target.focus_current_scroll_req.take() else {
            return false;
        };

        let rects = deps.out_rects_secondary;
        let debug = deps.debug_store;

        let Some(mut target_rect) = rects.find(req.target).copied() else {
            return false;
        };

        // ターゲットの親からルートへ遡り、スクロールコンテナごとに位置を調整
        let mut current = deps
            .topo_parents_secondary
            .find(req.target)
            .copied()
            .flatten();

        while let Some(ancestor_id) = current {
            let is_scrollable = target
                .topo_masks_secondary
                .find(ancestor_id)
                .is_some_and(|f| f.has(ComponentMask::STYLE_OVERFLOW));
            // この祖先がスクロール可能コンテナ（sc_sizes やスクロールスタイル等で判定）か確認
            // スクロール対象でない単なる箱は素通りする
            if is_scrollable {
                let sub_deps = (target.as_view_ref(), deps.as_view()).split_view();
                let resolved_geom = ResolvedGeometry::resolved_new(ancestor_id, sub_deps);

                let rect = rects.find_or_default(ancestor_id, debug);

                // scroll_to と同じ基準で内枠の表示領域サイズを算出
                let visible_size = WindowStore::calc_visible_size(rect, *deps.window_last_size);
                let content_size = resolved_geom.inner_content_size(visible_size);

                // 内枠の左上座標
                let view_min_x = resolved_geom.content_left();
                let view_min_y = resolved_geom.content_top();
                let view_max_x = view_min_x + content_size.width;
                let view_max_y = view_min_y + content_size.height;

                // 余白
                let margin = req.margin;
                let dx = ScrollStore::calc_scroll_delta_1d(
                    target_rect.x - margin,
                    target_rect.x + target_rect.width + margin,
                    view_min_x,
                    view_max_x,
                    margin,
                    req.alignment,
                );
                let dy = ScrollStore::calc_scroll_delta_1d(
                    target_rect.y - margin,
                    target_rect.y + target_rect.height + margin,
                    view_min_y,
                    view_max_y,
                    margin,
                    req.alignment,
                );

                if dx != 0.0 || dy != 0.0 {
                    let before = target
                        .scroll_offsets_secondary
                        .find(ancestor_id)
                        .copied()
                        .unwrap_or_default();

                    let (sub_target, sub_deps) =
                        target.as_view().with_ref(deps.as_view()).into_split_view();
                    let changed = ScrollStore::scroll_to(
                        ancestor_id,
                        before.x + dx,
                        before.y + dy,
                        sub_target,
                        sub_deps,
                    );

                    if changed {
                        let after = target.scroll_offsets_secondary.at(ancestor_id);
                        // クランプ後の実際の移動量分だけ target_rect を逆方向にずらし、さらに外側の親スクロールコンテナの計算へ引き継ぐ
                        target_rect.x -= after.x - before.x;
                        target_rect.y -= after.y - before.y;
                    }
                }
            }

            current = deps
                .topo_parents_secondary
                .find(ancestor_id)
                .copied()
                .flatten();
        }
        true
    }

    #[track_caller]
    #[view_fn]
    pub(crate) fn sync_scrollbar_drag(
        logical_pos: LayoutPoint,
        target: ViewMut<(
            TopoMasksSecondary,
            LayoutDirtyEntitiesVec,
            LayoutTaffyTree,
            ScrollbarStylesSparse,
            RenderDirtyEntitiesVec,
            ScrollOffsetsSecondary,
        )>,
        deps: ViewRef<(
            WindowLastSize,
            TopoParentsSecondary,
            LayoutTaffyNodesSecondary,
            LayoutResolvedBasicSecondary,
            OutRectsSecondary,
            ScrollSizesSecondary,
            DebugStore,
        )>,
    ) {
        #[derive(Clone, Copy, PartialEq, Eq)]
        enum DragDirection {
            Vertical,
            Horizontal,
        }

        #[derive(Clone, Copy, PartialEq)]
        struct SrcrollbarDate {
            track_len: f32,
            thumb_len: f32,
            margin_start: f32,
            margin_end: f32,
            delta_mouse: f32,
            max_scroll_len: f32,
            start_scroll_offset: f32,
        }

        let debug = deps.debug_store;
        let rects = deps.out_rects_secondary;

        let active_drag_target = target
            .scrollbar_styles_sparse
            .iter()
            .find_map(|(id, state)| {
                if state.v_thumb_dragged {
                    Some((id, DragDirection::Vertical))
                } else if state.h_thumb_dragged {
                    Some((id, DragDirection::Horizontal))
                } else {
                    None
                }
            });

        let Some((current_id, direction)) = active_drag_target else {
            return;
        };

        let (sb_state, container_rect, scroll_size) = {
            let sb_state = target
                .scrollbar_styles_sparse
                .find_or_default(current_id, debug);
            let container_rect = rects.find_or_default(current_id, debug);
            let scroll_size = deps
                .scroll_sizes_secondary
                .find_or_default(current_id, debug);
            (sb_state, container_rect, scroll_size)
        };

        let visible_size = WindowStore::calc_visible_size(container_rect, *deps.window_last_size);

        let date = match direction {
            DragDirection::Vertical => {
                let (Some(track_id), Some(thumb_id)) = (sb_state.v_track_id, sb_state.v_thumb_id)
                else {
                    return;
                };
                let track_rect = rects.find_or_default(track_id, debug);
                let thumb_rect = rects.find_or_default(thumb_id, debug);

                let (mut margin_top, mut margin_bottom) = (0.0, 0.0);
                if let Some(ref thumb_style) = sb_state.style.v_thumb {
                    if let Val::Px(val) = thumb_style.inner.basic_layout.margin.top {
                        margin_top = val;
                    }
                    if let Val::Px(val) = thumb_style.inner.basic_layout.margin.bottom {
                        margin_bottom = val;
                    }
                }

                SrcrollbarDate {
                    track_len: track_rect.height,
                    thumb_len: thumb_rect.height,
                    margin_start: margin_top,
                    margin_end: margin_bottom,
                    delta_mouse: logical_pos.y - sb_state.drag_start_mouse.y,
                    max_scroll_len: scroll_size.height - visible_size.height,
                    start_scroll_offset: sb_state.drag_start_offset.y,
                }
            }
            DragDirection::Horizontal => {
                let (Some(track_id), Some(thumb_id)) = (sb_state.h_track_id, sb_state.h_thumb_id)
                else {
                    return;
                };
                let track_rect = *rects.at(track_id);
                let thumb_rect = *rects.at(thumb_id);

                let (mut margin_left, mut margin_right) = (0.0, 0.0);
                if let Some(ref thumb_style) = sb_state.style.h_thumb {
                    if let Val::Px(val) = thumb_style.inner.basic_layout.margin.left {
                        margin_left = val;
                    }
                    if let Val::Px(val) = thumb_style.inner.basic_layout.margin.right {
                        margin_right = val;
                    }
                }

                SrcrollbarDate {
                    track_len: track_rect.width,
                    thumb_len: thumb_rect.width,
                    margin_start: margin_left,
                    margin_end: margin_right,
                    delta_mouse: logical_pos.x - sb_state.drag_start_mouse.x,
                    max_scroll_len: scroll_size.width - visible_size.width,
                    start_scroll_offset: sb_state.drag_start_offset.x,
                }
            }
        };

        // スクロール可動域と割合
        let track_range = date.track_len - date.thumb_len - date.margin_start - date.margin_end;
        if track_range > 0.0 {
            let ratio = date.max_scroll_len / track_range;
            let target_scroll = date.start_scroll_offset + date.delta_mouse * ratio;

            let (target_x, target_y) = match direction {
                DragDirection::Vertical => {
                    let current_x = target
                        .scroll_offsets_secondary
                        .find(current_id)
                        .map_or(0.0, |o| o.x);
                    (current_x, target_scroll)
                }
                DragDirection::Horizontal => {
                    let current_y = target
                        .scroll_offsets_secondary
                        .find(current_id)
                        .map_or(0.0, |o| o.y);
                    (target_scroll, current_y)
                }
            };

            let (target, deps) = target.as_view().with_ref(deps.as_view()).into_split_view();
            ScrollStore::scroll_to(current_id, target_x, target_y, target, deps);
        }

        RenderStore::mark_render_dirty(
            current_id,
            target.topo_masks_secondary,
            target.render_dirty_entities_vec,
        );
    }

    pub(crate) fn scroll_by(
        id: Entity,
        dx: f32,
        dy: f32,
        win_last_size: WindowLastSize,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        bar_styles: &mut ScrollbarStylesSparse,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        lay_resolved_basic: &LayoutResolvedBasicSecondary,
        sc_offsets: &mut ScrollOffsetsSecondary,
        out_rects: &OutRectsSecondary,
        sc_sizes: &ScrollSizesSecondary,
        debug: &DebugStore,
    ) -> bool {
        let current = sc_offsets.find_or_default(id, debug);
        let target = ViewMut::from((
            topo_active_masks,
            lay_dirty_entities,
            lay_taffy_tree,
            bar_styles,
            sc_offsets,
        ));
        let deps = ViewRef::from((
            &win_last_size,
            topo_parents,
            lay_taffy_nodes,
            lay_resolved_basic,
            out_rects,
            sc_sizes,
            debug,
        ));
        ScrollStore::scroll_to(id, current.x + dx, current.y + dy, target, deps)
    }

    #[track_caller]
    pub(crate) fn autoscroll_occurred(
        id: Entity,
        win_last_size: WindowLastSize,
        evt_current_pointer_position: EventCurrentPointerPos,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        bar_styles: &mut ScrollbarStylesSparse,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        lay_resolved_basic: &LayoutResolvedBasicSecondary,
        rnd_visual: &RenderVisualSecondary,
        sc_offsets: &mut ScrollOffsetsSecondary,
        out_rects: &OutRectsSecondary,
        out_clip_rects: &OutClipRectsSecondary,
        sc_sizes: &ScrollSizesSecondary,
        debug: &DebugStore,
    ) -> (bool, Option<LayoutPoint>) {
        // ポインタ位置、またはクリップ領域がない場合
        let Some(pointer_pos) = evt_current_pointer_position.0 else {
            return (false, None);
        };
        let clip = *out_clip_rects.at(id);

        // テキスト選択状態
        let user_select = rnd_visual.user_select(id);
        if user_select != UserSelect::Text {
            return (false, None);
        }

        // はみ出し距離
        let distance = OutputStore::drag_overhang_distance(pointer_pos, clip);
        if distance.x.abs() <= 1.0 && distance.y.abs() <= 1.0 {
            return (false, None);
        }

        // オートスクロール実行
        let speed_factor = 0.15f32;
        let dx = distance.x * speed_factor;
        let dy = distance.y * speed_factor;

        let scroll = ScrollStore::scroll_by(
            id,
            dx,
            dy,
            win_last_size,
            topo_active_masks,
            topo_parents,
            lay_dirty_entities,
            lay_taffy_tree,
            bar_styles,
            lay_taffy_nodes,
            lay_resolved_basic,
            sc_offsets,
            out_rects,
            sc_sizes,
            debug,
        );

        if scroll {
            (true, Some(pointer_pos))
        } else {
            (false, None)
        }
    }

    /// 指定された要素の子要素全体のスクロール領域を親ローカル座標系で算出します。
    #[track_caller]
    #[view_fn]
    pub(crate) fn get_scroll_size(
        e: Entity,
        target: ViewMut<SysTextEngine>,
        deps: ViewRef<(
            SysTextBufferSparse,
            ContTextSparse,
            ContTextSpansSparse,
            ContInputSparse,
            TopoMasksSecondary,
            TopoChildrenSecondary,
            LayoutResolvedBasicSecondary,
            LayoutResolvedFlexSecondary,
            ScrollbarStylesSparse,
            RenderVisualSecondary,
            OutRectsSecondary,
            ScrollOffsetsSecondary,
            DebugStore,
        )>,
    ) -> LayoutSize {
        let sys_text_engine = target;
        let sys_text_buffers = deps.sys_text_buffer_sparse;
        let cont_text_contents = deps.cont_text_sparse;
        let cont_text_spans = deps.cont_text_spans_sparse;
        let cont_input_contents = deps.cont_input_sparse;
        let topo_active_masks = deps.topo_masks_secondary;
        let topo_children = deps.topo_children_secondary;
        let lay_resolved_basic = deps.layout_resolved_basic_secondary;
        let lay_resolved_flex = deps.layout_resolved_flex_secondary;
        let bar_styles = deps.scrollbar_styles_sparse;
        let rnd_visual = deps.render_visual_secondary;
        let out_rects = deps.out_rects_secondary;
        let sc_offsets = deps.scroll_offsets_secondary;
        let debug = deps.debug_store;

        let mut max_x = 0.0f32;
        let mut max_y = 0.0f32;

        let resolved_geom =
            ResolvedGeometry::resolved(e, sc_offsets, lay_resolved_basic, out_rects, debug);

        // 自身に内包されたインラインコンテンツの計測サイズを初期値とする
        if topo_active_masks.at(e).has_input_content() {
            // マスクがあるなら Some のはず
            let contents = cont_input_contents.at(e);
            if let Some(layout_rect) = contents.last_layout {
                max_x = layout_rect.width
                    + contents.caret_width.unwrap_or(contents.default_caret_width);
                max_y = layout_rect.height;
            }
        } else if topo_active_masks.at(e).has_text_content() {
            let auto_wrap = rnd_visual.auto_wrap(e);
            let max_width_opt = resolved_geom.calc_max_width(auto_wrap);

            let buffer =
                SystemStore::get_or_create_text_buffer(e, max_width_opt, sys_text_buffers, || {
                    let text = cont_text_contents.at(e);
                    let font = rnd_visual.font(e);
                    let spans = cont_text_spans.span(e);
                    let flex = lay_resolved_flex.find_or(e, &DEFAULT_FLEX, debug);
                    sys_text_engine.create_buffer(
                        text,
                        &font,
                        flex.text_align,
                        max_width_opt,
                        auto_wrap,
                        spans,
                    )
                });
            let size = SysTextEngine::get_layout_size(&buffer);
            max_x = size.width;
            max_y = size.height;
        }

        let offset_x = resolved_geom.border.left + resolved_geom.padding.left;
        let offset_y = resolved_geom.border.top + resolved_geom.padding.top;

        // スクロールバー要素のIDを取得して除外対象にする
        let (v_track_opt, h_track_opt) = if let Some(sb_state) = bar_styles.find(e) {
            (sb_state.v_track_id, sb_state.h_track_id)
        } else {
            (None, None)
        };

        let children_list = topo_children.at(e);
        for &child_id in children_list {
            // スクロールバーのトラックはサイズ計算から除外
            if Some(child_id) == v_track_opt || Some(child_id) == h_track_opt {
                continue;
            }

            // フロー外要素はスクロール領域サイズ計算から除外
            let is_out_of_flow = lay_resolved_basic
                .find(child_id)
                .is_some_and(|l| matches!(l.position, Position::Absolute | Position::Fixed));

            if is_out_of_flow {
                continue;
            }

            let child_rect = *out_rects.at(child_id);
            let parent_rect = *out_rects.at(e);
            let scroll_offset = sc_offsets.find_or_default(e, debug);

            // 親の左上（border+padding除外）を原点 (0,0) とした子要素の右下端
            let local_right =
                child_rect.x - parent_rect.x + scroll_offset.x + child_rect.width - offset_x;
            let local_bottom =
                child_rect.y - parent_rect.y + scroll_offset.y + child_rect.height - offset_y;

            max_x = max_x.max(local_right);
            max_y = max_y.max(local_bottom);
        }

        LayoutSize::new(max_x, max_y)
    }

    #[inline]
    pub(crate) fn clear_scroll_size(target: ViewMut<ScrollSizesSecondary>) {
        target.unpack().clear();
    }

    #[inline]
    #[view_fn]
    pub(crate) fn resolve_scroll_size(
        e: Entity,
        target: ViewMut<(SysTextEngine, ScrollSizesSecondary)>,
        deps: ViewRef<(
            SysTextBufferSparse,
            ContTextSparse,
            ContTextSpansSparse,
            ContInputSparse,
            TopoMasksSecondary,
            TopoChildrenSecondary,
            LayoutResolvedBasicSecondary,
            LayoutResolvedFlexSecondary,
            ScrollbarStylesSparse,
            RenderVisualSecondary,
            OutRectsSecondary,
            ScrollOffsetsSecondary,
            DebugStore,
        )>,
    ) {
        let has_overflow = deps
            .topo_masks_secondary
            .at(e)
            .has(ComponentMask::STYLE_OVERFLOW);
        if !has_overflow {
            return;
        }

        let size = ScrollStore::get_scroll_size(e, target.narrow(), deps.narrow());
        target.scroll_sizes_secondary.insert(e, size);
    }
}
