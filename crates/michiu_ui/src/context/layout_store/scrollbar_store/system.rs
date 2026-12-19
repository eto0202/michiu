use crate::{
    BasicLayout, DEFAULT_BASIC, DEFAULT_FLEX, DebugStore, Display, Entity, EventInteractionStates,
    LayoutBaseBasicSecondary, LayoutBasicSecondary, LayoutDirtyEntitiesVec, LayoutFlexSecondary,
    LayoutPoint, LayoutResolvedBasicSecondary, LayoutResolvedFlexSecondary, LayoutStore,
    LayoutTaffyNodesSecondary, LayoutTaffyTree, Length, MichiuSoA, OutRectsSecondary, Rect,
    RenderActiveTransitionsSparse, RenderBaseVisualSecondary, RenderDirtyEntitiesVec,
    RenderInteractionSecondary, RenderStore, RenderVisualSecondary, ResolvedGeometry,
    ScrollOffsetsSecondary, ScrollSizesSecondary, ScrollStore, ScrollbarDisplay, ScrollbarStore,
    ScrollbarStylesSparse, Size, TaffyResultTraceExt, TopoMasksSecondary, TopoParentsSecondary,
    Val, WindowLastSize, WindowStore, scrollbar_store::ScrollbarComponent,
};
use michiu_view::{ViewMut, ViewRef, prelude::ViewGroupExt, view_fn};
use smallvec::SmallVec;
use std::time::{Duration, Instant};

impl ScrollbarStore {
    #[inline]
    pub(crate) fn get_scrollbar_dirty_ids(
        bar_styles: &mut ScrollbarStylesSparse,
    ) -> SmallVec<[Entity; 4]> {
        let mut dirty_ids = SmallVec::<[Entity; 4]>::new();

        for (id, state) in bar_styles.iter_mut() {
            if state.v_thumb_dragged || state.h_thumb_dragged {
                state.v_thumb_dragged = false;
                state.h_thumb_dragged = false;
                dirty_ids.push(id);
            }
        }
        dirty_ids
    }

