use crate::{
    A11yStore, ComponentMask, ContentStore, ContentVisibility, Context, DebugStore,
    DfsSkippableIter, Entity, EventInteractionStates, EventStore, IDENTITY_MATRIX, LayoutBasics,
    LayoutDirtyEntities, LayoutFlexes, LayoutPoint, LayoutRect, LayoutStore, LayoutTaffyNodes,
    LayoutTaffyTree, MichiuSoA, MichiuUiError, OptionTraceExt, OutClipRects, OutRects, OutputStore,
    PointerEvents, ReactiveStore, RenderBaseVisuals, RenderDirtyEntities, RenderStore,
    RenderVisuals, ResultTraceExt, StateStore, SystemStore, TaffyResultTraceExt,
    TopoActiveEntities, TopoChildren, TopoDespawnedQueue, TopoEffectiveZindices, TopoEntities,
    TopoFlatDfsSequence, TopoIsSortDirty, TopoIsStructureDirty, TopoMasks, TopoParents,
    TopoSessionRoots, TopoSessionSpawns, TopoSortCaches, TopoSortedEntities, TopoTagRegistry,
    TopologyStore, WindowIsResized, WindowLastSize, WindowStore, WindowVisibilityMargin,
    a11y::A11yInferenceTag,
};
use michiu_view::{ViewMut, ViewRef, muts, prelude::ViewStoreExt, refs, view_fn};
use smallvec::SmallVec;

#[cfg(feature = "trace-lifecycle")]
use crate::{MichiuTrace, trace_lifecycle};
#[cfg(feature = "trace-lifecycle")]
use std::sync::Arc;

// ソート計算用
struct StackFrame {
    id: Entity,
    matrix: [[f32; 4]; 4],
}

impl TopologyStore {
    /// 要素を新規に生成
    #[inline]
    #[view_fn]
    pub(crate) fn spawn(
        parent_e: Option<Entity>,
        target: ViewMut<(
            TopoEntities,
            TopoActiveEntities,
            TopoMasks,
            TopoParents,
            TopoChildren,
            TopoSessionSpawns,
            TopoIsStructureDirty,
            TopoIsSortDirty,
            LayoutTaffyTree,
            LayoutTaffyNodes,
            RenderDirtyEntities,
        )>,
        deps: ViewRef<DebugStore>,
    ) -> Entity {
        let e = target.topo_entities.insert(());
        target.topo_parents.insert(e, parent_e);
        target.topo_children.insert(e, SmallVec::new());
        target.topo_masks.insert(e, ComponentMask::new(0));
        target.topo_active_entities.push(e);
        target.topo_session_spawns.push(e);
        // Taffyノードとの同期
        let node = target
            .layout_taffy_tree
            .new_leaf_with_context(taffy::Style::default(), e)
            .unwrap_or_trace(Some(e), deps);
        target.layout_taffy_nodes.insert(e, node);
        *target.topo_is_structure_dirty = true.into();
        *target.topo_is_sort_dirty = true.into();
        RenderStore::mark_render_dirty(e, target.narrow());

        e
    }

    /// 親子関係の追加
    #[track_caller]
    #[inline]
    #[view_fn]
    pub(crate) fn add_child(
        parent: Entity,
        child: Entity,
        target: ViewMut<(
            TopoMasks,
            TopoParents,
            TopoChildren,
            TopoIsStructureDirty,
            TopoIsSortDirty,
            LayoutDirtyEntities,
            LayoutTaffyTree,
            LayoutTaffyNodes,
        )>,
        deps: ViewRef<DebugStore>,
    ) {
        // 子がすでに別の親に属している場合は、古い親からデタッチ
        if let Some(old_parent) = *target.topo_parents.at(child)
            && old_parent != parent
        {
            TopologyStore::detach_from_parent(child, target.narrow());

            // 古い親の Taffy ノードから安全にデタッチ
            let old_parent_node = *target.layout_taffy_nodes.at(old_parent);
            let child_node = *target.layout_taffy_nodes.at(child);

            if let Ok(taffy_children) = target.layout_taffy_tree.children(old_parent_node)
                && taffy_children.contains(&child_node)
            {
                target
                    .layout_taffy_tree
                    .remove_child(old_parent_node, child_node)
                    .unwrap_or_trace(Some(old_parent), deps);
            }

            // 古い親側の Taffy 順序とレイアウトを再同期して Dirty マーク
            let (sub_target, sub_deps) = target.as_view().with_ref(deps.into()).into_split_view();
            LayoutStore::resync_taffy_children_order(old_parent, sub_target, sub_deps);

            let (sub_target, sub_deps) = target.as_view().with_ref(deps.into()).into_split_view();
            LayoutStore::mark_layout_dirty(old_parent, sub_target, sub_deps);
        }

        // 新しい親へのトポロジーアタッチ
        TopologyStore::attach_to_parent(parent, child, target.narrow());

        // 新しい親の Taffy ツリーの親子関係を永続的に更新
        let parent_node = *target.layout_taffy_nodes.at(parent);
        let child_node = *target.layout_taffy_nodes.at(child);
        target
            .layout_taffy_tree
            .add_child(parent_node, child_node)
            .unwrap_or_trace(Some(parent), deps);

        let (sub_target, sub_deps) = target.as_view().with_ref(deps.into()).into_split_view();
        LayoutStore::mark_layout_dirty(parent, sub_target, sub_deps);
    }

