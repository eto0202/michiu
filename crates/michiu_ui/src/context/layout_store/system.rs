use michiu_view::{ViewMut, ViewRef, view_fn};
use smallvec::SmallVec;

use crate::{
    BasicLayout, ComponentMask, ContInputSparse, ContTextSpansSparse, ContTextSparse, ContentStore,
    Context, DEFAULT_BASIC, DEFAULT_FLEX, DebugStore, EdgeInsets, Entity, FlexLayout,
    InteractionStyles, LayoutBaseBasicSecondary, LayoutBasicSecondary, LayoutDirtyEntitiesVec,
    LayoutFlexSecondary, LayoutRect, LayoutResolvedBasicSecondary, LayoutResolvedFlexSecondary,
    LayoutSize, LayoutStore, LayoutTaffyNodesSecondary, LayoutTaffyTree, Length, MichiuSoA,
    ModTarget, Modifier, OutRectsSecondary, PropertyList, Rect, RenderActiveTransitionsSparse,
    RenderInteractionSecondary, RenderStore, RenderVisualSecondary, ScrollbarDisplay,
    ScrollbarMode, ScrollbarStylesSparse, SysTextEngine, SystemStore, TaffyResultTraceExt,
    TopoChildrenSecondary, TopoFlatDfsSequence, TopoMasksSecondary, TopoParentsSecondary,
    TopologyStore, WindowLastSize, WindowVisibilityMargin,
};
use std::sync::Arc;

impl LayoutStore {
    #[inline]
    pub(crate) fn clear_resolve_layouts(
        target: ViewMut<(LayoutResolvedBasicSecondary, LayoutResolvedFlexSecondary)>,
    ) {
        let (basic, flex) = target.unpack();
        basic.clear();
        flex.clear();
    }
    /// 各スタイルの解決を1回のルックアップと1回のカスケード解決ループに統合
    #[track_caller]
    #[inline]
    #[view_fn]
    pub(crate) fn resolve_active_layouts(
        id: Entity,
        deps: ViewRef<(
            TopoMasksSecondary,
            TopoParentsSecondary,
            LayoutBasicSecondary,
            LayoutFlexSecondary,
            RenderVisualSecondary,
            RenderInteractionSecondary,
            RenderActiveTransitionsSparse,
            DebugStore,
        )>,
    ) -> (BasicLayout, FlexLayout) {
        let topo_parents = deps.topo_parents_secondary;
        let rnd_visual = deps.render_visual_secondary;
        let rnd_interaction = deps.render_interaction_secondary;
        let rnd_active_transitions = deps.render_active_transitions_sparse;
        let debug = deps.debug_store;

        let mut basic = deps.layout_basic_secondary.find_or_default(id, debug);
        let mut flex = deps.layout_flex_secondary.find_or_default(id, debug);

        let active_mask = deps.topo_masks_secondary.at(id);

        // 幅・高さ・一括サイズに対して、現在トランジションアニメーションが駆動中であるかを走査
        let is_transitioning =
            LayoutStore::is_transition_currently_running(id, rnd_active_transitions);

        // 自身、または親先祖から focused / focus_visible のフォーカス関連スタイルを解決
        let [focused_style_resolved, focused_visible_style_resolved] = [
            ComponentMask::STATE_FOCUSED,
            ComponentMask::STATE_FOCUSED_VISIBLE,
        ]
        .map(|state| {
            RenderStore::resolv_focus_style(
                id,
                active_mask,
                state,
                topo_parents,
                rnd_visual,
                rnd_interaction,
            )
        });

        // 状態マッピング解決のルックアップとループを1回に集約
        LayoutStore::apply_interaction_styles(
            id,
            active_mask,
            &mut basic,
            &mut flex,
            &[focused_style_resolved, focused_visible_style_resolved],
            is_transitioning,
            rnd_interaction,
        );

        (basic, flex)
    }

