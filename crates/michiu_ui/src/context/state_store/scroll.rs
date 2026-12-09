use crate::{
    ActiveMasksSecondary, CapacityConfig, ChildrenSecondary, ClipRectsSecondary, ComponentMask,
    DEFAULT_FLEX, DebugStore, DirtyLayoutEntitiesVec, DirtyRenderEntitiesVec, Entity,
    InputContentsSparse, LayoutPoint, LayoutSize, LayoutStore, MichiuSoA, OutputStore,
    ParentsSecondary, Position, RectsSecondary, RenderStore, ResolvedBasicSecondary,
    ResolvedFlexSecondary, ResolvedGeometry, ScrollAlignment, ScrollRequest, ScrollbarStylesSparse,
    SystemStore, TaffyNodesSecondary, TaffyTreeEntity, TextBufferSparse, TextContentsSparse,
    TextEngine, TextSpansSparse, UserSelect, Val, VisualPropertiesSecondary, WindowStore,
    define_secondary,
};
use slotmap::SecondaryMap;
use std::time::Instant;

define_secondary!(pub struct ScrollOffsetsSecondary(LayoutPoint));
define_secondary!(pub struct ScrollSizesSecondary(LayoutSize));

pub(crate) struct ScrollStore {
    pub(crate) sc_offsets: ScrollOffsetsSecondary,
    pub(crate) sc_sizes: ScrollSizesSecondary,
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
            sc_offsets: ScrollOffsetsSecondary(SecondaryMap::new()),
            sc_sizes: ScrollSizesSecondary(SecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            sc_offsets: ScrollOffsetsSecondary(SecondaryMap::with_capacity(c.sc_offsets)),
            sc_sizes: ScrollSizesSecondary(SecondaryMap::with_capacity(c.sc_sizes)),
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

impl ScrollStore {
    /// スクロールオフセットを目標位置へクランプした上で代入。
    /// オフセットに変化が生じた場合は true を返し、レイアウトのDirtyマークを打つ。
    #[track_caller]
    pub(crate) fn scroll_to(
        id: Entity,
        mut x: f32,
        mut y: f32,
        win_last_size: Option<LayoutSize>,
        topo_active_masks: &mut ActiveMasksSecondary,
        topo_parents: &ParentsSecondary,
        lay_dirty_entities: &mut DirtyLayoutEntitiesVec,
        lay_taffy_tree: &mut TaffyTreeEntity,
        bar_styles: &mut ScrollbarStylesSparse,
        lay_taffy_nodes: &TaffyNodesSecondary,
        lay_resolved_basic: &ResolvedBasicSecondary,
        sc_offsets: &mut ScrollOffsetsSecondary,
        out_rects: &RectsSecondary,
        sc_sizes: &ScrollSizesSecondary,
        debug: &mut DebugStore,
    ) -> bool {
        let rect = out_rects.find_or_default(id, debug);

        let scroll_size = sc_sizes.find_or_default(id, debug);

        let resolved_geom =
            ResolvedGeometry::resolved(id, sc_offsets, lay_resolved_basic, out_rects, debug);

        let visible_size = WindowStore::calc_visible_size(rect, win_last_size);
        let content_size = resolved_geom.inner_content_size(visible_size);

        // コンテンツサイズと内枠表示領域サイズの差分として、正確な最大スクロール量を算出
        let max_scroll_x = (scroll_size.width - content_size.width).max(0.0);
        let max_scroll_y = (scroll_size.height - content_size.height).max(0.0);

        x = x.clamp(0.0, max_scroll_x);
        y = y.clamp(0.0, max_scroll_y);

        // スロットが存在しない場合はあらかじめ挿入して初期化
        if !sc_offsets.contains_key(id) {
            sc_offsets.insert(id, LayoutPoint::ZERO);
        }

        // 上で入れたばっかなので Some のはず
        let current = sc_offsets.at_mut(id);
        if (current.x - x).abs() > 0.01 || (current.y - y).abs() > 0.01 {
            current.x = x;
            current.y = y;

            // スクロールバー状態の最終スクロール時刻を更新
            if let Some(sb_state) = bar_styles.find_mut(id) {
                sb_state.last_scroll_time = Some(Instant::now());
            }

            // オフセット変化に伴い、子孫全体の絶対座標を再同期させる
            LayoutStore::mark_layout_dirty(
                id,
                topo_active_masks,
                topo_parents,
                lay_dirty_entities,
                lay_taffy_tree,
                lay_taffy_nodes,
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

    pub(crate) fn resolve_pending_scroll_into_view(
        win_last_size: Option<LayoutSize>,
        topo_active_masks: &mut ActiveMasksSecondary,
        topo_parents: &ParentsSecondary,
        lay_dirty_entities: &mut DirtyLayoutEntitiesVec,
        lay_taffy_tree: &mut TaffyTreeEntity,
        bar_styles: &mut ScrollbarStylesSparse,
        lay_taffy_nodes: &TaffyNodesSecondary,
        lay_resolved_basic: &ResolvedBasicSecondary,
        sc_offsets: &mut ScrollOffsetsSecondary,
        focus_pending_scroll_into_view: &mut Option<ScrollRequest>,
        out_rects: &RectsSecondary,
        sc_sizes: &ScrollSizesSecondary,
        debug: &mut DebugStore,
    ) -> bool {
        let Some(req) = focus_pending_scroll_into_view.take() else {
            return false;
        };

        let Some(mut target_rect) = out_rects.find(req.target).copied() else {
            return false;
        };

        // ターゲットの親からルートへ遡り、スクロールコンテナごとに位置を調整
        let mut current = topo_parents.find(req.target).copied().flatten();

        while let Some(ancestor_id) = current {
            let is_scrollable = topo_active_masks
                .find(ancestor_id)
                .is_some_and(|f| f.has(ComponentMask::STYLE_OVERFLOW));
            // この祖先がスクロール可能コンテナ（sc_sizes やスクロールスタイル等で判定）か確認
            // スクロール対象でない単なる箱は素通りする
            if is_scrollable {
                let rect = out_rects.find_or_default(ancestor_id, debug);
                let resolved_geom = ResolvedGeometry::resolved(
                    ancestor_id,
                    sc_offsets,
                    lay_resolved_basic,
                    out_rects,
                    debug,
                );

                // scroll_to と同じ基準で内枠の表示領域サイズを算出
                let visible_size = WindowStore::calc_visible_size(rect, win_last_size);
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
                    let before = sc_offsets.find(ancestor_id).copied().unwrap_or_default();

                    let changed = ScrollStore::scroll_to(
                        ancestor_id,
                        before.x + dx,
                        before.y + dy,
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

                    if changed {
                        let after = sc_offsets.at(ancestor_id);
                        // クランプ後の実際の移動量分だけ target_rect を逆方向にずらし、さらに外側の親スクロールコンテナの計算へ引き継ぐ
                        target_rect.x -= after.x - before.x;
                        target_rect.y -= after.y - before.y;
                    }
                }
            }

            current = topo_parents.find(ancestor_id).copied().flatten();
        }
        true
    }

    #[track_caller]
    pub(crate) fn sync_scrollbar_drag(
        logical_pos: LayoutPoint,
        win_last_size: Option<LayoutSize>,
        topo_active_masks: &mut ActiveMasksSecondary,
        topo_parents: &ParentsSecondary,
        lay_dirty_entities: &mut DirtyLayoutEntitiesVec,
        lay_taffy_tree: &mut TaffyTreeEntity,
        bar_styles: &mut ScrollbarStylesSparse,
        lay_taffy_nodes: &TaffyNodesSecondary,
        lay_resolved_basic: &ResolvedBasicSecondary,
        rnd_dirty_entities: &mut DirtyRenderEntitiesVec,
        sc_offsets: &mut ScrollOffsetsSecondary,
        out_rects: &RectsSecondary,
        sc_sizes: &ScrollSizesSecondary,
        debug: &mut DebugStore,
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

        let active_drag_target = bar_styles.iter().find_map(|(id, state)| {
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
            let sb_state = bar_styles.find_or_default(current_id, debug);
            let container_rect = out_rects.find_or_default(current_id, debug);
            let scroll_size = sc_sizes.find_or_default(current_id, debug);
            (sb_state, container_rect, scroll_size)
        };

        let visible_size = WindowStore::calc_visible_size(container_rect, win_last_size);

        let date = match direction {
            DragDirection::Vertical => {
                let (Some(track_id), Some(thumb_id)) = (sb_state.v_track_id, sb_state.v_thumb_id)
                else {
                    return;
                };
                let track_rect = out_rects.find_or_default(track_id, debug);
                let thumb_rect = out_rects.find_or_default(thumb_id, debug);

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
                let track_rect = *out_rects.at(track_id);
                let thumb_rect = *out_rects.at(thumb_id);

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
                    let current_x = sc_offsets.find(current_id).map_or(0.0, |o| o.x);
                    (current_x, target_scroll)
                }
                DragDirection::Horizontal => {
                    let current_y = sc_offsets.find(current_id).map_or(0.0, |o| o.y);
                    (target_scroll, current_y)
                }
            };

            ScrollStore::scroll_to(
                current_id,
                target_x,
                target_y,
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
        }

        RenderStore::mark_render_dirty(current_id, topo_active_masks, rnd_dirty_entities);
    }

    pub(crate) fn scroll_by(
        id: Entity,
        dx: f32,
        dy: f32,
        win_last_size: Option<LayoutSize>,
        topo_active_masks: &mut ActiveMasksSecondary,
        topo_parents: &ParentsSecondary,
        lay_dirty_entities: &mut DirtyLayoutEntitiesVec,
        lay_taffy_tree: &mut TaffyTreeEntity,
        bar_styles: &mut ScrollbarStylesSparse,
        lay_taffy_nodes: &TaffyNodesSecondary,
        lay_resolved_basic: &ResolvedBasicSecondary,
        sc_offsets: &mut ScrollOffsetsSecondary,
        out_rects: &RectsSecondary,
        sc_sizes: &ScrollSizesSecondary,
        debug: &mut DebugStore,
    ) -> bool {
        let current = sc_offsets.find_or_default(id, debug);
        ScrollStore::scroll_to(
            id,
            current.x + dx,
            current.y + dy,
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
        )
    }

    #[track_caller]
    pub(crate) fn autoscroll_occurred(
        id: Entity,
        win_last_size: Option<LayoutSize>,
        evt_current_pointer_position: Option<LayoutPoint>,
        topo_active_masks: &mut ActiveMasksSecondary,
        topo_parents: &ParentsSecondary,
        lay_dirty_entities: &mut DirtyLayoutEntitiesVec,
        lay_taffy_tree: &mut TaffyTreeEntity,
        bar_styles: &mut ScrollbarStylesSparse,
        lay_taffy_nodes: &TaffyNodesSecondary,
        lay_resolved_basic: &ResolvedBasicSecondary,
        rnd_visual: &VisualPropertiesSecondary,
        sc_offsets: &mut ScrollOffsetsSecondary,
        out_rects: &RectsSecondary,
        out_clip_rects: &ClipRectsSecondary,
        sc_sizes: &ScrollSizesSecondary,
        debug: &mut DebugStore,
    ) -> (bool, Option<LayoutPoint>) {
        // ポインタ位置、またはクリップ領域がない場合
        let Some(pointer_pos) = evt_current_pointer_position else {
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
    pub(crate) fn get_scroll_size(
        id: Entity,
        sys_text_engine: &mut TextEngine,
        sys_text_buffers: &TextBufferSparse,
        cont_text_contents: &TextContentsSparse,
        cont_text_spans: &TextSpansSparse,
        cont_input_contents: &InputContentsSparse,
        topo_active_masks: &ActiveMasksSecondary,
        topo_children: &ChildrenSecondary,
        lay_resolved_basic: &ResolvedBasicSecondary,
        lay_resolved_flex: &ResolvedFlexSecondary,
        bar_styles: &ScrollbarStylesSparse,
        rnd_visual: &VisualPropertiesSecondary,
        out_rects: &RectsSecondary,
        sc_offsets: &ScrollOffsetsSecondary,
        debug: &mut DebugStore,
    ) -> LayoutSize {
        let mut max_x = 0.0f32;
        let mut max_y = 0.0f32;

        let resolved_geom =
            ResolvedGeometry::resolved(id, sc_offsets, lay_resolved_basic, out_rects, debug);

        // 自身に内包されたインラインコンテンツの計測サイズを初期値とする
        if topo_active_masks.at(id).has_input_content() {
            // マスクがあるなら Some のはず
            let contents = cont_input_contents.at(id);
            if let Some(layout_rect) = contents.last_layout {
                max_x = layout_rect.width
                    + contents.caret_width.unwrap_or(contents.default_caret_width);
                max_y = layout_rect.height;
            }
        } else if topo_active_masks.at(id).has_text_content() {
            let auto_wrap = rnd_visual.auto_wrap(id);
            let max_width_opt = resolved_geom.calc_max_width(auto_wrap);

            let buffer =
                SystemStore::get_or_create_text_buffer(id, max_width_opt, sys_text_buffers, || {
                    let text = cont_text_contents.at(id);
                    let font = rnd_visual.font(id);
                    let spans = cont_text_spans.span(id);
                    let flex = lay_resolved_flex.find_or(id, &DEFAULT_FLEX, debug);
                    sys_text_engine.create_buffer(
                        text,
                        &font,
                        flex.text_align,
                        max_width_opt,
                        auto_wrap,
                        spans,
                    )
                });
            let size = TextEngine::get_layout_size(&buffer);
            max_x = size.width;
            max_y = size.height;
        }

        let offset_x = resolved_geom.border.left + resolved_geom.padding.left;
        let offset_y = resolved_geom.border.top + resolved_geom.padding.top;

        // スクロールバー要素のIDを取得して除外対象にする
        let (v_track_opt, h_track_opt) = if let Some(sb_state) = bar_styles.find(id) {
            (sb_state.v_track_id, sb_state.h_track_id)
        } else {
            (None, None)
        };

        let children_list = topo_children.at(id);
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
            let parent_rect = *out_rects.at(id);
            let scroll_offset = sc_offsets.find_or_default(id, debug);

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
}
