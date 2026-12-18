use crate::{
    AccessibilityStore, CapacityConfig, ComponentMask, ContentStore, ContentVisibility, Context,
    DebugStore, Entity, EventInteractionStates, EventStore, IDENTITY_MATRIX, LastWindowSize,
    LayoutBasicSecondary, LayoutDirtyEntitiesVec, LayoutFlexSecondary, LayoutPoint, LayoutRect,
    LayoutStore, LayoutTaffyNodesSecondary, LayoutTaffyTree, MichiuSoA, MichiuTagRegistry,
    MichiuUiError, OptionTraceExt, OutClipRectsSecondary, OutRectsSecondary, OutputStore,
    PointerEvents, ReactiveStore, RenderBaseVisualSecondary, RenderDirtyEntitiesVec, RenderStore,
    RenderVisualSecondary, ResultTraceExt, StateStore, SystemStore, TaffyResultTraceExt,
    WindowStore, WindowVisibilityMargin, a11y::A11yInferenceTag, define_secondary, define_smallvec,
    define_vec,
};
#[cfg(feature = "trace-lifecycle")]
use crate::{MichiuTrace, trace_lifecycle};
use derive_more::{Deref, DerefMut, IntoIterator};
use michiu_view::{DodCol, DodStore, dod_cols};
use slotmap::{SecondaryMap, SlotMap};
use smallvec::SmallVec;
use std::ops::{Deref, DerefMut};
#[cfg(feature = "trace-lifecycle")]
use std::sync::Arc;

// ソート計算用
struct StackFrame {
    id: Entity,
    matrix: [[f32; 4]; 4],
}

#[derive(Debug, Clone, Default, Deref, DerefMut, IntoIterator, DodCol)]
#[into_iterator(owned, ref, ref_mut)]
pub struct TopoEntitiesSlot(pub(crate) SlotMap<Entity, ()>);

define_secondary!(pub struct TopoParentsSecondary(Option<Entity>));
define_secondary!(pub struct TopoChildrenSecondary(SmallVec<[Entity; 8]>));
define_secondary!(pub struct TopoMasksSecondary(ComponentMask));
define_secondary!(pub struct TopoEffectiveZindicesSecondary(i32));

define_vec!(pub struct TopoActiveEntitiesVec(Entity));
define_vec!(pub struct TopoSessionSpawnedVec(Entity));
define_vec!(pub struct FlatDfsSequenceVec(Entity));
define_vec!(pub struct SubtreeSizesVec(u32));
define_vec!(pub struct TopoSortedEntitiesVec(Entity));
define_vec!(pub struct TopoSortCacheVec((Entity, i32, u32)));

define_smallvec!(pub struct TopoSessionRootsVec(Entity, 4));
define_smallvec!(pub struct WebviewEntitiesVec(Entity, 4));
define_smallvec!(pub struct TopoDespawnedQueueVec(Entity, 4));

dod_cols! {
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
    pub TopoIsStructureDirty(pub bool);

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
    pub TopoIsSortDirty(pub bool);
}

#[derive(Debug, Clone, Default, DodStore)]
pub struct TopoFlatDfsSequence {
    pub(crate) entities: FlatDfsSequenceVec,
    pub(crate) subtree_sizes: SubtreeSizesVec,
}
impl Deref for TopoFlatDfsSequence {
    type Target = FlatDfsSequenceVec;
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.entities
    }
}
impl DerefMut for TopoFlatDfsSequence {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.entities
    }
}
impl TopoFlatDfsSequence {
    pub(crate) fn iter_skippable(&self) -> DfsSkippableIter<'_> {
        DfsSkippableIter {
            entities: &self.entities,
            subtree_sizes: &self.subtree_sizes,
            index: 0,
        }
    }
}

pub(crate) struct DfsSkippableIter<'a> {
    entities: &'a [Entity],
    subtree_sizes: &'a [u32],
    index: usize,
}
impl DfsSkippableIter<'_> {
    /// 次の要素を取得し index を1つ進める
    #[inline]
    pub(crate) fn next(&mut self) -> Option<Entity> {
        let entity = self.entities.get(self.index).copied()?;
        self.index += 1;
        Some(entity)
    }

    /// 直前に返した要素の子孫をすべてスキップする
    #[inline]
    pub(crate) fn skip_children(&mut self) {
        // 直前の next() で index が +1 されているので残りの子孫分だけ飛ばす
        let last_index = self.index - 1;
        let subtree_size = self.subtree_sizes[last_index] as usize;
        // subtree_size にはノード自身(1)が含まれているため、(subtree_size - 1) 分進める
        self.index += subtree_size.saturating_sub(1);
    }
}

#[derive(DodStore)]
pub struct TopologyStore {
    /// 全要素の生存期間を管理するプライマリマップ
    pub(crate) topo_entities: TopoEntitiesSlot,
    /// 画面に表示されているアクティブな全要素のIDを詰め込んだ1次元配列。
    /// 描画やイベント走査はこの1つの配列のみを回す。
    pub(crate) topo_active_entities: TopoActiveEntitiesVec,
    /// 各要素がどのSoAプロパティ（コンポーネント）を有効化しているかを示すビットマスク
    pub(crate) topo_active_masks: TopoMasksSecondary,
    /// 単方向の親ID参照。親子ポインタを排除した木構造の表現
    pub(crate) topo_parents: TopoParentsSecondary,
    /// 子要素のIDリスト。ヒープ割り当てを防ぐため `SmallVec` を採用
    pub(crate) topo_children: TopoChildrenSecondary,
    /// 現在のビルドセッションで新しく生成（Spawn）された要素のリスト
    pub(crate) topo_session_spawned: TopoSessionSpawnedVec,
    /// セッション終了時に、親がいなくても破棄してはならないルート要素のリスト
    pub(crate) topo_session_roots: TopoSessionRootsVec,
    pub(crate) topo_flat_dfs_sequence: TopoFlatDfsSequence,
    // 実効 z-index の作業用マップ
    pub(crate) topo_effective_z_indices: TopoEffectiveZindicesSecondary,
    pub(crate) topo_sorted_entities: TopoSortedEntitiesVec,
    pub(crate) topo_sort_cache: TopoSortCacheVec,
    pub(crate) topo_is_structure_dirty: TopoIsStructureDirty,
    pub(crate) topo_is_sort_dirty: TopoIsSortDirty,
    pub(crate) topo_despawned_queue: TopoDespawnedQueueVec,
    pub(crate) topo_tag_registry: MichiuTagRegistry,
}
impl Default for TopologyStore {
    fn default() -> Self {
        TopologyStore::new()
    }
}