    /// 親要素の特定の古い子要素を新しい子要素へ直接差し替える
    #[track_caller]
    #[inline]
    #[view_fn]
    pub(crate) fn replace_child(
        cx: &mut Context,
        parent: Entity,
        old_child: Entity,
        new_child: Entity,
    ) {
        // Taffy ツリー側の同期（古いノードを外し、新しいノードをアタッチ）
        let parent_node = *refs!(cx, LayoutTaffyNodes).at(parent);
        let new_node = *refs!(cx, LayoutTaffyNodes).at(new_child);
        muts!(cx, LayoutTaffyTree)
            .add_child(parent_node, new_node)
            .unwrap_or_trace(Some(parent), refs!(cx, DebugStore));

        TopologyStore::replace_child_node(parent, old_child, new_child, cx.borrow());

        // 古い子要素（およびその子孫）を完全に安全デスポーン
        TopologyStore::despawn_internal(cx, old_child);

        let (target, deps) = cx.borrow();
        LayoutStore::mark_layout_dirty(parent, target, deps);
    }

    /// 要素を安全に破棄（Despawn）。親が消えた場合子はフレーム末尾のクリーンアップフェーズで一掃
    #[track_caller]
    #[inline]
    #[view_fn]
    pub(crate) fn despawn_internal(cx: &mut Context, e: Entity) {
        if !refs!(cx, TopoEntities).contains_key(e) {
            return;
        }

        // キャッシュクリアの遅延処理用にキューに記録
        muts!(cx, TopoDespawnedQueue).push(e);

        muts!(cx, TopoIsStructureDirty).0 = true;
        muts!(cx, TopoIsSortDirty).0 = true;

        // 親トポロジーおよび Taffy ツリーからのデタッチ
        // 自身がルート要素の場合親は None
        if let Some(parent_id) = *refs!(cx, TopoParents).at(e) {
            // 親も自分もレイアウトノードを持っている場合のみTaffyツリーからのデタッチ
            if let Some(&parent_node) = refs!(cx, LayoutTaffyNodes).find(parent_id) {
                let child_node = *refs!(cx, LayoutTaffyNodes).at(e); // 自分はあるはず
                let taffy_children = muts!(cx, LayoutTaffyTree)
                    .children(parent_node)
                    .unwrap_or_trace(Some(parent_id), refs!(cx, DebugStore));
                if taffy_children.contains(&child_node) {
                    muts!(cx, LayoutTaffyTree)
                        .remove_child(parent_node, child_node)
                        .unwrap_or_trace(Some(parent_id), refs!(cx, DebugStore));
                }
            }

            // 親がまだ生きていれば外す
            if let Some(parent_children) = muts!(cx, TopoChildren).find_mut(parent_id) {
                parent_children.retain(|x| *x != e);
            }
        }

        // Taffy ノード自体の削除
        if let Some(node) = muts!(cx, LayoutTaffyNodes).remove(e) {
            let _ = muts!(cx, LayoutTaffyTree).remove(node);
        }

        // 子要素を再帰的に削除
        if let Some(children_list) = muts!(cx, TopoChildren).remove(e) {
            for child_id in children_list {
                TopologyStore::despawn_internal(cx, child_id);
            }
        }

        // 各ストアの SoA 配列から自分自身を一掃
        muts!(cx, TopologyStore).despawn(e);
        muts!(cx, StateStore).despawn(e);
        muts!(cx, LayoutStore).despawn(e);
        muts!(cx, RenderStore).despawn(e);
        muts!(cx, OutputStore).despawn(e);
        muts!(cx, ContentStore).despawn(e);
        muts!(cx, EventStore).despawn(e);
        muts!(cx, ReactiveStore).despawn(e);
        muts!(cx, WindowStore).despawn(e);
        muts!(cx, SystemStore).despawn(e);
        muts!(cx, A11yStore).despawn(e);
    }