    #[track_caller]
    pub(crate) fn hit_decision_entity_scrollbar(
        target_id: Entity,
        pointer_pos: LayoutPoint,
        win_last_size: WindowLastSize,
        evt_interaction_states: &mut EventInteractionStates,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        bar_styles: &mut ScrollbarStylesSparse,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        lay_resolved_basic: &LayoutResolvedBasicSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
        sc_offsets: &mut ScrollOffsetsSecondary,
        out_rects: &OutRectsSecondary,
        sc_sizes: &ScrollSizesSecondary,
        debug: &DebugStore,
    ) -> bool {
        let Some((c_id, component)) = bar_styles.iter().find_map(|(c_id, sb_state)| {
            if sb_state.v_thumb_id == Some(target_id) {
                Some((c_id, ScrollbarComponent::VThumb))
            } else if sb_state.h_thumb_id == Some(target_id) {
                Some((c_id, ScrollbarComponent::HThumb))
            } else if sb_state.v_track_id == Some(target_id) {
                Some((c_id, ScrollbarComponent::VTrack))
            } else if sb_state.h_track_id == Some(target_id) {
                Some((c_id, ScrollbarComponent::HTrack))
            } else {
                None
            }
        }) else {
            return false;
        };

        // 親スクロールコンテナ
        let sb_state = bar_styles.at(c_id);
        let container_rect = out_rects.find_or_default(c_id, debug);
        let scroll_size = sc_sizes.find_or_default(c_id, debug);
        let offset = sc_offsets.find_or_default(c_id, debug);

        match component {
            ScrollbarComponent::VThumb | ScrollbarComponent::HThumb => {
                // サムをクリックした場合：ドラッグを開始
                if let Some(st) = bar_styles.find_mut(c_id) {
                    if component == ScrollbarComponent::VThumb {
                        st.v_thumb_dragged = true;
                    } else {
                        st.h_thumb_dragged = true;
                    }
                    st.drag_start_mouse = pointer_pos;
                    st.drag_start_offset = offset;
                }
                evt_interaction_states.pressed = Some(target_id);
                RenderStore::mark_render_dirty(target_id, topo_active_masks, rnd_dirty_entities);
            }
            ScrollbarComponent::VTrack | ScrollbarComponent::HTrack => {
                // レールをクリックした場合：ダイレクトジャンプスクロールを実行
                let is_vertical = component == ScrollbarComponent::VTrack;
                let thumb_id = if is_vertical {
                    sb_state.v_thumb_id
                } else {
                    sb_state.h_thumb_id
                };

                // ヒット先があるなら Some のはず
                let track_rect = out_rects.find_or_default(target_id, debug);
                let thumb_rect = thumb_id
                    .and_then(|i| out_rects.find(i).copied())
                    .unwrap_or_default();
                let visible_size = WindowStore::calc_visible_size(container_rect, win_last_size);

                // 縦・横の計算用パラメータ
                let (pointer_coord, track_coord, track_len, thumb_len, scroll_total, visible_total) =
                    if is_vertical {
                        (
                            pointer_pos.y,
                            track_rect.y,
                            track_rect.height,
                            thumb_rect.height,
                            scroll_size.height,
                            visible_size.height,
                        )
                    } else {
                        (
                            pointer_pos.x,
                            track_rect.x,
                            track_rect.width,
                            thumb_rect.width,
                            scroll_size.width,
                            visible_size.width,
                        )
                    };

                let relative_pos = pointer_coord - track_coord;
                let track_range = track_len - thumb_len;
                let scroll_ratio = if track_range > 0.0 {
                    ((relative_pos - thumb_len * 0.5) / track_range).clamp(0.0, 1.0)
                } else {
                    0.0
                };

                let target_val = scroll_ratio * (scroll_total - visible_total);
                let (target_x, target_y) = if is_vertical {
                    (offset.x, target_val)
                } else {
                    (target_val, offset.y)
                };

                ScrollStore::scroll_to(
                    c_id,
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

                let new_offset = sc_offsets.find_or_default(c_id, debug);
                if let Some(st) = bar_styles.find_mut(c_id) {
                    if is_vertical {
                        st.v_thumb_dragged = true;
                    } else {
                        st.h_thumb_dragged = true;
                    }
                    st.drag_start_mouse = pointer_pos;
                    st.drag_start_offset = new_offset;
                }

                evt_interaction_states.pressed = thumb_id;
                if let Some(tid) = thumb_id {
                    RenderStore::mark_render_dirty(tid, topo_active_masks, rnd_dirty_entities);
                }
            }
        }
        true
    }

    // 表示状態と不透明度の計算
    #[inline]
    fn calc_visibility_opacity(
        display: ScrollbarDisplay,
        last_scroll_time: Option<Instant>,
        show_bar: bool,
    ) -> (bool, f32) {
        if !show_bar || display == ScrollbarDisplay::None {
            return (false, 1.0);
        }
        match display {
            ScrollbarDisplay::Always | ScrollbarDisplay::Auto => (true, 1.0),
            ScrollbarDisplay::Transient => {
                let Some(last) = last_scroll_time else {
                    return (false, 1.0);
                };

                let elapsed = last.elapsed();
                if elapsed < Duration::from_secs(1) {
                    (true, 1.0)
                } else if elapsed < Duration::from_millis(1500) {
                    let opacity = 1.0 - (elapsed.as_secs_f32() - 1.0) / 0.5;
                    (true, opacity)
                } else {
                    (false, 1.0)
                }
            }
            ScrollbarDisplay::None => (false, 1.0),
        }
    }

    // トラック有効長の計算
    #[inline]
    fn calculate_track_len(
        visible_dim: f32,
        border_start: f32,
        border_end: f32,
        show_other: bool,
        scrollbar_width: f32,
    ) -> f32 {
        let extra = if show_other { scrollbar_width } else { 0.0 };
        (visible_dim - border_start - border_end - extra).max(0.0)
    }

    // つまみの物理サイズと位置の計算
    #[inline]
    fn calculate_thumb_geometry(
        track_len: f32,
        visible_len: f32,
        scroll_len: f32,
        current_scroll_val: f32,
        scrollbar_width: f32,
        ext: &ExtractedThumb,
    ) -> (f32, f32, f32, f32) {
        let view_ratio = if scroll_len > 0.0 {
            (visible_len / scroll_len).min(1.0)
        } else {
            1.0
        };

        let calculated_len = ext.initial_len * view_ratio;
        let thumb_len = calculated_len
            .max(ext.min_len)
            .min(ext.max_len)
            .min(track_len);

        let scroll_ratio = if scroll_len > visible_len {
            (current_scroll_val / (scroll_len - visible_len)).clamp(0.0, 1.0)
        } else {
            0.0
        };

        let max_thumb_pos = (track_len - thumb_len - ext.margin_start - ext.margin_end).max(0.0);
        let thumb_main_pos = max_thumb_pos * scroll_ratio;

        let thumb_cross_len = if let Some(w) = ext.cross_size_override {
            w.min(scrollbar_width)
        } else {
            scrollbar_width
        };

        let thumb_cross_pos = if ext.pad_end > 0.0 {
            scrollbar_width - thumb_cross_len - ext.pad_end
        } else if ext.pad_start > 0.0 {
            ext.pad_start
        } else {
            (scrollbar_width - thumb_cross_len) * 0.5
        };

        (thumb_len, thumb_main_pos, thumb_cross_len, thumb_cross_pos)
    }

    #[track_caller]
    #[view_fn]
    pub(crate) fn sync_bar_styles(
        target: ViewMut<(
            LayoutTaffyTree,
            LayoutBasicSecondary,
            LayoutBaseBasicSecondary,
            LayoutResolvedBasicSecondary,
            LayoutResolvedFlexSecondary,
            RenderVisualSecondary,
            RenderBaseVisualSecondary,
        )>,
        deps: ViewRef<(
            WindowLastSize,
            TopoMasksSecondary,
            TopoParentsSecondary,
            LayoutTaffyNodesSecondary,
            LayoutFlexSecondary,
            ScrollbarStylesSparse,
            RenderInteractionSecondary,
            RenderActiveTransitionsSparse,
            OutRectsSecondary,
            ScrollOffsetsSecondary,
            ScrollSizesSecondary,
            DebugStore,
        )>,
    ) {
        let debug = deps.debug_store;
        let scrollbar_ids = deps.scrollbar_styles_sparse.keys();

        for id in scrollbar_ids {
            let sb_state = deps.scrollbar_styles_sparse.at(id);
            let sb_width = sb_state.style.width;
            let sb_display = sb_state.style.display;
            let sb_time = sb_state.last_scroll_time;

            let rect = deps.out_rects_secondary.find_or_default(id, debug);
            let scroll_size = deps.scroll_sizes_secondary.find_or_default(id, debug);
            let current_scroll = deps.scroll_offsets_secondary.find_or_default(id, debug);

            let sub_deps = (target.as_view_ref(), deps.as_view()).split_view();
            let resolved_geom = ResolvedGeometry::resolved_new(id, sub_deps);
            let border = resolved_geom.border;
            let (b_t, b_r, b_b, b_l) = (border.top, border.right, border.bottom, border.left);

            let visible_size = WindowStore::calc_visible_size(rect, *deps.window_last_size);
            let (height, width) = (visible_size.height, visible_size.width);

            let content_size = resolved_geom.inner_content_size(visible_size);

            let show_v = scroll_size.height > content_size.height;
            let show_h = scroll_size.width > content_size.width;

            // トラックデフォルト長の計算
            let track_h_default =
                ScrollbarStore::calculate_track_len(height, b_t, b_b, show_h, sb_width);
            let track_w = ScrollbarStore::calculate_track_len(width, b_l, b_r, show_v, sb_width);

            // 縦トラック (V-Track) の同期
            if let Some(v_track) = sb_state.v_track_id {
                let (visible, opacity) =
                    ScrollbarStore::calc_visibility_opacity(sb_display, sb_time, show_v);
                if visible {
                    let mut track_h = track_h_default;
                    if let Some(ref track_style) = sb_state.style.v_track
                        && let Val::Px(val) = track_style.inner.basic_layout.size.height
                    {
                        track_h = val;
                    }
                    ScrollbarStore::update_scrollbar_entity(
                        v_track,
                        Size::new(Val::Px(sb_width), Val::Px(track_h)),
                        Rect::new(Val::Px(0.0), Val::Px(0.0), Val::Auto, Val::Auto),
                        opacity,
                        target.narrow(),
                        deps.narrow(),
                    );
                } else {
                    ScrollbarStore::hide_scrollbar_entity(v_track, target.narrow(), deps.narrow());
                }
            }

            // 縦つまみ (V-Thumb) の同期
            if let Some(v_thumb) = sb_state.v_thumb_id {
                let (visible, opacity) =
                    ScrollbarStore::calc_visibility_opacity(sb_display, sb_time, show_v);
                if visible {
                    let mut ext = ExtractedThumb::new(track_h_default);

                    if let Some(ref thumb_style) = sb_state.style.v_thumb {
                        let basic = &thumb_style.inner.basic_layout;
                        ext.thumb(basic, true);
                    }

                    let (h, y, w, x) = ScrollbarStore::calculate_thumb_geometry(
                        track_h_default,
                        height,
                        scroll_size.height,
                        current_scroll.y,
                        sb_width,
                        &ext,
                    );

                    ScrollbarStore::update_scrollbar_entity(
                        v_thumb,
                        Size::new(Val::Px(w), Val::Px(h)),
                        Rect::new(Val::Px(y), Val::Auto, Val::Auto, Val::Px(x)),
                        opacity,
                        target.narrow(),
                        deps.narrow(),
                    );
                } else {
                    ScrollbarStore::hide_scrollbar_entity(v_thumb, target.narrow(), deps.narrow());
                }
            }

            // 横トラック (H-Track) の同期
            if let Some(h_track) = sb_state.h_track_id {
                let (visible, opacity) =
                    ScrollbarStore::calc_visibility_opacity(sb_display, sb_time, show_h);
                if visible {
                    ScrollbarStore::update_scrollbar_entity(
                        h_track,
                        Size::new(Val::Px(track_w), Val::Px(sb_width)),
                        Rect::new(Val::Auto, Val::Auto, Val::Px(0.0), Val::Px(0.0)),
                        opacity,
                        target.narrow(),
                        deps.narrow(),
                    );
                } else {
                    ScrollbarStore::hide_scrollbar_entity(h_track, target.narrow(), deps.narrow());
                }
            }

            // 横つまみ (H-Thumb) の同期
            if let Some(h_thumb) = sb_state.h_thumb_id {
                let (visible, opacity) =
                    ScrollbarStore::calc_visibility_opacity(sb_display, sb_time, show_h);
                if visible {
                    let mut ext = ExtractedThumb::new(track_w);

                    if let Some(ref thumb_style) = sb_state.style.h_thumb {
                        let basic = &thumb_style.inner.basic_layout;
                        ext.thumb(basic, false);
                    }

                    let (w, x, h, y) = ScrollbarStore::calculate_thumb_geometry(
                        track_w,
                        width,
                        scroll_size.width,
                        current_scroll.x,
                        sb_width,
                        &ext,
                    );

                    ScrollbarStore::update_scrollbar_entity(
                        h_thumb,
                        Size::new(Val::Px(w), Val::Px(h)),
                        Rect::new(Val::Px(y), Val::Auto, Val::Auto, Val::Px(x)),
                        opacity,
                        target.narrow(),
                        deps.narrow(),
                    );
                } else {
                    ScrollbarStore::hide_scrollbar_entity(h_thumb, target.narrow(), deps.narrow());
                }
            }
        }
    }

    /// スクロールバー用要素のレイアウト情報を同期して更新。
    fn update_scrollbar_entity_layout(
        id: Entity,
        size: Size<Val>,
        inset: Rect<Val>,
        lay_basic: &mut LayoutBasicSecondary,
        lay_base_basic: &mut LayoutBaseBasicSecondary,
    ) {
        let layouts = [lay_basic.find_mut(id), lay_base_basic.find_mut(id)];

        for layout in layouts.into_iter().flatten() {
            layout.display = Display::Flex;
            layout.size = size;
            layout.inset = inset;
        }
    }

    /// スクロールバー用要素の不透明度（解決値と静的ベース値）を同時同期して更新します。
    #[inline]
    fn update_scrollbar_entity_opacity(
        id: Entity,
        opacity: f32,
        rnd_visual: &mut RenderVisualSecondary,
        rnd_base_visual: &mut RenderBaseVisualSecondary,
    ) {
        let visuals = [rnd_visual.find_mut(id), rnd_base_visual.find_mut(id)];

        for vis in visuals.into_iter().flatten() {
            vis.opacity = Some(opacity);
        }
    }

    /// スクロールバー用要素（TrackやThumb）のレイアウト、不透明度、Taffyスタイルへの反映を一括して同期更新します。
    #[inline]
    #[view_fn]
    fn update_scrollbar_entity(
        e: Entity,
        size: Size<Val>,
        inset: Rect<Val>,
        opacity: f32,
        target: ViewMut<(
            LayoutTaffyTree,
            LayoutBasicSecondary,
            LayoutBaseBasicSecondary,
            LayoutResolvedBasicSecondary,
            LayoutResolvedFlexSecondary,
            RenderVisualSecondary,
            RenderBaseVisualSecondary,
        )>,
        deps: ViewRef<(
            TopoMasksSecondary,
            TopoParentsSecondary,
            LayoutTaffyNodesSecondary,
            LayoutFlexSecondary,
            ScrollbarStylesSparse,
            RenderInteractionSecondary,
            RenderActiveTransitionsSparse,
            DebugStore,
        )>,
    ) {
        let topo_active_masks = deps.topo_masks_secondary;
        let topo_parents = deps.topo_parents_secondary;
        let lay_taffy_tree = target.layout_taffy_tree;
        let lay_basic = target.layout_basic_secondary;
        let lay_base_basic = target.layout_base_basic_secondary;
        let lay_resolved_basic = target.layout_resolved_basic_secondary;
        let lay_resolved_flex = target.layout_resolved_flex_secondary;
        let lay_taffy_nodes = deps.layout_taffy_nodes_secondary;
        let lay_flex = deps.layout_flex_secondary;
        let bar_styles = deps.scrollbar_styles_sparse;
        let rnd_visual = target.render_visual_secondary;
        let rnd_base_visual = target.render_base_visual_secondary;
        let rnd_interaction = deps.render_interaction_secondary;
        let rnd_active_transitions = deps.render_active_transitions_sparse;
        let debug = deps.debug_store;

        ScrollbarStore::update_scrollbar_entity_layout(e, size, inset, lay_basic, lay_base_basic);
        ScrollbarStore::update_scrollbar_entity_opacity(e, opacity, rnd_visual, rnd_base_visual);

        // 変更されたスクロールバー要素のキャッシュを更新
        LayoutStore::update_resolved_active_layout_cache(
            e,
            topo_active_masks,
            topo_parents,
            lay_resolved_basic,
            lay_resolved_flex,
            lay_basic,
            lay_flex,
            rnd_visual,
            rnd_interaction,
            rnd_active_transitions,
            debug,
        );

        let basic = lay_resolved_basic.find_or(e, &DEFAULT_BASIC, debug);
        let flex = lay_resolved_flex.find_or(e, &DEFAULT_FLEX, debug);

        LayoutStore::set_taffy_style(
            e,
            basic,
            flex,
            lay_taffy_tree,
            lay_taffy_nodes,
            bar_styles,
            debug,
        );
    }

    /// スクロールバー用要素をレイアウト上から安全に隠します。
    #[track_caller]
    #[inline]
    #[view_fn]
    fn hide_scrollbar_entity(
        id: Entity,
        target: ViewMut<(
            LayoutTaffyTree,
            LayoutBasicSecondary,
            LayoutBaseBasicSecondary,
        )>,
        deps: ViewRef<(LayoutTaffyNodesSecondary, DebugStore)>,
    ) {
        let layouts = [
            target.layout_basic_secondary.find_mut(id),
            target.layout_base_basic_secondary.find_mut(id),
        ];

        for layout in layouts.into_iter().flatten() {
            layout.display = Display::None;
        }

        // 非表示パスで、Taffy側ノードスタイルを確実に Display::None にして同期する
        let node_id = *deps.layout_taffy_nodes_secondary.at(id);
        target
            .layout_taffy_tree
            .set_style(
                node_id,
                taffy::Style {
                    display: taffy::Display::None,
                    ..Default::default()
                },
            )
            .unwrap_or_trace(Some(id), deps.debug_store);
    }
}

// つまみ（Thumb）計算用の入力パラメータ
pub(crate) struct ExtractedThumb {
    initial_len: f32,
    min_len: f32,
    max_len: f32,
    margin_start: f32,
    margin_end: f32,
    pad_start: f32,
    pad_end: f32,
    cross_size_override: Option<f32>,
}
impl ExtractedThumb {
    pub const THUMB_MIN_LENGTH: f32 = 24.0;