impl TopologyStore {
    #[must_use]
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            topo_entities: TopoEntitiesSlot(SlotMap::with_key()),
            topo_active_entities: TopoActiveEntitiesVec(Vec::new()),
            topo_active_masks: TopoMasksSecondary(SecondaryMap::new()),
            topo_parents: TopoParentsSecondary(SecondaryMap::new()),
            topo_children: TopoChildrenSecondary(SecondaryMap::new()),
            topo_session_spawned: TopoSessionSpawnedVec(Vec::new()),
            topo_session_roots: TopoSessionRootsVec(SmallVec::new()),
            topo_flat_dfs_sequence: TopoFlatDfsSequence {
                entities: FlatDfsSequenceVec(Vec::new()),
                subtree_sizes: SubtreeSizesVec(Vec::new()),
            },
            topo_effective_z_indices: TopoEffectiveZindicesSecondary(SecondaryMap::new()),
            topo_sorted_entities: TopoSortedEntitiesVec(Vec::new()),
            topo_sort_cache: TopoSortCacheVec(Vec::new()),
            topo_is_structure_dirty: TopoIsStructureDirty(true),
            topo_is_sort_dirty: TopoIsSortDirty(true),
            topo_despawned_queue: TopoDespawnedQueueVec(SmallVec::new()),
            topo_tag_registry: MichiuTagRegistry::new(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            topo_entities: TopoEntitiesSlot(SlotMap::with_capacity_and_key(c.topo_entities)),
            topo_active_entities: TopoActiveEntitiesVec(Vec::with_capacity(c.topo_active_entities)),
            topo_active_masks: TopoMasksSecondary(SecondaryMap::with_capacity(
                c.topo_active_masks,
            )),
            topo_parents: TopoParentsSecondary(SecondaryMap::with_capacity(c.topo_parents)),
            topo_children: TopoChildrenSecondary(SecondaryMap::with_capacity(c.topo_children)),
            topo_session_spawned: TopoSessionSpawnedVec(Vec::with_capacity(c.topo_session_spawned)),
            topo_session_roots: TopoSessionRootsVec(SmallVec::with_capacity(c.topo_session_roots)),
            topo_flat_dfs_sequence: TopoFlatDfsSequence {
                entities: FlatDfsSequenceVec(Vec::with_capacity(c.topo_flat_dfs_sequence)),
                subtree_sizes: SubtreeSizesVec(Vec::with_capacity(c.topo_children)),
            },
            topo_effective_z_indices: TopoEffectiveZindicesSecondary(SecondaryMap::with_capacity(
                c.topo_effective_z_indices,
            )),
            topo_sorted_entities: TopoSortedEntitiesVec(Vec::with_capacity(c.topo_sorted_entities)),
            topo_sort_cache: TopoSortCacheVec(Vec::with_capacity(c.topo_sort_cache)),
            topo_despawned_queue: TopoDespawnedQueueVec(SmallVec::with_capacity(
                c.topo_despawned_queue,
            )),
            ..Default::default()
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.topo_entities.clear();
        self.topo_active_entities.clear();
        self.topo_active_masks.clear();
        self.topo_parents.clear();
        self.topo_children.clear();
        self.topo_flat_dfs_sequence.entities.clear();
        self.topo_flat_dfs_sequence.subtree_sizes.clear();
        self.topo_effective_z_indices.clear();
        self.topo_sorted_entities.clear();
        self.topo_sort_cache.clear();
        self.topo_is_structure_dirty.0 = true;
        self.topo_is_sort_dirty.0 = true;
        self.topo_despawned_queue.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.topo_entities.remove(id);
        self.topo_active_entities.retain(|&x| x != id);
        self.topo_active_masks.remove(id);
        self.topo_parents.remove(id);
        self.topo_session_spawned.retain(|&x| x != id);
        self.topo_session_roots.retain(|x| *x != id);
        self.topo_effective_z_indices.remove(id);
        self.topo_despawned_queue.retain(|x| *x != id);
        self.topo_tag_registry.unregister_entity(id);
    }
}

impl TopologyStore {
    /// 要素を新規に生成
    #[inline]
    pub(crate) fn spawn(
        parent_id: Option<Entity>,
        topo_entities: &mut TopoEntitiesSlot,
        topo_active_entities: &mut TopoActiveEntitiesVec,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &mut TopoParentsSecondary,
        topo_children: &mut TopoChildrenSecondary,
        topo_session_spawned: &mut TopoSessionSpawnedVec,
        topo_is_structure_dirty: &mut TopoIsStructureDirty,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_taffy_nodes: &mut LayoutTaffyNodesSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
        debug: &DebugStore,
    ) -> Entity {
        let id = topo_entities.insert(());
        topo_parents.insert(id, parent_id);
        topo_children.insert(id, SmallVec::new());
        topo_active_masks.insert(id, ComponentMask::new(0));
        topo_active_entities.push(id);
        topo_session_spawned.push(id);
        // Taffyノードとの同期
        let node = lay_taffy_tree
            .new_leaf_with_context(taffy::Style::default(), id)
            .unwrap_or_trace(Some(id), debug);
        lay_taffy_nodes.insert(id, node);

        *topo_is_structure_dirty = true.into();
        *topo_is_sort_dirty = true.into();
        RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);