    /// セッションのクリーンアップを実行
    #[track_caller]
    #[inline]
    #[view_fn]
    pub(crate) fn end_session(cx: &mut Context, start_marker: usize) {
        // start_marker 以降に生成された要素をスキャン
        let spawned_in_session: Vec<Entity> =
            muts!(cx, TopoSessionSpawns).drain(start_marker..).collect();

        for e in spawned_in_session {
            // 親が存在しない
            let has_no_parent = refs!(cx, TopoParents).at(e).is_none();
            // ルート要素としても登録されていない
            let is_not_root = !refs!(cx, TopoSessionRoots).contains(&e);

            if has_no_parent && is_not_root {
                TopologyStore::despawn_internal(cx, e);
            }
        }
        // ルートリストをクリア
        muts!(cx, TopoSessionRoots).clear();
    }

    /// 親トポロジーから子要素をデタッチする
    #[track_caller]
    #[inline]
    pub(crate) fn detach_from_parent(
        child: Entity,
        target: ViewMut<(
            TopoParents,
            TopoChildren,
            TopoIsStructureDirty,
            TopoIsSortDirty,
        )>,
    ) -> Option<Entity> {
        let (parents, children, is_struct, is_sort) = target.unpack();
        let parent_id = (*parents.at(child))?;
        children.at_mut(parent_id).retain(|x| *x != child);
        parents.insert(child, None);
        *is_struct = true.into();
        *is_sort = true.into();
        Some(parent_id)
    }

    /// 新しい親子関係を結合する
    #[inline]
    pub(crate) fn attach_to_parent(
        parent: Entity,
        child: Entity,
        target: ViewMut<(
            TopoParents,
            TopoChildren,
            TopoIsStructureDirty,
            TopoIsSortDirty,
        )>,
    ) {
        let (parents, children, is_struct, is_sort) = target.unpack();
        parents.insert(child, Some(parent));
        let children_list = children.at_mut(parent);
        if !children_list.contains(&child) {
            children_list.push(child);
        }
        *is_struct = true.into();
        *is_sort = true.into();
    }

    /// 親要素の特定の古い子要素を、順序を維持したまま新しい子要素へ直接差し替える
    #[inline]
    pub(crate) fn replace_child_node(
        parent: Entity,
        old_child: Entity,
        new_child: Entity,
        target: ViewMut<(
            TopoParents,
            TopoChildren,
            TopoIsStructureDirty,
            TopoIsSortDirty,
        )>,
    ) {
        let (parents, children, is_struct, is_sort) = target.unpack();
        if let Some(child) = children
            .at_mut(parent)
            .iter_mut()
            .find(|x| **x == old_child)
        {
            *child = new_child;
        }
        parents.insert(new_child, Some(parent));
        *is_struct = true.into();
        *is_sort = true.into();
    }

    #[inline]
    #[view_fn]
    pub(crate) fn need_re_layout(
        deps: ViewRef<(
            WindowLastSize,
            WindowIsResized,
            LayoutDirtyEntities,
            TopoIsStructureDirty,
            OutRects,
        )>,
    ) -> bool {
        let is_resized = deps.window_is_resized.0;
        let is_structure_dirty = deps.topo_is_structure_dirty.0;
        let has_dirty_entities = !deps.layout_dirty_entities.is_empty();
        let is_rect_empty = deps.out_rects.is_empty();

        is_resized || is_structure_dirty || has_dirty_entities || is_rect_empty
    }

    #[inline]
    pub(crate) fn mark_sort_dirty(target: ViewMut<TopoIsSortDirty>) {
        let sort = target.unpack();
        sort.0 = true;
    }
    #[inline]
    pub(crate) fn mark_structure_dirty(target: ViewMut<TopoIsStructureDirty>) {
        let structure = target.unpack();
        structure.0 = true;
    }
    #[inline]
    pub(crate) fn clear_sort_dirty(target: ViewMut<TopoIsSortDirty>) {
        let sort = target.unpack();
        sort.0 = false;
    }
    #[inline]
    pub(crate) fn clear_structure_dirty(target: ViewMut<TopoIsStructureDirty>) {
        let structure = target.unpack();
        structure.0 = false;
    }
    #[inline]
    pub(crate) fn sort_dirty(deps: ViewRef<TopoIsSortDirty>) -> bool {
        let sort = deps.unpack();
        sort.0
    }
    #[inline]
    pub(crate) fn structure_dirty(deps: ViewRef<TopoIsStructureDirty>) -> bool {
        let structure = deps.unpack();
        structure.0
    }

