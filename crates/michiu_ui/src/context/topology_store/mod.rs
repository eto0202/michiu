use crate::{
    CapacityConfig, ComponentMask, Entity, TopoTagRegistry, define_secondary, define_smallvec,
    define_vec,
};
use derive_more::{Deref, DerefMut, IntoIterator};
use michiu_view::{ViewCol, ViewStore, view_cols};
use slotmap::{SecondaryMap, SlotMap};
use smallvec::SmallVec;

mod system;

#[derive(Debug, Clone, Default, Deref, DerefMut, IntoIterator, ViewCol)]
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

view_cols! {
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
    pub TopoIsStructureDirty(pub bool);

    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
    pub TopoIsSortDirty(pub bool);
}

#[derive(Debug, Clone, Default, ViewStore)]
pub struct TopoFlatDfsSequence {
    pub(crate) entities: FlatDfsSequenceVec,
    pub(crate) subtree_sizes: SubtreeSizesVec,
}
impl TopoFlatDfsSequence {
    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.entities.len()
    }
    #[inline]
    pub(crate) fn push(&mut self, e: Entity, size: u32) {
        self.entities.push(e);
        self.subtree_sizes.push(size);
    }
    #[inline]
    pub(crate) fn clear(&mut self) {
        self.entities.clear();
        self.subtree_sizes.clear();
    }
    #[inline]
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

#[derive(ViewStore)]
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
    pub(crate) topo_tag_registry: TopoTagRegistry,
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
            topo_tag_registry: TopoTagRegistry::new(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            topo_entities: TopoEntitiesSlot(SlotMap::with_capacity_and_key(c.topo_entities)),
            topo_active_entities: TopoActiveEntitiesVec(Vec::with_capacity(c.topo_active_entities)),
            topo_active_masks: TopoMasksSecondary(SecondaryMap::with_capacity(c.topo_active_masks)),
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
    pub fn tag_registry(&self) -> &TopoTagRegistry {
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
    pub fn tag_registry_mut(&mut self) -> &mut TopoTagRegistry {
        &mut self.topo_tag_registry
    }
}

#[cfg(test)]
mod tests;