        id
    }

    /// 親子関係の追加
    #[track_caller]
    #[inline]
    pub(crate) fn add_child(
        parent: Entity,
        child: Entity,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &mut TopoParentsSecondary,
        topo_children: &mut TopoChildrenSecondary,
        topo_is_structure_dirty: &mut TopoIsStructureDirty,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_taffy_nodes: &mut LayoutTaffyNodesSecondary,
        debug: &DebugStore,
    ) {
        // 子がすでに別の親に属している場合は、古い親からデタッチ
        if let Some(old_parent) = *topo_parents.at(child)
            && old_parent != parent
        {
            TopologyStore::detach_from_parent(
                child,
                topo_parents,
                topo_children,
                topo_is_structure_dirty,
                topo_is_sort_dirty,
            );

            // 古い親の Taffy ノードから安全にデタッチ
            let old_parent_node = *lay_taffy_nodes.at(old_parent);
            let child_node = *lay_taffy_nodes.at(child);

            if let Ok(taffy_children) = lay_taffy_tree.children(old_parent_node)
                && taffy_children.contains(&child_node)
            {
                lay_taffy_tree
                    .remove_child(old_parent_node, child_node)
                    .unwrap_or_trace(Some(old_parent), debug);
            }

            // 古い親側の Taffy 順序とレイアウトを再同期して Dirty マーク
            LayoutStore::resync_taffy_children_order(
                old_parent,
                topo_children,
                lay_taffy_tree,
                lay_taffy_nodes,
                debug,
            );
            LayoutStore::mark_layout_dirty(
                old_parent,
                topo_active_masks,
                topo_parents,
                lay_dirty_entities,
                lay_taffy_tree,
                lay_taffy_nodes,
                debug,
            );
        }

        // 新しい親へのトポロジーアタッチ
        TopologyStore::attach_to_parent(
            parent,
            child,
            topo_parents,
            topo_children,
            topo_is_structure_dirty,
            topo_is_sort_dirty,
        );

        // 新しい親の Taffy ツリーの親子関係を永続的に更新
        let parent_node = *lay_taffy_nodes.at(parent);
        let child_node = *lay_taffy_nodes.at(child);
        lay_taffy_tree
            .add_child(parent_node, child_node)
            .unwrap_or_trace(Some(parent), debug);

        LayoutStore::mark_layout_dirty(
            parent,
            topo_active_masks,
            topo_parents,
            lay_dirty_entities,
            lay_taffy_tree,
            lay_taffy_nodes,
            debug,
        );
    }

    /// 親要素の特定の古い子要素を新しい子要素へ直接差し替える
    #[track_caller]
    #[inline]
    pub(crate) fn replace_child(
        parent: Entity,
        old_child: Entity,
        new_child: Entity,
        window: &mut WindowStore,
        system: &mut SystemStore,
        reactive: &mut ReactiveStore,
        events: &mut EventStore,
        contents: &mut ContentStore,
        topology: &mut TopologyStore,
        states: &mut StateStore,
        layouts: &mut LayoutStore,
        renders: &mut RenderStore,
        outputs: &mut OutputStore,
        acce: &mut AccessibilityStore,
        debug: &DebugStore,
    ) {
        // Taffy ツリー側の同期（古いノードを外し、新しいノードをアタッチ）
        let parent_node = *layouts.lay_taffy_nodes.at(parent);
        let new_node = *layouts.lay_taffy_nodes.at(new_child);
        layouts
            .lay_taffy_tree
            .add_child(parent_node, new_node)
            .unwrap_or_trace(Some(parent), debug);

        TopologyStore::replace_child_node(
            parent,
            old_child,
            new_child,
            &mut topology.topo_parents,
            &mut topology.topo_children,
            &mut topology.topo_is_structure_dirty,
            &mut topology.topo_is_sort_dirty,
        );

        // 古い子要素（およびその子孫）を完全に安全デスポーン
        TopologyStore::despawn_internal(
            old_child, window, system, reactive, events, contents, topology, states, layouts,
            renders, outputs, acce, debug,
        );

        LayoutStore::mark_layout_dirty(
            parent,
            &mut topology.topo_active_masks,
            &topology.topo_parents,
            &mut layouts.lay_dirty_entities,
            &mut layouts.lay_taffy_tree,
            &layouts.lay_taffy_nodes,
            debug,
        );
    }

    /// 要素を安全に破棄（Despawn）。親が消えた場合子はフレーム末尾のクリーンアップフェーズで一掃
    #[track_caller]
    #[inline]
    pub(crate) fn despawn_internal(
        id: Entity,
        window: &mut WindowStore,
        system: &mut SystemStore,
        reactive: &mut ReactiveStore,
        events: &mut EventStore,
        contents: &mut ContentStore,
        topology: &mut TopologyStore,
        states: &mut StateStore,
        layouts: &mut LayoutStore,
        renders: &mut RenderStore,
        outputs: &mut OutputStore,
        acce: &mut AccessibilityStore,
        debug: &DebugStore,
    ) {
        if !topology.topo_entities.contains_key(id) {
            return;
        }

        // キャッシュクリアの遅延処理用にキューに記録
        topology.topo_despawned_queue.push(id);

        topology.topo_is_structure_dirty.0 = true;
        topology.topo_is_sort_dirty.0 = true;

        // 親トポロジーおよび Taffy ツリーからのデタッチ
        // 自身がルート要素の場合親は None
        if let Some(parent_id) = *topology.topo_parents.at(id) {
            // 親も自分もレイアウトノードを持っている場合のみTaffyツリーからのデタッチ
            if let Some(&parent_node) = layouts.lay_taffy_nodes.find(parent_id) {
                let child_node = *layouts.lay_taffy_nodes.at(id); // 自分はあるはず
                let taffy_children = layouts
                    .lay_taffy_tree
                    .children(parent_node)
                    .unwrap_or_trace(Some(parent_id), debug);
                if taffy_children.contains(&child_node) {
                    layouts
                        .lay_taffy_tree
                        .remove_child(parent_node, child_node)
                        .unwrap_or_trace(Some(parent_id), debug);
                }
            }

            // 親がまだ生きていれば外す
            if let Some(parent_children) = topology.topo_children.find_mut(parent_id) {
                parent_children.retain(|x| *x != id);
            }
        }

        // Taffy ノード自体の削除
        if let Some(node) = layouts.lay_taffy_nodes.remove(id) {
            let _ = layouts.lay_taffy_tree.remove(node);
        }

        // 子要素を再帰的に削除
        if let Some(children_list) = topology.topo_children.remove(id) {
            for child_id in children_list {
                TopologyStore::despawn_internal(
                    child_id, window, system, reactive, events, contents, topology, states,
                    layouts, renders, outputs, acce, debug,
                );
            }
        }

        // 各ストアの SoA 配列から自分自身を一掃
        topology.despawn(id);
        states.despawn(id);
        layouts.despawn(id);
        renders.despawn(id);
        outputs.despawn(id);
        contents.despawn(id);
        events.despawn(id);
        reactive.despawn(id);
        window.despawn(id);
        system.despawn(id);
        acce.despawn(id);
    }

    /// セッションのクリーンアップを実行
    #[track_caller]
    #[inline]
    pub(crate) fn end_session(
        start_marker: usize,
        window: &mut WindowStore,
        system: &mut SystemStore,
        reactive: &mut ReactiveStore,
        events: &mut EventStore,
        contents: &mut ContentStore,
        topology: &mut TopologyStore,
        states: &mut StateStore,
        layouts: &mut LayoutStore,
        renders: &mut RenderStore,
        outputs: &mut OutputStore,
        acce: &mut AccessibilityStore,
        debug: &DebugStore,
    ) {
        // start_marker 以降に生成された要素をスキャン
        let spawned_in_session: Vec<Entity> = topology
            .topo_session_spawned
            .drain(start_marker..)
            .collect();

        for id in spawned_in_session {
            // 親が存在しない
            let has_no_parent = topology.topo_parents.at(id).is_none();
            // ルート要素としても登録されていない
            let is_not_root = !topology.topo_session_roots.contains(&id);

            if has_no_parent && is_not_root {
                TopologyStore::despawn_internal(
                    id, window, system, reactive, events, contents, topology, states, layouts,
                    renders, outputs, acce, debug,
                );
            }
        }
        // ルートリストをクリア
        topology.topo_session_roots.clear();
    }

    /// 親トポロジーから子要素をデタッチする
    #[track_caller]
    #[inline]
    pub(crate) fn detach_from_parent(
        child: Entity,
        topo_parents: &mut TopoParentsSecondary,
        topo_children: &mut TopoChildrenSecondary,
        topo_is_structure_dirty: &mut TopoIsStructureDirty,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
    ) -> Option<Entity> {
        let parent_id = (*topo_parents.at(child))?;
        topo_children.at_mut(parent_id).retain(|x| *x != child);
        topo_parents.insert(child, None);
        *topo_is_structure_dirty = true.into();
        *topo_is_sort_dirty = true.into();
        Some(parent_id)
    }

    /// 新しい親子関係を結合する
    #[inline]
    pub(crate) fn attach_to_parent(
        parent: Entity,
        child: Entity,
        topo_parents: &mut TopoParentsSecondary,
        topo_children: &mut TopoChildrenSecondary,
        topo_is_structure_dirty: &mut TopoIsStructureDirty,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
    ) {
        topo_parents.insert(child, Some(parent));
        let children_list = topo_children.at_mut(parent);
        if !children_list.contains(&child) {
            children_list.push(child);
        }
        *topo_is_structure_dirty = true.into();
        *topo_is_sort_dirty = true.into();
    }

    /// 親要素の特定の古い子要素を、順序を維持したまま新しい子要素へ直接差し替える
    #[inline]
    pub(crate) fn replace_child_node(
        parent: Entity,
        old_child: Entity,
        new_child: Entity,
        topo_parents: &mut TopoParentsSecondary,
        topo_children: &mut TopoChildrenSecondary,
        topo_is_structure_dirty: &mut TopoIsStructureDirty,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
    ) {
        if let Some(child) = topo_children
            .at_mut(parent)
            .iter_mut()
            .find(|x| **x == old_child)
        {
            *child = new_child;
        }
        topo_parents.insert(new_child, Some(parent));
        *topo_is_structure_dirty = true.into();
        *topo_is_sort_dirty = true.into();
    }

    /// DFS配列の高速再構築
    #[allow(unused)]
    #[track_caller]
    #[inline]
    pub(crate) fn rebuild_dfs_sequence(
        root: Entity,
        topo_flat_dfs_sequence: &mut TopoFlatDfsSequence,
        topo_is_structure_dirty: &mut TopoIsStructureDirty,
        topo_children: &TopoChildrenSecondary,
        debug: &DebugStore,
    ) {
        enum Task {
            Visit(Entity),
            Finish { index: usize },
        }

        topo_flat_dfs_sequence.entities.clear();
        topo_flat_dfs_sequence.subtree_sizes.clear();

        let mut stack = smallvec::SmallVec::<[Task; 32]>::new();
        stack.push(Task::Visit(root));

        while let Some(task) = stack.pop() {
            match task {
                Task::Visit(id) => {
                    let index = topo_flat_dfs_sequence.entities.len();

                    topo_flat_dfs_sequence.entities.push(id);
                    topo_flat_dfs_sequence.subtree_sizes.push(0);

                    // 子孫の処理が終わった後にポップされるよう先に Finish を積む
                    stack.push(Task::Finish { index });

                    // 子ノードを逆順で積む
                    let children_list = topo_children.at(id);
                    let len = children_list.len();
                    for i in (0..len).rev() {
                        stack.push(Task::Visit(children_list[i]));
                    }
                }
                Task::Finish { index } => {
                    // 子孫がすべて entities に追加し終わったので、
                    // 現在の全体の長さ - 自分が追加されたときのインデックスがそのままサブツリーサイズ
                    let diff = topo_flat_dfs_sequence.entities.len() - index;
                    let subtree_size: u32 = diff
                        .try_into()
                        .map_err(|e| MichiuUiError::ExceedsSubtreeLimit { source: e })
                        .unwrap_or_trace(None, debug);
                    topo_flat_dfs_sequence.subtree_sizes[index] = subtree_size;
                }
            }
        }
        *topo_is_structure_dirty = false.into();

        #[cfg(feature = "trace-lifecycle")]
        trace_lifecycle!(None, debug, || MichiuTrace::Dfs {
            after: Arc::from(topo_flat_dfs_sequence.entities.0.clone()),
            add: Some("Here, the is_structure_dirty flag changes to false.")
        });
    }

    #[inline]
    pub(crate) fn skip_content_children_if_needed(
        id: Entity,
        iter: &mut DfsSkippableIter,
        win_last_size: LastWindowSize,
        win_visibility_margin: WindowVisibilityMargin,
        topo_active_masks: &TopoMasksSecondary,
        lay_basic: &LayoutBasicSecondary,
        out_rects: &OutRectsSecondary,
    ) -> bool {
        let mask = topo_active_masks.at(id);
        if !mask.has_content_visibility() {
            return false;
        }
        // 設定されている場合のみ BasicLayout を見に行く
        let basic = lay_basic.at(id);

        let should_skip = match basic.content_visibility {
            ContentVisibility::Visible => false,
            ContentVisibility::Hidden => true,

            // 画面外にある場合のみスキップ
            ContentVisibility::Auto => {
                // 初回などで rect がまだ無いノードはスキップせず一度レイアウトさせる
                if out_rects.find(id).is_some() {
                    !OutputStore::intersects_window(
                        id,
                        win_last_size,
                        win_visibility_margin,
                        out_rects,
                    )
                } else {
                    false
                }
            }
        };

        if should_skip {
            iter.skip_children();
        }

        should_skip
    }

    #[inline]
    pub(crate) fn for_each_visibility(
        win_last_size: LastWindowSize,
        win_visibility_margin: WindowVisibilityMargin,
        topo_active_masks: &TopoMasksSecondary,
        topo_flat_dfs_sequence: &TopoFlatDfsSequence,
        lay_basic: &LayoutBasicSecondary,
        out_rects: &OutRectsSecondary,
        mut f: impl FnMut(Entity),
    ) {
        let mut iter = topo_flat_dfs_sequence.iter_skippable();

        while let Some(id) = iter.next() {
            f(id);

            let _ = TopologyStore::skip_content_children_if_needed(
                id,
                &mut iter,
                win_last_size,
                win_visibility_margin,
                topo_active_masks,
                lay_basic,
                out_rects,
            );
        }
    }

    /// 子孫要素のインタラクション状態を走査
    #[track_caller]
    #[inline]
    #[must_use]
    pub(crate) fn has_descendant_with_state(
        parent: Entity,
        state_flag: u128,
        topo_entities: &TopoEntitiesSlot,
        topo_active_masks: &TopoMasksSecondary,
        topo_children: &TopoChildrenSecondary,
    ) -> bool {
        let mut stack = SmallVec::<[Entity; 16]>::new();

        let list = topo_children.at(parent);
        stack.extend(list.iter().copied());

        while let Some(child_id) = stack.pop() {
            if topo_entities.contains_key(child_id)
                && topo_active_masks.at(child_id).has(state_flag)
            {
                return true;
            }

            let list = topo_children.at(child_id);
            stack.extend(list.iter().copied());
        }
        false
    }

    /// ウィンドウ内の最上位ルート要素の `Entity` を自律解決して返します。
    #[inline]
    pub(crate) fn find_root(
        topo_entities: &TopoEntitiesSlot,
        topo_parents: &TopoParentsSecondary,
        topo_flat_dfs_sequence: &TopoFlatDfsSequence,
    ) -> Option<Entity> {
        // すでにフラットシーケンスが構築されていればその先頭、
        // 無ければ topo_parents マップをスキャンして親が None の生存要素をフォールバック解決します
        topo_flat_dfs_sequence.first().copied().or_else(|| {
            topo_parents
                .iter()
                .find(|&(id, &parent_id)| {
                    // 親が None かつ、要素 id 自体が topo_entities に生存しているか
                    parent_id.is_none() && topo_entities.contains_key(id)
                })
                .map(|(id, _)| id)
        })
    }

    /// 直近の親要素（1世代上）が特定のインタラクション状態を持っているか検証
    #[track_caller]
    #[inline]
    pub(crate) fn has_parent_with_state(
        id: Entity,
        state_flag: u128,
        topo_entities: &TopoEntitiesSlot,
        topo_active_masks: &TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
    ) -> bool {
        let Some(parent_id) = *topo_parents.at(id) else {
            return false;
        };
        if !topo_entities.contains_key(parent_id) {
            return false;
        }
        let mask = topo_active_masks.at(parent_id);
        mask.has(state_flag)
    }

    /// ドロップ先コンテナのフレックス方向に基づいて、
    /// マウスのドロップ座標がどの子要素の手前（インデックス）に位置するかを逆引き算出。
    #[track_caller]
    #[inline]
    pub(crate) fn calculate_insert_index(
        parent: Entity,
        logical_pos: LayoutPoint,
        topo_children: &TopoChildrenSecondary,
        lay_flex: &LayoutFlexSecondary,
        out_rects: &OutRectsSecondary,
    ) -> usize {
        let is_row = lay_flex.flex_direction(parent).is_row();

        let mut insert_idx = 0;

        for (idx, &child) in topo_children.at(parent).iter().enumerate() {
            let rect = *out_rects.at(child);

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
        topo_parents: &TopoParentsSecondary,
    ) -> bool {
        if target == parent {
            return true;
        }
        let mut curr = target;
        while let Some(p) = *topo_parents.at(curr) {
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
    pub(crate) fn prepare_sorted_entities(
        win_last_size: LastWindowSize,
        topo_entities: &TopoEntitiesSlot,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_effective_z_indices: &mut TopoEffectiveZindicesSecondary,
        topo_sorted_entities: &mut TopoSortedEntitiesVec,
        topo_sort_cache: &mut TopoSortCacheVec,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
        topo_parents: &TopoParentsSecondary,
        topo_flat_dfs_sequence: &TopoFlatDfsSequence,
        lay_basic: &LayoutBasicSecondary,
        rnd_visual: &RenderVisualSecondary,
        out_clip_rects: &mut OutClipRectsSecondary,
        out_rects: &OutRectsSecondary,
        debug: &DebugStore,
    ) {
        if !topo_is_sort_dirty.0 {
            return;
        }

        let mut stack = smallvec::SmallVec::<[StackFrame; 32]>::new();
        let window_size = win_last_size.unwrap_or_default_trace(None, debug);
        let default_clip = LayoutRect::new(0.0, 0.0, window_size.width, window_size.height);

        topo_effective_z_indices.clear();
        topo_sort_cache.clear();

        let seq_len = topo_flat_dfs_sequence.entities.len();
        let mut i = 0;

        // DFS順配列を使って可視性フラグを高速に伝播、および出現インデックスの記録
        while i < seq_len {
            let id = topo_flat_dfs_sequence.entities[i];
            let subtree_size = topo_flat_dfs_sequence.subtree_sizes[i] as usize;

            // すでにデスポーンされた Entity はスキップ
            if !topo_entities.contains_key(id) {
                i += subtree_size.max(1);
                continue;
            }

            let parent_id = *topo_parents.at(id);

            // content-visibility: Hidden の一括スキップ
            let visibility = topo_active_masks.at(id).has_content_visibility();
            if visibility
                && let Some(basic) = lay_basic.find(id)
                && basic.content_visibility == ContentVisibility::Hidden
            {
                topo_active_masks
                    .at_mut(id)
                    .unset(ComponentMask::STATE_RENDER_VISIBLE);
                i += subtree_size;
                continue;
            }

            // 親がスタックのトップに一致するまで遡る
            while let Some(top) = stack.last() {
                if parent_id == Some(top.id) {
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
            let self_z = rnd_visual.find(id).and_then(|v| v.z_index);
            let parent_z = parent_id.and_then(|pid| topo_effective_z_indices.find(pid).copied());
            let eff_z = self_z.or(parent_z).unwrap_or(0);
            topo_effective_z_indices.insert(id, eff_z);

            // トランスフォームのインライン累積
            let (self_transform, transform_inherit) = match rnd_visual.find(id) {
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
            let rect = out_rects.find_or_default(id, debug);
            let eff_clip = *out_clip_rects.find_or(id, &default_clip, debug);

            // トランスフォームの適用されているブランチか伝播判定
            let is_parent_transform = parent_id.is_some_and(|p| {
                topo_active_masks
                    .at(p)
                    .has(ComponentMask::STATE_TRANSFORM_ACTIVE)
            });
            let has_self_transform = rnd_visual.find(id).is_some_and(|v| v.transform.is_some());
            let is_transform_active = is_parent_transform || has_self_transform;

            if is_transform_active {
                topo_active_masks
                    .at_mut(id)
                    .set(ComponentMask::STATE_TRANSFORM_ACTIVE);
            } else {
                topo_active_masks
                    .at_mut(id)
                    .unset(ComponentMask::STATE_TRANSFORM_ACTIVE);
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
            let is_parent_invisible = parent_id.is_some_and(|p| {
                !topo_active_masks
                    .at(p)
                    .has(ComponentMask::STATE_RENDER_VISIBLE)
            });

            // Bounding Box と クリップの交差矩形
            let intersect = bounding_box.intersect(&eff_clip);
            let is_self_invisible = intersect.width <= 0.0 || intersect.height <= 0.0;

            // content-visibility: Auto で画面外の場合の一括スキップ
            if visibility
                && (is_parent_invisible || is_self_invisible)
                && let Some(basic) = lay_basic.find(id)
                && basic.content_visibility == ContentVisibility::Auto
            {
                topo_active_masks
                    .at_mut(id)
                    .unset(ComponentMask::STATE_RENDER_VISIBLE);
                i += subtree_size;
                continue;
            }

            let is_visible = !is_parent_invisible && !is_self_invisible;

            if is_visible {
                topo_active_masks
                    .at_mut(id)
                    .set(ComponentMask::STATE_RENDER_VISIBLE);
                topo_sort_cache.push((id, eff_z, u32::try_from(i).unwrap_or(u32::MAX)));
            } else {
                topo_active_masks
                    .at_mut(id)
                    .unset(ComponentMask::STATE_RENDER_VISIBLE);
            }

            stack.push(StackFrame {
                id,
                matrix: eff_matrix,
            });

            // !!!!!!!!!!!!!!!!!!!!!!!!!!
            i += 1;
            // !!!!!!!!!!!!!!!!!!!!!!!!!!
        }

        // 抽出された可視要素のみを z_index と出現順でソート
        topo_sort_cache.sort_unstable_by_key(|&(_, z, dfs)| (z, dfs));

        // ソート結果から ID 配列を再構成
        topo_sorted_entities.clear();
        topo_sorted_entities.extend(topo_sort_cache.iter().map(|&(id, _, _)| id));

        *topo_is_sort_dirty = false.into();

        #[cfg(feature = "trace-lifecycle")]
        trace_lifecycle!(None, debug, || MichiuTrace::Sorted {
            after: Arc::from(topo_sorted_entities.0.clone()),
            add: Some("Here, the is_sort_dirty flag changes to false.")
        });
    }

    #[track_caller]
    #[inline]
    pub(crate) fn restore_child(
        src_id: Entity,
        holder: Entity,
        topo_parents: &mut TopoParentsSecondary,
        topo_children: &mut TopoChildrenSecondary,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_taffy_nodes: &mut LayoutTaffyNodesSecondary,
        debug: &DebugStore,
    ) {
        for child_id in topo_children.at(holder).clone() {
            // 子要素の親ポインタを元の要素に書き戻し
            topo_parents.insert(child_id, Some(src_id));

            // 元の要素の子要素リストへ復旧
            topo_children.at_mut(src_id).push(child_id);

            // Taffy 側の親子構造も、元の要素に繋ぎ戻し
            let src_node = *lay_taffy_nodes.at(src_id);
            let ph_node = *lay_taffy_nodes.at(holder);
            let child_node = *lay_taffy_nodes.at(child_id);

            lay_taffy_tree
                .remove_child(ph_node, child_node)
                .unwrap_or_trace(Some(child_id), debug);
            lay_taffy_tree
                .add_child(src_node, child_node)
                .unwrap_or_trace(Some(child_id), debug);
        }
    }

    #[inline]
    pub(crate) fn mark_dirty(
        id: Entity,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
        debug: &DebugStore,
    ) {
        LayoutStore::mark_layout_dirty(
            id,
            topo_active_masks,
            topo_parents,
            lay_dirty_entities,
            lay_taffy_tree,
            lay_taffy_nodes,
            debug,
        );
        RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);
    }

    /// マウス座標などが、要素の描画領域かつ表示枠内に収まっているかを判定。
    /// 階層的な早期枝刈りヒットテスト
    #[track_caller]
    #[inline]
    pub(crate) fn hit_test(
        point: LayoutPoint,
        win_last_size: LastWindowSize,
        evt_interaction_states: &EventInteractionStates,
        topo_entities: &TopoEntitiesSlot,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_effective_z_indices: &mut TopoEffectiveZindicesSecondary,
        topo_sorted_entities: &mut TopoSortedEntitiesVec,
        topo_sort_cache: &mut TopoSortCacheVec,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
        topo_parents: &TopoParentsSecondary,
        topo_flat_dfs_sequence: &TopoFlatDfsSequence,
        lay_basic: &LayoutBasicSecondary,
        rnd_visual: &RenderVisualSecondary,
        rnd_base_visual: &RenderBaseVisualSecondary,
        out_clip_rects: &mut OutClipRectsSecondary,
        out_rects: &OutRectsSecondary,
        debug: &DebugStore,
    ) -> Option<Entity> {
        TopologyStore::prepare_sorted_entities(
            win_last_size,
            topo_entities,
            topo_active_masks,
            topo_effective_z_indices,
            topo_sorted_entities,
            topo_sort_cache,
            topo_is_sort_dirty,
            topo_parents,
            topo_flat_dfs_sequence,
            lay_basic,
            rnd_visual,
            out_clip_rects,
            out_rects,
            debug,
        );
        for &id in topo_sorted_entities.iter().rev() {
            let is_drag_over = topo_active_masks
                .at(id)
                .has(ComponentMask::STATE_DND_DRAG_OVER);

            // ドラッグ中かつゴースト化した元の実体要素、およびプレースホルダー要素はヒットテストを強制スルーさせる
            if Some(id) == evt_interaction_states.dragged || is_drag_over {
                continue;
            }

            // 物理範囲に含まれているか
            if !out_rects.find_or_default(id, debug).contains(point) {
                continue;
            }

            // 親などの overflow 等でクリップされている表示範囲外ならスキップ
            if !out_clip_rects.find_or_default(id, debug).contains(point) {
                continue;
            }

            // pointer-events 設定の解決
            let pointer_events = rnd_visual.pointer_events(id, rnd_base_visual);
            if pointer_events == PointerEvents::None {
                continue; // 透過設定
            }

            #[cfg(feature = "trace-lifecycle")]
            trace_lifecycle!(None, debug, || MichiuTrace::HitTest {
                found: Some(id),
                hit_x: point.x,
                hit_y: point.y,
                add: None
            });

            return Some(id);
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
    pub(crate) fn tag<T: 'static>(e: Entity, topo_tag_registry: &mut MichiuTagRegistry) {
        topo_tag_registry.register_entity::<T>(e);
    }

    #[inline]
    pub(crate) fn tag_a11y<T: A11yInferenceTag + 'static>(
        e: Entity,
        topo_tag_registry: &mut MichiuTagRegistry,
    ) {
        topo_tag_registry.register_entity::<T>(e);
        topo_tag_registry.register_a11y_inference::<T>();
    }

    #[inline]
    pub(crate) fn try_query_first<T: 'static>(
        topo_tag_registry: &MichiuTagRegistry,
    ) -> Option<Entity> {
        topo_tag_registry
            .get_entities::<T>()
            .and_then(|t| t.first().copied())
    }

    #[track_caller]
    #[inline]
    pub(crate) fn query_first<T: 'static>(
        topo_tag_registry: &MichiuTagRegistry,
        debug: &DebugStore,
    ) -> Entity {
        topo_tag_registry
            .get_entities::<T>()
            .and_then(|t| t.first().copied())
            .unwrap_or_trace(None, debug, || MichiuUiError::TagNotFound {
                type_name: std::any::type_name::<T>(),
            })
    }

    #[inline]
    pub(crate) fn query_all<T: 'static>(
        topo_tag_registry: &MichiuTagRegistry,
    ) -> impl Iterator<Item = Entity> + '_ {
        topo_tag_registry
            .get_entities::<T>()
            .map(|t| t.iter().copied())
            .into_iter()
            .flatten()
    }

    #[inline]
    pub(crate) fn try_query_descendant<T: 'static>(
        parent: Entity,
        topo_tag_registry: &MichiuTagRegistry,
        topo_flat_dfs_sequence: &TopoFlatDfsSequence,
    ) -> Option<Entity> {
        topo_tag_registry.query_first_descendant_of_type::<T>(parent, topo_flat_dfs_sequence)
    }

    #[track_caller]
    #[inline]
    pub(crate) fn query_descendant<T: 'static>(
        parent: Entity,
        topo_tag_registry: &MichiuTagRegistry,
        topo_flat_dfs_sequence: &TopoFlatDfsSequence,
        debug: &DebugStore,
    ) -> Entity {
        topo_tag_registry
            .query_first_descendant_of_type::<T>(parent, topo_flat_dfs_sequence)
            .unwrap_or_trace(None, debug, || MichiuUiError::TagNotFound {
                type_name: std::any::type_name::<T>(),
            })
    }

    #[inline]
    pub(crate) fn query_descendants<'a, T: 'static>(
        parent: Entity,
        topo_tag_registry: &'a MichiuTagRegistry,
        topo_flat_dfs_sequence: &'a TopoFlatDfsSequence,
    ) -> impl Iterator<Item = Entity> + 'a {
        topo_tag_registry.query_descendants_of_type::<T>(parent, topo_flat_dfs_sequence)
    }

    #[inline]
    #[must_use]
    pub fn active_entities(&self) -> &TopoActiveEntitiesVec {
        &self.topo_active_entities
    }
    #[inline]
    #[must_use]
    pub fn active_masks(&self) -> &TopoMasksSecondary {
        &self.topo_active_masks
    }
    #[inline]
    #[must_use]
    pub fn children(&self) -> &TopoChildrenSecondary {
        &self.topo_children
    }
    #[inline]
    #[must_use]
    pub fn despawned_queue(&self) -> &TopoDespawnedQueueVec {
        &self.topo_despawned_queue
    }
    #[inline]
    #[must_use]
    pub fn effective_z_indices(&self) -> &TopoEffectiveZindicesSecondary {
        &self.topo_effective_z_indices
    }
    #[inline]
    #[must_use]
    pub fn entities(&self) -> &TopoEntitiesSlot {
        &self.topo_entities
    }
    #[inline]
    #[must_use]
    pub fn flat_dfs_sequence(&self) -> &TopoFlatDfsSequence {
        &self.topo_flat_dfs_sequence
    }
    #[inline]
    #[must_use]
    pub fn is_sort_dirty(&self) -> bool {
        self.topo_is_sort_dirty.0
    }
    #[inline]
    #[must_use]
    pub fn is_structure_dirty(&self) -> bool {
        self.topo_is_structure_dirty.0
    }
    #[inline]
    #[must_use]
    pub fn parents(&self) -> &TopoParentsSecondary {
        &self.topo_parents
    }
    #[inline]
    #[must_use]
    pub fn session_roots(&self) -> &TopoSessionRootsVec {
        &self.topo_session_roots
    }
    #[inline]
    #[must_use]
    pub fn session_spawned(&self) -> &TopoSessionSpawnedVec {
        &self.topo_session_spawned
    }
    #[inline]
    #[must_use]
    pub fn sort_cache(&self) -> &TopoSortCacheVec {
        &self.topo_sort_cache
    }
    #[inline]
    #[must_use]
    pub fn sorted_entities(&self) -> &TopoSortedEntitiesVec {
        &self.topo_sorted_entities
    }
    #[inline]
    #[must_use]
    pub fn tag_registry(&self) -> &MichiuTagRegistry {
        &self.topo_tag_registry
    }

    #[inline]
    pub fn active_entities_mut(&mut self) -> &mut TopoActiveEntitiesVec {
        &mut self.topo_active_entities
    }
    #[inline]
    pub fn active_masks_mut(&mut self) -> &mut TopoMasksSecondary {
        &mut self.topo_active_masks
    }
    #[inline]
    pub fn children_mut(&mut self) -> &mut TopoChildrenSecondary {
        &mut self.topo_children
    }
    #[inline]
    pub fn despawned_queue_mut(&mut self) -> &mut TopoDespawnedQueueVec {
        &mut self.topo_despawned_queue
    }
    #[inline]
    pub fn effective_z_indices_mut(&mut self) -> &mut TopoEffectiveZindicesSecondary {
        &mut self.topo_effective_z_indices
    }
    #[inline]
    pub fn entities_mut(&mut self) -> &mut TopoEntitiesSlot {
        &mut self.topo_entities
    }
    #[inline]
    pub fn flat_dfs_sequence_mut(&mut self) -> &mut TopoFlatDfsSequence {
        &mut self.topo_flat_dfs_sequence
    }
    #[inline]
    pub fn is_sort_dirty_mut(&mut self) -> &mut bool {
        &mut self.topo_is_sort_dirty
    }
    #[inline]
    pub fn is_structure_dirty_mut(&mut self) -> &mut bool {
        &mut self.topo_is_structure_dirty
    }
    #[inline]
    pub fn parents_mut(&mut self) -> &mut TopoParentsSecondary {
        &mut self.topo_parents
    }
    #[inline]
    pub fn session_roots_mut(&mut self) -> &mut TopoSessionRootsVec {
        &mut self.topo_session_roots
    }
    #[inline]
    pub fn session_spawned_mut(&mut self) -> &mut TopoSessionSpawnedVec {
        &mut self.topo_session_spawned
    }
    #[inline]
    pub fn sort_cache_mut(&mut self) -> &mut TopoSortCacheVec {
        &mut self.topo_sort_cache
    }
    #[inline]
    pub fn sorted_entities_mut(&mut self) -> &mut TopoSortedEntitiesVec {
        &mut self.topo_sorted_entities
    }
    #[inline]
    pub fn tag_registry_mut(&mut self) -> &mut MichiuTagRegistry {
        &mut self.topo_tag_registry
    }
}