    #[inline]
    pub(crate) fn update_resolved_active_layout_cache(
        id: Entity,
        target: ViewMut<(LayoutResolvedBasicSecondary, LayoutResolvedFlexSecondary)>,
        deps: ViewRef<(
            TopoMasksSecondary,
            TopoParentsSecondary,
            LayoutBasicSecondary,
            LayoutFlexSecondary,
            RenderVisualSecondary,
            RenderInteractionSecondary,
            RenderActiveTransitionsSparse,
            DebugStore,
        )>,
    ) {
        let (basic, flex) = LayoutStore::resolve_active_layouts(id, deps.narrow());

        let (resolved_basic, resolved_flex) = target.unpack();
        resolved_basic.insert(id, basic);
        resolved_flex.insert(id, flex);
    }
    /// ターゲット状態に応じた `BasicLayout` の可変参照を引き出す
    pub(crate) fn get_basic_layout_mut<'a>(
        id: Entity,
        target: ModTarget,
        lay_base_basic: &'a mut LayoutBaseBasicSecondary,
        rnd_interaction: &'a mut RenderInteractionSecondary,
    ) -> &'a mut BasicLayout {
        if target == ModTarget::Base {
            lay_base_basic.at_mut(id)
        } else {
            if !rnd_interaction.contains_key(id) {
                rnd_interaction.insert(id, InteractionStyles::default());
            }
            // 上で入れたばっかだから Some のはず
            let styles = rnd_interaction.at_mut(id);
            let style_ref = styles.get_mod_target_mut(target);
            &mut Arc::make_mut(&mut style_ref.inner).basic_layout
        }
    }

    pub(crate) fn get_flex_layout_mut<'a>(
        id: Entity,
        target: ModTarget,
        lay_flex: &'a mut LayoutFlexSecondary,
        rnd_interaction: &'a mut RenderInteractionSecondary,
    ) -> &'a mut FlexLayout {
        if target == ModTarget::Base {
            lay_flex.at_mut(id)
        } else {
            if !rnd_interaction.contains_key(id) {
                rnd_interaction.insert(id, InteractionStyles::default());
            }
            // 上で入れたばっかだから Some のはず
            let styles = rnd_interaction.at_mut(id);
            let style_ref = styles.get_mod_target_mut(target);
            &mut Arc::make_mut(&mut style_ref.inner).flex_layout
        }
    }

    pub(crate) fn is_transition_currently_running(
        id: Entity,
        rnd_active_transitions: &RenderActiveTransitionsSparse,
    ) -> (bool, bool) {
        let Some(list) = rnd_active_transitions.find(id) else {
            return (false, false);
        };

        let mut w = false;
        let mut h = false;
        for t in list {
            match t.property_list {
                PropertyList::Width => w = true,
                PropertyList::Height => h = true,
                PropertyList::Size => {
                    w = true;
                    h = true;
                }
                _ => {}
            }
            if w && h {
                break;
            }
        }
        (w, h)
    }

    pub(crate) fn apply_interaction_styles(
        id: Entity,
        active_mask: &ComponentMask,
        basic: &mut BasicLayout,
        flex: &mut FlexLayout,
        focused_resolved: &[Option<Modifier>; 2],
        is_transitioning: (bool, bool),
        rnd_interaction: &RenderInteractionSecondary,
    ) {
        let Some(interaction) = rnd_interaction.find(id) else {
            return;
        };

        let cascade = [
            (ComponentMask::STATE_FOCUSED, &focused_resolved[0]),
            (ComponentMask::STATE_FOCUSED_VISIBLE, &focused_resolved[1]),
            (ComponentMask::STATE_SELECTED, &interaction.selected),
            (ComponentMask::STATE_ACTIVED, &interaction.actived),
            (ComponentMask::STATE_HOVERED, &interaction.hovered),
            (ComponentMask::STATE_PRESSED, &interaction.pressed),
            (ComponentMask::STATE_DISABLED, &interaction.disabled),
            (ComponentMask::STATE_DND_DRAGGING, &interaction.dragging),
            (ComponentMask::STATE_DND_DRAG_IN, &interaction.drag_in),
            (ComponentMask::STATE_DND_DRAG_OVER, &interaction.drag_over),
        ];

        for (state, style_opt) in cascade {
            if !active_mask.has(state) {
                continue;
            }
            let Some(style) = style_opt else {
                continue;
            };

            let mut mask = style.inner.mask;
            if is_transitioning.0 || is_transitioning.1 {
                mask.unset(ComponentMask::STYLE_SIZE);
            }

            basic.override_with(&style.inner.basic_layout, mask);
            flex.override_with(&style.inner.flex_layout, mask);
        }
    }

    // Taffyスタイルを一括解決するヘルパー
    pub(crate) fn resolve_taffy_style(
        e: Entity,
        deps: ViewRef<(
            LayoutResolvedBasicSecondary,
            LayoutResolvedFlexSecondary,
            ScrollbarStylesSparse,
            DebugStore,
        )>,
    ) -> taffy::Style {
        let (resolved_basic, resolved_flex, bar_styles, debug) = deps.unpack();
        let basic = resolved_basic.find_or(e, &DEFAULT_BASIC, debug);
        let flex = resolved_flex.find_or(e, &DEFAULT_FLEX, debug);
        let sb_style = bar_styles.find(e).map(|s| &s.style);

        let style: taffy::Style = taffy::Style {
            display: basic.display.into(),
            box_sizing: basic.box_sizing.into(),
            direction: basic.direction.into(),
            overflow: basic.overflow.into(),
            position: basic.position.into(),
            inset: basic.inset.into(),
            size: basic.size.into(),
            min_size: basic.min_size.into(),
            max_size: basic.max_size.into(),
            aspect_ratio: basic.aspect_ratio,
            margin: basic.margin.into(),
            padding: basic.padding.into(),
            border: basic.border.into(),
            align_items: flex.align_items.into(),
            align_self: flex.align_self.map(taffy::AlignItems::from),
            justify_items: flex.justify_items.into(),
            justify_self: flex.justify_self.map(taffy::AlignItems::from),
            align_content: flex.align_content.into(),
            justify_content: flex.justify_content.into(),
            gap: flex.gap.into(),
            flex_direction: flex.flex_direction.into(),
            flex_wrap: flex.flex_wrap.into(),
            flex_basis: flex.flex_basis.into(),
            flex_grow: flex.flex_grow,
            flex_shrink: flex.flex_shrink,
            scrollbar_width: if let Some(sb) = sb_style
                && sb.mode == ScrollbarMode::Layout
                && sb.display != ScrollbarDisplay::None
            {
                sb.width
            } else {
                0.0
            },

            ..Default::default()
        };
        style
    }

    /// 指定された要素の現在解決されている物理ボーダー（EdgeInsets）を取得します。
    #[inline]
    pub(crate) fn get_physical_border(rect: LayoutRect, border: Rect<Length>) -> EdgeInsets {
        EdgeInsets {
            top: LayoutStore::length_to_px(border.top, rect.height),
            right: LayoutStore::length_to_px(border.right, rect.width),
            bottom: LayoutStore::length_to_px(border.bottom, rect.height),
            left: LayoutStore::length_to_px(border.left, rect.width),
        }
    }

    /// 指定された要素の現在解決されている物理パディング（EdgeInsets）を取得します。
    #[inline]
    pub(crate) fn get_physical_padding(rect: LayoutRect, padding: Rect<Length>) -> EdgeInsets {
        EdgeInsets {
            top: LayoutStore::length_to_px(padding.top, rect.height),
            right: LayoutStore::length_to_px(padding.right, rect.width),
            bottom: LayoutStore::length_to_px(padding.bottom, rect.height),
            left: LayoutStore::length_to_px(padding.left, rect.width),
        }
    }

    #[inline]
    pub(crate) fn get_physical_border_padding(
        rect: LayoutRect,
        border: Rect<Length>,
        padding: Rect<Length>,
    ) -> (EdgeInsets, EdgeInsets) {
        let border = LayoutStore::get_physical_border(rect, border);
        let padding = LayoutStore::get_physical_padding(rect, padding);

        (border, padding)
    }

    #[inline]
    fn length_to_px(length: Length, reference: f32) -> f32 {
        match length {
            Length::Px(v) => v,
            Length::Percent(p) => reference * (p / 100.0),
        }
    }

    /// 解決済みの基本スタイルを `TaffyTree` のノードへ同期して適用。
    #[track_caller]
    #[inline]
    pub(crate) fn set_taffy_style(
        e: Entity,
        target: ViewMut<LayoutTaffyTree>,
        deps: ViewRef<(
            LayoutTaffyNodesSecondary,
            LayoutResolvedBasicSecondary,
            LayoutResolvedFlexSecondary,
            ScrollbarStylesSparse,
            DebugStore,
        )>,
    ) {
        let style = LayoutStore::resolve_taffy_style(e, deps.narrow());
        let node = *deps.unpack().0.at(e); // LayoutTaffyNodesSecondary
        target
            .unpack()
            .set_style(node, style)
            .unwrap_or_trace(Some(e), deps.unpack().4);
    }

    #[track_caller]
    #[inline]
    pub(crate) fn local_rect_from_taffy(
        id: Entity,
        lay_taffy_tree: &LayoutTaffyTree,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
    ) -> LayoutRect {
        let taffy_node = *lay_taffy_nodes.at(id);

        let Ok(layout) = lay_taffy_tree.layout(taffy_node) else {
            return LayoutRect::ZERO;
        };

        LayoutRect::new(
            layout.location.x,
            layout.location.y,
            layout.size.width,
            layout.size.height,
        )
    }

    /// 指定された親コンテナにアタッチされている `DComp` / Taffy 側のすべての子ノードの物理順序を
    /// 内部 `SoA` リスト（self.children）の順序に沿って再同期。
    #[track_caller]
    #[inline]
    pub(crate) fn resync_taffy_children_order(
        parent_id: Entity,
        topo_children: &TopoChildrenSecondary,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        debug: &DebugStore,
    ) {
        let parent_node = *lay_taffy_nodes.at(parent_id);
        // 一旦現在登録されているすべての子ノードを Taffy 側から安全にデタッチ
        if let Ok(taffy_children) = lay_taffy_tree.children(parent_node) {
            for child_node in taffy_children {
                lay_taffy_tree
                    .remove_child(parent_node, child_node)
                    .unwrap_or_trace(Some(parent_id), debug);
            }
        }

        // 最新の並び替え順序リストの存在チェック
        let children_list = topo_children.at(parent_id);
        // 最新の順序に従って、Taffy 側に再アタッチ
        for &child_id in children_list {
            let child_node = *lay_taffy_nodes.at(child_id);
            lay_taffy_tree
                .add_child(parent_node, child_node)
                .unwrap_or_trace(Some(child_id), debug);
        }
    }

    #[inline]
    #[view_fn]
    pub(crate) fn taffy_first_measure(
        root: Entity,
        window_size: LayoutSize,
        target: ViewMut<(SysTextEngine, ContInputSparse, LayoutTaffyTree)>,
        deps: ViewRef<(
            WindowLastSize,
            TopoMasksSecondary,
            ContTextSparse,
            ContTextSpansSparse,
            LayoutTaffyNodesSecondary,
            LayoutResolvedFlexSecondary,
            RenderVisualSecondary,
            DebugStore,
        )>,
    ) {
        let root_node = *deps.layout_taffy_nodes_secondary.at(root);

        target
            .layout_taffy_tree
            .compute_layout_with_measure(
                root_node,
                taffy::Size {
                    width: taffy::AvailableSpace::Definite(window_size.width),
                    height: taffy::AvailableSpace::Definite(window_size.height),
                },
                |layout: taffy::LayoutInput, _, context: Option<&mut Entity>, _| {
                    // 幅と高さの両方がすでにスタイル（known_dims）として解決されている場合はそれを最優先する
                    if let (Some(width), Some(height)) = (
                        layout.known_dimensions.width,
                        layout.known_dimensions.height,
                    ) {
                        return taffy::LayoutOutput::from_outer_size(taffy::Size { width, height });
                    }

                    let Some(&e) = context.as_deref() else {
                        return taffy::LayoutOutput::HIDDEN;
                    };

                    // テキスト内容を持っているかチェック
                    ContentStore::measure_content(
                        e,
                        layout.known_dimensions,
                        layout.available_space,
                        target.cont_input_sparse.into(),
                        deps.narrow(),
                        |auto_wrap, max_width| {
                            SystemStore::measure_text(
                                e,
                                auto_wrap,
                                max_width,
                                target.sys_text_engine.into(),
                                deps.narrow(),
                            )
                        },
                    )
                },
            )
            .unwrap_or_trace(Some(root), deps.debug_store);
    }

    #[inline]
    #[view_fn]
    pub(crate) fn taffy_skip_children(
        target: ViewMut<LayoutTaffyTree>,
        deps: ViewRef<(
            WindowLastSize,
            WindowVisibilityMargin,
            TopoMasksSecondary,
            TopoChildrenSecondary,
            TopoFlatDfsSequence,
            LayoutTaffyNodesSecondary,
            LayoutBasicSecondary,
            OutRectsSecondary,
            DebugStore,
        )>,
    ) {
        let debug = deps.debug_store;

        let mut iter = deps.topo_flat_dfs_sequence.iter_skippable();
        while let Some(id) = iter.next() {
            let node = *deps.layout_taffy_nodes_secondary.at(id);

            if TopologyStore::skip_content_children_if_needed(
                id,
                &mut iter,
                *deps.window_last_size,
                *deps.window_visibility_margin,
                deps.topo_masks_secondary,
                deps.layout_basic_secondary,
                deps.out_rects_secondary,
            ) {
                target
                    .set_children(node, &[])
                    .unwrap_or_trace(Some(id), debug);

                iter.skip_children();
            } else {
                // 通常表示のノードはトポロジー通りの実際の子ノードを接続しておく
                let real_children: SmallVec<[taffy::NodeId; 8]> = deps
                    .topo_children_secondary
                    .at(id)
                    .iter()
                    .map(|&child_id| *deps.layout_taffy_nodes_secondary.at(child_id))
                    .collect();

                target
                    .set_children(node, &real_children)
                    .unwrap_or_trace(Some(id), debug);
            }
        }
    }

    #[inline]
    pub(crate) fn clear_layout_dirty(
        topo_active_masks: &mut TopoMasksSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
    ) {
        for id in lay_dirty_entities.drain(..) {
            if let Some(mask) = topo_active_masks.find_mut(id) {
                mask.unset(ComponentMask::STATE_QUEUED_LAYOUT);
            }
        }
    }

    #[track_caller]
    #[inline]
    pub(crate) fn mark_layout_dirty(
        id: Entity,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        debug: &DebugStore,
    ) {
        let mut curr = id;
        // Taffy 側の該当ノードのレイアウトキャッシュを無効化
        let taffy_node = *lay_taffy_nodes.at(curr);
        lay_taffy_tree
            .mark_dirty(taffy_node)
            .unwrap_or_trace(Some(curr), debug);

        loop {
            // マスクが存在する場合のみDirtyマーク
            if let Some(mask) = topo_active_masks.find_mut(curr) {
                // すでに登録済みなら多重登録を防ぐため探索を早期ブレイク
                if mask.has(ComponentMask::STATE_QUEUED_LAYOUT) {
                    break;
                }
                mask.set(ComponentMask::STATE_QUEUED_LAYOUT); // 自身を Dirty マーク
                lay_dirty_entities.push(curr);
            }

            // 親要素（先祖）をルートまで辿って Dirty フラグを連鎖伝播させる
            let Some(parent_id) = topo_parents.at(curr) else {
                break;
            };
            curr = *parent_id;
        }
    }
}

impl Context {
    #[inline]
    pub(crate) fn get_basic_layout_mut(
        &mut self,
        id: Entity,
        target: ModTarget,
    ) -> &mut BasicLayout {
        LayoutStore::get_basic_layout_mut(
            id,
            target,
            &mut self.layouts.lay_base_basic,
            &mut self.renders.rnd_interaction,
        )
    }

    #[inline]
    pub(crate) fn get_flex_layout_mut(&mut self, id: Entity, target: ModTarget) -> &mut FlexLayout {
        LayoutStore::get_flex_layout_mut(
            id,
            target,
            &mut self.layouts.lay_flex,
            &mut self.renders.rnd_interaction,
        )
    }
}