    #[inline]
    fn new(len: f32) -> Self {
        Self {
            initial_len: len,
            min_len: Self::THUMB_MIN_LENGTH,
            max_len: len,
            margin_start: 0.0,
            margin_end: 0.0,
            pad_start: 0.0,
            pad_end: 0.0,
            cross_size_override: None,
        }
    }
    #[inline]
    fn thumb(&mut self, basic: &BasicLayout, v_thumb: bool) {
        if v_thumb {
            if let Val::Px(val) = basic.size.height {
                self.initial_len = val;
            }
            if let Val::Px(val) = basic.min_size.height {
                self.min_len = val;
            }
            if let Val::Px(val) = basic.max_size.height {
                self.max_len = val;
            }
        } else {
            if let Val::Px(val) = basic.size.width {
                self.initial_len = val;
            }
            if let Val::Px(val) = basic.min_size.width {
                self.min_len = val;
            }
            if let Val::Px(val) = basic.max_size.width {
                self.max_len = val;
            }
        }
        if let Val::Px(val) = basic.margin.top {
            self.margin_start = val;
        }
        if let Val::Px(val) = basic.margin.bottom {
            self.margin_end = val;
        }
        if let Length::Px(val) = basic.padding.left {
            self.pad_start = val;
        }
        if let Length::Px(val) = basic.padding.right {
            self.pad_end = val;
        }
        if let Val::Px(val) = basic.size.width {
            self.cross_size_override = Some(val);
        }
    }
}