    /// DFS配列の高速再構築
    #[allow(unused)]
    #[track_caller]
    #[inline]
    pub(crate) fn rebuild_dfs_sequence(
        root: Entity,
        target: ViewMut<(TopoFlatDfsSequence, TopoIsStructureDirty)>,
        deps: ViewRef<(TopoChildren, DebugStore)>,
    ) {
        enum Task {
            Visit(Entity),
            Finish { idx: usize },
        }

        let (dfs, is_structure_dirty) = target.unpack();
        let (children, debug) = deps.unpack();

        dfs.clear();

        let mut stack = SmallVec::<[Task; 32]>::new();
        stack.push(Task::Visit(root));

        while let Some(task) = stack.pop() {
            match task {
                Task::Visit(e) => {
                    let idx = dfs.len();

                    dfs.push(e, 0);

                    // 子孫の処理が終わった後にポップされるよう先に Finish を積む
                    stack.push(Task::Finish { idx });

                    // 子ノードを逆順で積む
                    let children_list = children.at(e);
                    let len = children_list.len();
                    for i in (0..len).rev() {
                        stack.push(Task::Visit(children_list[i]));
                    }
                }
                Task::Finish { idx } => {
                    // 子孫がすべて entities に追加し終わったので、
                    // 現在の全体の長さ - 自分が追加されたときのインデックスがそのままサブツリーサイズ
                    let diff = dfs.entities.len() - idx;
                    let subtree_size: u32 = diff
                        .try_into()
                        .map_err(|e| MichiuUiError::ExceedsSubtreeLimit { source: e })
                        .unwrap_or_trace(None, debug);
                    dfs.subtree_sizes[idx] = subtree_size;
                }
            }
        }
        *is_structure_dirty = false.into();

        #[cfg(feature = "trace-lifecycle")]
        trace_lifecycle!(None, debug, || MichiuTrace::Dfs {
            after: Arc::from(dfs.entities.0.clone()),
            add: Some("Here, the is_structure_dirty flag changes to false.")
        });
    }

    #[inline]
    pub(crate) fn skip_content_children_if_needed(
        id: Entity,
        iter: &mut DfsSkippableIter,
        deps: ViewRef<(
            WindowLastSize,
            WindowVisibilityMargin,
            TopoMasks,
            LayoutBasics,
            OutRects,
        )>,
    ) -> bool {
        let (_, win_visibility_margin, masks, basics, rects) = deps.unpack();
        let mask = masks.at(id);
        if !mask.has_content_visibility() {
            return false;
        }
        // 設定されている場合のみ BasicLayout を見に行く
        let basic = basics.at(id);

        let should_skip = match basic.content_visibility {
            ContentVisibility::Visible => false,
            ContentVisibility::Hidden => true,

            // 画面外にある場合のみスキップ
            ContentVisibility::Auto => {
                // 初回などで rect がまだ無いノードはスキップせず一度レイアウトさせる
                rects.find(id).is_some()
                    && !OutputStore::intersects_window(id, *win_visibility_margin, deps.narrow())
            }
        };

        if should_skip {
            iter.skip_children();
        }

        should_skip
    }

    #[inline]
    #[view_fn]
    pub(crate) fn for_each_visibility(
        deps: ViewRef<(
            WindowLastSize,
            WindowVisibilityMargin,
            TopoMasks,
            TopoFlatDfsSequence,
            LayoutBasics,
            OutRects,
        )>,
        mut f: impl FnMut(Entity),
    ) {
        let mut iter = deps.topo_flat_dfs_sequence.iter_skippable();

        while let Some(id) = iter.next() {
            f(id);

            let _ = TopologyStore::skip_content_children_if_needed(id, &mut iter, deps.narrow());
        }
    }

    /// 子孫要素のインタラクション状態を走査
    #[track_caller]
    #[inline]
    #[must_use]
    pub(crate) fn has_descendant_with_state(
        parent: Entity,
        state_flag: u128,
        deps: ViewRef<(TopoEntities, TopoMasks, TopoChildren)>,
    ) -> bool {
        let (entities, masks, children) = deps.unpack();
        let mut stack = SmallVec::<[Entity; 16]>::new();

        let list = children.at(parent);
        stack.extend(list.iter().copied());

        while let Some(child_id) = stack.pop() {
            if entities.contains_key(child_id) && masks.at(child_id).has(state_flag) {
                return true;
            }

            let list = children.at(child_id);
            stack.extend(list.iter().copied());
        }
        false
    }

    /// ウィンドウ内の最上位ルート要素の `Entity` を自律解決して返します。
    #[inline]
    pub(crate) fn find_root(
        deps: ViewRef<(TopoEntities, TopoParents, TopoFlatDfsSequence)>,
    ) -> Option<Entity> {
        let (entities, parents, dfs) = deps.unpack();
        // すでにフラットシーケンスが構築されていればその先頭、
        // 無ければ topo_parents マップをスキャンして親が None の生存要素をフォールバック解決します
        dfs.entities.first().copied().or_else(|| {
            parents
                .iter()
                .find(|&(id, &parent)| {
                    // 親が None かつ、要素 id 自体が entities に生存しているか
                    parent.is_none() && entities.contains_key(id)
                })
                .map(|(id, _)| id)
        })
    }

