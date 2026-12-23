use crate::{
    ActiveTransition, AnimationCurve, CapacityConfig, Entity, Focusable, FontDate,
    InteractionStyles, MichiuSoA, PlaybackCount, PointerEvents, PropertyList, TransitionValue,
    UserSelect, VisualProperty, define_secondary, define_sparse_secondary, define_vec,
};
use derive_more::IntoIterator;
use michiu_view::{ViewStore, view_cols};
use rustc_hash::{FxBuildHasher, FxHashSet};
use slotmap::{SecondaryMap, SparseSecondaryMap};
use std::time::{Duration, Instant};

mod system;

/// CPU 側で現在再生中の動的なキーフレームアニメーションの状態
#[derive(Debug, Clone)]
pub struct ActiveAnimation {
    pub property: PropertyList,
    pub start_time: Instant,
    pub duration: Duration,
    pub iteration_count: PlaybackCount,
    pub curve: AnimationCurve,

    // 回転アニメーションなどのために、現在の周回（ループ）における開始ベース値と目標値を定義
    pub start_value: TransitionValue,
    pub end_value: TransitionValue,
}

define_secondary!(pub struct RenderVisuals(VisualProperty));
define_secondary!(pub struct RenderBaseVisuals(VisualProperty));
define_secondary!(pub struct RenderInteractions(InteractionStyles));

define_sparse_secondary!(pub struct RenderActiveTransitions(Vec<ActiveTransition>));
define_sparse_secondary!(pub struct RenderActiveAnimations(Vec<ActiveAnimation>));

define_vec!(pub struct RenderDirtyEntities(Entity));

impl RenderVisuals {
    #[inline]
    pub(crate) fn auto_wrap(&self, id: Entity) -> bool {
        self.find(id).and_then(|v| v.auto_wrap).unwrap_or(false)
    }
    #[inline]
    pub(crate) fn font(&self, id: Entity) -> FontDate {
        self.find(id).map_or_default(|v| v.font.clone())
    }

    #[inline]
    pub(crate) fn user_select(&self, id: Entity) -> UserSelect {
        self.find(id)
            .and_then(|v| v.user_select)
            .unwrap_or_default()
    }

    #[inline]
    pub(crate) fn pointer_events(
        &self,
        id: Entity,
        rnd_base_visual: &RenderBaseVisuals,
    ) -> PointerEvents {
        self.find(id)
            .and_then(|v| v.pointer_events)
            .or_else(|| rnd_base_visual.find(id).and_then(|v| v.pointer_events))
            .unwrap_or_default()
    }

    #[inline]
    pub(crate) fn focusable(&self, id: Entity) -> Focusable {
        self.find(id).and_then(|v| v.focusable).unwrap_or_default()
    }
}

view_cols! {
    #[derive(Debug, Clone, Default, IntoIterator)]
    #[into_iterator(owned, ref, ref_mut)]
    pub RenderActiveExternalVisuals(pub FxHashSet<Entity>);

    #[derive(Debug, Clone, Default)]
    pub RenderLastTickTime(pub Option<Instant>);
}

#[derive(ViewStore)]
pub struct RenderStore {
    pub(crate) rnd_dirty_entities: RenderDirtyEntities,
    pub(crate) rnd_visual: RenderVisuals,
    pub(crate) rnd_base_visual: RenderBaseVisuals,
    pub(crate) rnd_interaction: RenderInteractions,
    pub(crate) rnd_active_transitions: RenderActiveTransitions,
    pub(crate) rnd_active_animations: RenderActiveAnimations,
    pub(crate) rnd_active_external_visual: RenderActiveExternalVisuals,
    pub(crate) rnd_last_tick_time: RenderLastTickTime,
}