impl TopoMasksSecondary {}

impl Context {
    /// 要素を新規に生成
    #[inline]
    pub(crate) fn spawn(&mut self, parent_id: Option<Entity>) -> Entity {
        TopologyStore::spawn(
            parent_id,
            &mut self.topology.topo_entities,
            &mut self.topology.topo_active_entities,
            &mut self.topology.topo_active_masks,
            &mut self.topology.topo_parents,
            &mut self.topology.topo_children,
            &mut self.topology.topo_session_spawned,
            &mut self.topology.topo_is_structure_dirty,
            &mut self.topology.topo_is_sort_dirty,
            &mut self.layouts.lay_taffy_tree,
            &mut self.layouts.lay_taffy_nodes,
            &mut self.renders.rnd_dirty_entities,
            &self.debug,
        )
    }

    /// 親子関係の追加
    #[inline]
    pub(crate) fn add_child(&mut self, parent: Entity, child: Entity) {
        TopologyStore::add_child(
            parent,
            child,
            &mut self.topology.topo_active_masks,
            &mut self.topology.topo_parents,
            &mut self.topology.topo_children,
            &mut self.topology.topo_is_structure_dirty,
            &mut self.topology.topo_is_sort_dirty,
            &mut self.layouts.lay_dirty_entities,
            &mut self.layouts.lay_taffy_tree,
            &mut self.layouts.lay_taffy_nodes,
            &self.debug,
        );
    }