    /// 直近の親要素（1世代上）が特定のインタラクション状態を持っているか検証
    #[track_caller]
    #[inline]
    pub(crate) fn has_parent_with_state(
        e: Entity,
        state_flag: u128,
        deps: ViewRef<(TopoEntities, TopoMasks, TopoParents)>,
    ) -> bool {
        let (entities, masks, parents) = deps.unpack();
        let Some(parent_id) = *parents.at(e) else {
            return false;
        };
        if !entities.contains_key(parent_id) {
            return false;
        }
        let mask = masks.at(parent_id);
        mask.has(state_flag)
    }

    /// ドロップ先コンテナのフレックス方向に基づいて、
    /// マウスのドロップ座標がどの子要素の手前（インデックス）に位置するかを逆引き算出。
    #[track_caller]
    #[inline]
    pub(crate) fn calculate_insert_index(
        parent: Entity,
        logical_pos: LayoutPoint,
        deps: ViewRef<(TopoChildren, LayoutFlexes, OutRects)>,
    ) -> usize {
        let (children, flexes, rects) = deps.unpack();
        let is_row = flexes.flex_direction(parent).is_row();

        let mut insert_idx = 0;

        for (idx, &child) in children.at(parent).iter().enumerate() {
            let rect = *rects.at(child);

            // 縦・横の判定
            let (mouse_pos, center_pos) = if is_row {
                (logical_pos.x, rect.x + rect.width * 0.5)
            } else {
                (logical_pos.y, rect.y + rect.height * 0.5)
            };

            if mouse_pos > center_pos {
                insert_idx = idx + 1;
            }
        }

        insert_idx
    }

    /// 指定された要素（target）が、ある親要素（parent）自身、またはその子孫であるかを判定します。
    #[track_caller]
    #[inline]
    pub(crate) fn is_descendant_of(
        target: Entity,
        parent: Entity,
        parents: ViewRef<TopoParents>,
    ) -> bool {
        if target == parent {
            return true;
        }
        let mut curr = target;
        while let Some(p) = *parents.at(curr) {
            if p == parent {
                return true;
            }
            curr = p;
        }
        false
    }