impl Default for RenderStore {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderStore {
    #[must_use]
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            rnd_dirty_entities: RenderDirtyEntities(Vec::new()),
            rnd_visual: RenderVisuals(SecondaryMap::new()),
            rnd_base_visual: RenderBaseVisuals(SecondaryMap::new()),
            rnd_interaction: RenderInteractions(SecondaryMap::new()),
            rnd_active_transitions: RenderActiveTransitions(SparseSecondaryMap::new()),
            rnd_active_animations: RenderActiveAnimations(SparseSecondaryMap::new()),
            rnd_active_external_visual: FxHashSet::default().into(),
            rnd_last_tick_time: None.into(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            rnd_dirty_entities: RenderDirtyEntities(Vec::with_capacity(c.rnd_dirty_entities)),
            rnd_visual: RenderVisuals(SecondaryMap::with_capacity(c.rnd_visual)),
            rnd_base_visual: RenderBaseVisuals(SecondaryMap::with_capacity(c.rnd_base_visual)),
            rnd_interaction: RenderInteractions(SecondaryMap::with_capacity(c.rnd_interaction)),
            rnd_active_transitions: RenderActiveTransitions(SparseSecondaryMap::with_capacity(
                c.rnd_active_transitions,
            )),
            rnd_active_animations: RenderActiveAnimations(SparseSecondaryMap::with_capacity(
                c.rnd_active_animations,
            )),
            rnd_active_external_visual: FxHashSet::with_capacity_and_hasher(
                c.rnd_active_external_visual,
                FxBuildHasher,
            )
            .into(),
            ..Default::default()
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.rnd_dirty_entities.clear();
        self.rnd_visual.clear();
        self.rnd_base_visual.clear();
        self.rnd_interaction.clear();
        self.rnd_active_transitions.clear();
        self.rnd_active_animations.clear();
        self.rnd_active_external_visual.clear();
        self.rnd_last_tick_time.0 = None;
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.rnd_dirty_entities.retain(|&x| x != id);
        self.rnd_visual.remove(id);
        self.rnd_base_visual.remove(id);
        self.rnd_interaction.remove(id);
        self.rnd_active_transitions.remove(id);
        self.rnd_active_animations.remove(id);
        self.rnd_active_external_visual.remove(&id);
    }

    #[inline]
    #[must_use]
    pub fn active_animations(&self) -> &RenderActiveAnimations {
        &self.rnd_active_animations
    }
    #[inline]
    #[must_use]
    pub fn active_transitions(&self) -> &RenderActiveTransitions {
        &self.rnd_active_transitions
    }
    #[inline]
    #[must_use]
    pub fn active_external_visual(&self) -> &FxHashSet<Entity> {
        &self.rnd_active_external_visual
    }
    #[inline]
    #[must_use]
    pub fn base_visual(&self) -> &RenderBaseVisuals {
        &self.rnd_base_visual
    }
    #[inline]
    #[must_use]
    pub fn dirty_entities(&self) -> &RenderDirtyEntities {
        &self.rnd_dirty_entities
    }
    #[inline]
    #[must_use]
    pub fn interaction(&self) -> &RenderInteractions {
        &self.rnd_interaction
    }
    #[inline]
    #[must_use]
    pub fn last_tick_time(&self) -> Option<Instant> {
        self.rnd_last_tick_time.0
    }
    #[inline]
    #[must_use]
    pub fn visual(&self) -> &RenderVisuals {
        &self.rnd_visual
    }

    #[inline]
    pub fn active_animations_mut(&mut self) -> &mut RenderActiveAnimations {
        &mut self.rnd_active_animations
    }
    #[inline]
    pub fn active_transitions_mut(&mut self) -> &mut RenderActiveTransitions {
        &mut self.rnd_active_transitions
    }
    #[inline]
    pub fn active_external_visual_mut(&mut self) -> &mut FxHashSet<Entity> {
        &mut self.rnd_active_external_visual
    }
    #[inline]
    pub fn base_visual_mut(&mut self) -> &mut RenderBaseVisuals {
        &mut self.rnd_base_visual
    }
    #[inline]
    pub fn dirty_entities_mut(&mut self) -> &mut RenderDirtyEntities {
        &mut self.rnd_dirty_entities
    }
    #[inline]
    pub fn interaction_mut(&mut self) -> &mut RenderInteractions {
        &mut self.rnd_interaction
    }
    #[inline]
    pub fn last_tick_time_mut(&mut self) -> &mut Option<Instant> {
        &mut self.rnd_last_tick_time
    }
    #[inline]
    pub fn visual_mut(&mut self) -> &mut RenderVisuals {
        &mut self.rnd_visual
    }
}

#[cfg(test)]
mod tests;