    /// 親要素の特定の古い子要素を新しい子要素へ直接差し替える
    #[inline]
    pub(crate) fn replace_child(&mut self, parent: Entity, old_child: Entity, new_child: Entity) {
        TopologyStore::replace_child(
            parent,
            old_child,
            new_child,
            &mut self.window,
            &mut self.system,
            &mut self.reactive,
            &mut self.events,
            &mut self.contents,
            &mut self.topology,
            &mut self.states,
            &mut self.layouts,
            &mut self.renders,
            &mut self.outputs,
            &mut self.acce,
            &self.debug,
        );
    }

    // セッションの開始マーカーを取得
    #[inline]
    pub(crate) fn start_session(&mut self) -> usize {
        self.topology.topo_session_spawned.len()
    }

    // ルート要素として保護するIDを登録
    #[inline]
    pub(crate) fn register_root(&mut self, id: Entity) {
        self.topology.topo_session_roots.push(id);
        self.debug.dbg_root.0 = Some(id);
    }

    // セッションのクリーンアップを実行
    #[inline]
    pub(crate) fn end_session(&mut self, start_marker: usize) {
        TopologyStore::end_session(
            start_marker,
            &mut self.window,
            &mut self.system,
            &mut self.reactive,
            &mut self.events,
            &mut self.contents,
            &mut self.topology,
            &mut self.states,
            &mut self.layouts,
            &mut self.renders,
            &mut self.outputs,
            &mut self.acce,
            &self.debug,
        );
    }

    /// 要素を安全に破棄（Despawn）。親が消えた場合子はフレーム末尾のクリーンアップフェーズで自動修復・一掃
    #[inline]
    pub(crate) fn despawn_internal(&mut self, id: Entity) {
        TopologyStore::despawn_internal(
            id,
            &mut self.window,
            &mut self.system,
            &mut self.reactive,
            &mut self.events,
            &mut self.contents,
            &mut self.topology,
            &mut self.states,
            &mut self.layouts,
            &mut self.renders,
            &mut self.outputs,
            &mut self.acce,
            &self.debug,
        );
    }
}

#[cfg(test)]
mod tests;