    /// 実効 `z_index` の計算と、それに基づく要素のソート
    #[track_caller]
    #[inline]
    #[view_fn]
    pub(crate) fn prepare_sorted_entities(
        target: ViewMut<(
            TopoMasks,
            TopoEffectiveZindices,
            TopoSortedEntities,
            TopoSortCaches,
            TopoIsSortDirty,
            OutClipRects,
        )>,
        deps: ViewRef<(
            WindowLastSize,
            TopoEntities,
            TopoParents,
            TopoFlatDfsSequence,
            LayoutBasics,
            RenderVisuals,
            OutRects,
            DebugStore,
        )>,
    ) {
        if !target.topo_is_sort_dirty.0 {
            return;
        }

        let mut stack = smallvec::SmallVec::<[StackFrame; 32]>::new();

        let debug = deps.debug_store;
        let masks = target.topo_masks;
        let window_size = deps.window_last_size.unwrap_or_default_trace(None, debug);
        let default_clip = LayoutRect::new(0.0, 0.0, window_size.width, window_size.height);

        target.topo_effective_zindices.clear();
        target.topo_sort_caches.clear();

        let seq_len = deps.topo_flat_dfs_sequence.entities.len();
        let mut i = 0;

        // DFS順配列を使って可視性フラグを高速に伝播、および出現インデックスの記録
        while i < seq_len {
            let e = deps.topo_flat_dfs_sequence.entities[i];
            let subtree_size = deps.topo_flat_dfs_sequence.subtree_sizes[i] as usize;

            // すでにデスポーンされた Entity はスキップ
            if !deps.topo_entities.contains_key(e) {
                i += subtree_size.max(1);
                continue;
            }

            let parent_e = *deps.topo_parents.at(e);

            // content-visibility: Hidden の一括スキップ
            let visibility = masks.at(e).has_content_visibility();
            if visibility
                && let Some(basic) = deps.layout_basics.find(e)
                && basic.content_visibility == ContentVisibility::Hidden
            {
                masks.at_mut(e).unset(ComponentMask::STATE_RENDER_VISIBLE);
                i += subtree_size;
                continue;
            }

            // 親がスタックのトップに一致するまで遡る
            while let Some(top) = stack.last() {
                if parent_e == Some(top.id) {
                    break;
                }
                stack.pop();
            }

            // 親から累積された行列を引き継ぐ
            let parent_matrix = match stack.last() {
                Some(top) => top.matrix,
                None => IDENTITY_MATRIX,
            };

            // 実効 z_index のカスケード計算
            let self_z = deps.render_visuals.find(e).and_then(|v| v.z_index);
            let parent_z =
                parent_e.and_then(|pid| target.topo_effective_zindices.find(pid).copied());
            let eff_z = self_z.or(parent_z).unwrap_or(0);
            target.topo_effective_zindices.insert(e, eff_z);

            // トランスフォームのインライン累積
            let (self_transform, transform_inherit) = match deps.render_visuals.find(e) {
                Some(v) => (
                    v.transform.unwrap_or(IDENTITY_MATRIX),
                    v.transform_inherit.unwrap_or(false),
                ),
                None => (IDENTITY_MATRIX, false),
            };

            // 親から受け取った parent_matrix を左から掛けることで、
            // Column-Major カスケード（親の累積 * 自身）と数学的に一致
            let eff_matrix = if transform_inherit {
                OutputStore::mul_4x4(&parent_matrix, &self_transform)
            } else {
                self_transform
            };

            // クリップ矩形のインライン累積
            let rect = deps.out_rects.find_or_default(e, debug);
            let eff_clip = *target.out_clip_rects.find_or(e, &default_clip, debug);

            // トランスフォームの適用されているブランチか伝播判定
            let is_parent_transform =
                parent_e.is_some_and(|p| masks.at(p).has(ComponentMask::STATE_TRANSFORM_ACTIVE));
            let has_self_transform = deps
                .render_visuals
                .find(e)
                .is_some_and(|v| v.transform.is_some());
            let is_transform_active = is_parent_transform || has_self_transform;

            if is_transform_active {
                masks.at_mut(e).set(ComponentMask::STATE_TRANSFORM_ACTIVE);
            } else {
                masks.at_mut(e).unset(ComponentMask::STATE_TRANSFORM_ACTIVE);
            }

            // カリング判定用の AABB の取得と交差判定
            let bounding_box = if is_transform_active {
                // トランスフォームがある場合のみ、親に遡って実効トランスフォームを解決し、
                // 4頂点アフィン変換を施した正確な AABB を算出
                OutputStore::calc_aabb(rect, &eff_matrix)
            } else {
                rect // トランスフォームが無い大半の要素は元の rect をそのまま使用
            };

            // 親の可視性フラグのチェック
            let is_parent_invisible =
                parent_e.is_some_and(|p| !masks.at(p).has(ComponentMask::STATE_RENDER_VISIBLE));

            // Bounding Box と クリップの交差矩形
            let intersect = bounding_box.intersect(&eff_clip);
            let is_self_invisible = intersect.width <= 0.0 || intersect.height <= 0.0;

            // content-visibility: Auto で画面外の場合の一括スキップ
            if visibility
                && (is_parent_invisible || is_self_invisible)
                && let Some(basic) = deps.layout_basics.find(e)
                && basic.content_visibility == ContentVisibility::Auto
            {
                masks.at_mut(e).unset(ComponentMask::STATE_RENDER_VISIBLE);
                i += subtree_size;
                continue;
            }

            let is_visible = !is_parent_invisible && !is_self_invisible;

            if is_visible {
                masks.at_mut(e).set(ComponentMask::STATE_RENDER_VISIBLE);
                target
                    .topo_sort_caches
                    .push((e, eff_z, u32::try_from(i).unwrap_or(u32::MAX)));
            } else {
                masks.at_mut(e).unset(ComponentMask::STATE_RENDER_VISIBLE);
            }

            stack.push(StackFrame {
                id: e,
                matrix: eff_matrix,
            });

            // !!!!!!!!!!!!!!!!!!!!!!!!!!
            i += 1;
            // !!!!!!!!!!!!!!!!!!!!!!!!!!
        }

        // 抽出された可視要素のみを z_index と出現順でソート
        target
            .topo_sort_caches
            .sort_unstable_by_key(|&(_, z, dfs)| (z, dfs));

        // ソート結果から ID 配列を再構成
        target.topo_sorted_entities.clear();
        target
            .topo_sorted_entities
            .extend(target.topo_sort_caches.iter().map(|&(id, _, _)| id));

        *target.topo_is_sort_dirty = false.into();

        #[cfg(feature = "trace-lifecycle")]
        trace_lifecycle!(None, debug, || MichiuTrace::Sorted {
            after: Arc::from(target.topo_sorted_entities.0.clone()),
            add: Some("Here, the is_sort_dirty flag changes to false.")
        });
    }

    #[track_caller]
    #[inline]
    pub(crate) fn restore_child(
        src_id: Entity,
        holder: Entity,
        target: ViewMut<(TopoParents, TopoChildren, LayoutTaffyTree, LayoutTaffyNodes)>,
        debug: ViewRef<DebugStore>,
    ) {
        let (parents, children, tree, nodes) = target.unpack();
        for child_id in children.at(holder).clone() {
            // 子要素の親ポインタを元の要素に書き戻し
            parents.insert(child_id, Some(src_id));

            // 元の要素の子要素リストへ復旧
            children.at_mut(src_id).push(child_id);

            // Taffy 側の親子構造も、元の要素に繋ぎ戻し
            let src_node = *nodes.at(src_id);
            let ph_node = *nodes.at(holder);
            let child_node = *nodes.at(child_id);

            tree.remove_child(ph_node, child_node)
                .unwrap_or_trace(Some(child_id), &debug);
            tree.add_child(src_node, child_node)
                .unwrap_or_trace(Some(child_id), &debug);
        }
    }

    #[inline]
    #[view_fn]
    pub(crate) fn mark_dirty(
        e: Entity,
        target: ViewMut<(
            TopoMasks,
            LayoutDirtyEntities,
            LayoutTaffyTree,
            RenderDirtyEntities,
        )>,
        deps: ViewRef<(TopoParents, LayoutTaffyNodes, DebugStore)>,
    ) {
        LayoutStore::mark_layout_dirty(e, target.narrow(), deps.narrow());
        RenderStore::mark_render_dirty(e, target.narrow());
    }

    /// マウス座標などが、要素の描画領域かつ表示枠内に収まっているかを判定。
    /// 階層的な早期枝刈りヒットテスト
    #[track_caller]
    #[inline]
    #[view_fn]
    pub(crate) fn hit_test(
        point: LayoutPoint,
        target: ViewMut<(
            TopoMasks,
            TopoEffectiveZindices,
            TopoSortedEntities,
            TopoSortCaches,
            TopoIsSortDirty,
            OutClipRects,
        )>,
        deps: ViewRef<(
            WindowLastSize,
            EventInteractionStates,
            TopoEntities,
            TopoParents,
            TopoFlatDfsSequence,
            LayoutBasics,
            RenderVisuals,
            RenderBaseVisuals,
            OutRects,
            DebugStore,
        )>,
    ) -> Option<Entity> {
        TopologyStore::prepare_sorted_entities(target.narrow(), deps.narrow());

        let debug = deps.debug_store;
        for &e in target.topo_sorted_entities.iter().rev() {
            let is_drag_over = target
                .topo_masks
                .at(e)
                .has(ComponentMask::STATE_DND_DRAG_OVER);

            // ドラッグ中かつゴースト化した元の実体要素、およびプレースホルダー要素はヒットテストを強制スルーさせる
            if Some(e) == deps.event_interaction_states.dragged || is_drag_over {
                continue;
            }

            // 物理範囲に含まれているか
            if !deps.out_rects.find_or_default(e, debug).contains(point) {
                continue;
            }

            // 親などの overflow 等でクリップされている表示範囲外ならスキップ
            if !target
                .out_clip_rects
                .find_or_default(e, debug)
                .contains(point)
            {
                continue;
            }

            // pointer-events 設定の解決
            let pointer_events = deps
                .render_visuals
                .pointer_events(e, deps.render_base_visuals);
            if pointer_events == PointerEvents::None {
                continue; // 透過設定
            }

            #[cfg(feature = "trace-lifecycle")]
            trace_lifecycle!(None, debug, || MichiuTrace::HitTest {
                found: Some(e),
                hit_x: point.x,
                hit_y: point.y,
                add: None
            });

            return Some(e);
        }

        #[cfg(feature = "trace-lifecycle")]
        trace_lifecycle!(None, debug, || MichiuTrace::HitTest {
            found: None,
            hit_x: point.x,
            hit_y: point.y,
            add: None
        });

        None
    }

    #[inline]
    pub(crate) fn tag<T: 'static>(e: Entity, mut tag_registry: ViewMut<TopoTagRegistry>) {
        tag_registry.register_entity::<T>(e);
    }

    #[inline]
    pub(crate) fn tag_a11y<T: A11yInferenceTag + 'static>(
        e: Entity,
        mut tag_registry: ViewMut<TopoTagRegistry>,
    ) {
        tag_registry.register_entity::<T>(e);
        tag_registry.register_a11y_inference::<T>();
    }

    #[inline]
    pub(crate) fn try_query_first<T: 'static>(
        tag_registry: ViewRef<TopoTagRegistry>,
    ) -> Option<Entity> {
        tag_registry
            .get_entities::<T>()
            .and_then(|t| t.first().copied())
    }

    #[track_caller]
    #[inline]
    pub(crate) fn query_first<T: 'static>(deps: ViewRef<(TopoTagRegistry, DebugStore)>) -> Entity {
        let (reg, debug) = deps.unpack();
        reg.get_entities::<T>()
            .and_then(|t| t.first().copied())
            .unwrap_or_trace(None, debug, || MichiuUiError::TagNotFound {
                type_name: std::any::type_name::<T>(),
            })
    }

    #[inline]
    pub(crate) fn query_all<T: 'static>(
        tag_registry: ViewRef<'_, TopoTagRegistry>,
    ) -> impl Iterator<Item = Entity> + '_ {
        tag_registry
            .unpack()
            .get_entities::<T>()
            .map(|t| t.iter().copied())
            .into_iter()
            .flatten()
    }

    #[inline]
    pub(crate) fn try_query_descendant<T: 'static>(
        parent: Entity,
        deps: ViewRef<(TopoTagRegistry, TopoFlatDfsSequence)>,
    ) -> Option<Entity> {
        let (reg, dfs) = deps.unpack();
        reg.query_first_descendant_of_type::<T>(parent, dfs)
    }

    #[track_caller]
    #[inline]
    pub(crate) fn query_descendant<T: 'static>(
        parent: Entity,
        deps: ViewRef<(TopoTagRegistry, TopoFlatDfsSequence, DebugStore)>,
    ) -> Entity {
        let (reg, dfs, debug) = deps.unpack();
        reg.query_first_descendant_of_type::<T>(parent, dfs)
            .unwrap_or_trace(None, debug, || MichiuUiError::TagNotFound {
                type_name: std::any::type_name::<T>(),
            })
    }

    #[inline]
    pub(crate) fn query_descendants<T: 'static>(
        parent: Entity,
        deps: ViewRef<'_, (TopoTagRegistry, TopoFlatDfsSequence)>,
    ) -> impl Iterator<Item = Entity> + '_ {
        let (reg, dfs) = deps.unpack();
        reg.query_descendants_of_type::<T>(parent, dfs)
    }

    #[inline]
    pub(crate) fn has_mask(e: Entity, flag: u128, deps: ViewRef<TopoMasks>) -> bool {
        deps.find(e).is_some_and(|f| f.has(flag))
    }

    #[inline]
    pub(crate) fn set_mask(
        e: Entity,
        flag: u128,
        mut masks: ViewMut<TopoMasks>,
        debug: ViewRef<DebugStore>,
    ) {
        masks
            .find_mut(e)
            .unwrap_or_trace(Some(e), &debug, || MichiuUiError::ComponentNotFound {
                e,
                component: "TopoMasks",
            })
            .set(flag);
    }

    #[inline]
    pub(crate) fn unset_mask(
        e: Entity,
        flag: u128,
        mut masks: ViewMut<TopoMasks>,
        debug: ViewRef<DebugStore>,
    ) {
        masks
            .find_mut(e)
            .unwrap_or_trace(Some(e), &debug, || MichiuUiError::ComponentNotFound {
                e,
                component: "TopoMasks",
            })
            .unset(flag);
    }
}

impl Context {
    /// 要素を新規に生成
    #[inline]
    pub(crate) fn spawn(&mut self, parent_e: Option<Entity>) -> Entity {
        let (target, deps) = self.borrow();
        TopologyStore::spawn(parent_e, target, deps)
    }

    /// 親子関係の追加
    #[inline]
    pub(crate) fn add_child(&mut self, parent: Entity, child: Entity) {
        let (target, deps) = self.borrow();
        TopologyStore::add_child(parent, child, target, deps);
    }

    /// 親要素の特定の古い子要素を新しい子要素へ直接差し替える
    #[inline]
    pub(crate) fn replace_child(&mut self, parent: Entity, old_child: Entity, new_child: Entity) {
        TopologyStore::replace_child(self, parent, old_child, new_child);
    }

    // セッションの開始マーカーを取得
    #[inline]
    pub(crate) fn start_session(&mut self) -> usize {
        self.topology.topo_session_spawned.len()
    }

    // ルート要素として保護するIDを登録
    #[inline]
    pub(crate) fn register_root(&mut self, e: Entity) {
        self.topology.topo_session_roots.push(e);
        self.debug.dbg_root.0 = Some(e);
    }

    // セッションのクリーンアップを実行
    #[inline]
    pub(crate) fn end_session(&mut self, start_marker: usize) {
        TopologyStore::end_session(self, start_marker);
    }

    /// 要素を安全に破棄（Despawn）。親が消えた場合子はフレーム末尾のクリーンアップフェーズで自動修復・一掃
    #[inline]
    pub(crate) fn despawn_internal(&mut self, e: Entity) {
        TopologyStore::despawn_internal(self, e);
    }

    #[inline]
    pub(crate) fn has_mask(&self, e: Entity, flag: u128) -> bool {
        TopologyStore::has_mask(e, flag, self.borrow_ref())
    }

    #[inline]
    pub(crate) fn set_mask(&mut self, e: Entity, flag: u128) {
        let (masks, debug) = self.borrow();
        TopologyStore::set_mask(e, flag, masks, debug);
    }

    #[inline]
    pub(crate) fn unset_mask(&mut self, e: Entity, flag: u128) {
        let (masks, debug) = self.borrow();
        TopologyStore::unset_mask(e, flag, masks, debug);
    }
}
