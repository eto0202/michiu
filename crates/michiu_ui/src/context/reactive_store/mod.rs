use crate::{
    CapacityConfig, Context, EffectId, Entity, SignalId, define_secondary, define_slotmap,
    define_sparse_secondary, define_vec,
};
use michiu_view::ViewStore;
use rustc_hash::FxHashMap;
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap};
use smallvec::SmallVec;

mod system;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectCategory {
    None,
    Custom(Option<u64>),
    Style,
    Text,
    Input,
    Contents,
    Accessibility,
    ActiveState,
    SelectState,
    DisableState,
    FocusState,
    FocusableState,
}

pub struct Effects(pub Box<dyn FnMut(&mut Context)>);
impl std::fmt::Debug for Effects {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Effects(<closure>)")
    }
}

define_slotmap!(pub struct ReactSignals(SignalId, Box<dyn std::any::Any>));
define_slotmap!(pub struct ReactEffects(EffectId, Effects));

define_secondary!(pub struct ReactSubscribers(SignalId, SmallVec<[EffectId; 8]>));
define_secondary!(pub struct ReactEntityEffects(SmallVec<[(EffectCategory, EffectId); 8]>));
define_secondary!(pub struct ReactEffectToEntities(EffectId, Entity));

define_sparse_secondary!(pub struct ReactProviders(FxHashMap<std::any::TypeId, SignalId>));

define_vec!(pub struct ReactPendingEffects(EffectId));

#[derive(ViewStore)]
pub struct ReactiveStore {
    pub(crate) react_signals: ReactSignals,
    pub(crate) react_effects: ReactEffects,
    pub(crate) react_subscribers: ReactSubscribers,
    pub(crate) react_entity_effects: ReactEntityEffects,
    pub(crate) react_effect_to_entity: ReactEffectToEntities,
    pub(crate) react_pending_entity_effects: ReactPendingEffects,
    pub(crate) react_providers: ReactProviders,
}

impl Default for ReactiveStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ReactiveStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            react_signals: ReactSignals(SlotMap::with_key()),
            react_effects: ReactEffects(SlotMap::with_key()),
            react_subscribers: ReactSubscribers(SecondaryMap::new()),
            react_entity_effects: ReactEntityEffects(SecondaryMap::new()),
            react_effect_to_entity: ReactEffectToEntities(SecondaryMap::new()),
            react_pending_entity_effects: ReactPendingEffects(Vec::new()),
            react_providers: ReactProviders(SparseSecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            react_signals: ReactSignals(SlotMap::with_capacity_and_key(c.react_signals)),
            react_effects: ReactEffects(SlotMap::with_capacity_and_key(c.react_effects)),
            react_subscribers: ReactSubscribers(SecondaryMap::with_capacity(c.react_subscribers)),
            react_entity_effects: ReactEntityEffects(SecondaryMap::with_capacity(
                c.react_entity_effects,
            )),
            react_effect_to_entity: ReactEffectToEntities(SecondaryMap::with_capacity(
                c.react_effect_to_entity,
            )),
            react_pending_entity_effects: ReactPendingEffects(Vec::with_capacity(
                c.react_pending_entity_effects,
            )),
            react_providers: ReactProviders(SparseSecondaryMap::with_capacity(c.react_providers)),
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.react_signals.clear();
        self.react_effects.clear();
        self.react_subscribers.clear();
        self.react_entity_effects.clear();
        self.react_effect_to_entity.clear();
        self.react_pending_entity_effects.clear();
        self.react_providers.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        if let Some(react_effects) = self.react_entity_effects.remove(id) {
            for (_, effect_id) in react_effects {
                self.react_effects.remove(effect_id);
                self.react_effect_to_entity.remove(effect_id);
                self.react_pending_entity_effects
                    .retain(|&x| x != effect_id);
            }
        }
        self.react_providers.remove(id);
    }

    #[inline]
    #[must_use]
    pub fn effect_to_entity(&self) -> &ReactEffectToEntities {
        &self.react_effect_to_entity
    }
    #[inline]
    #[must_use]
    pub fn effects(&self) -> &ReactEffects {
        &self.react_effects
    }
    #[inline]
    #[must_use]
    pub fn entity_effects(&self) -> &ReactEntityEffects {
        &self.react_entity_effects
    }
    #[inline]
    #[must_use]
    pub fn pending_entity_effects(&self) -> &ReactPendingEffects {
        &self.react_pending_entity_effects
    }
    #[inline]
    #[must_use]
    pub fn providers(&self) -> &ReactProviders {
        &self.react_providers
    }
    #[inline]
    #[must_use]
    pub fn signals(&self) -> &ReactSignals {
        &self.react_signals
    }
    #[inline]
    #[must_use]
    pub fn subscribers(&self) -> &ReactSubscribers {
        &self.react_subscribers
    }

    #[inline]
    pub fn effect_to_entity_mut(&mut self) -> &mut ReactEffectToEntities {
        &mut self.react_effect_to_entity
    }
    #[inline]
    pub fn effects_mut(&mut self) -> &mut ReactEffects {
        &mut self.react_effects
    }
    #[inline]
    pub fn entity_effects_mut(&mut self) -> &mut ReactEntityEffects {
        &mut self.react_entity_effects
    }
    #[inline]
    pub fn pending_entity_effects_mut(&mut self) -> &mut ReactPendingEffects {
        &mut self.react_pending_entity_effects
    }
    #[inline]
    pub fn providers_mut(&mut self) -> &mut ReactProviders {
        &mut self.react_providers
    }
    #[inline]
    pub fn signals_mut(&mut self) -> &mut ReactSignals {
        &mut self.react_signals
    }
    #[inline]
    pub fn subscribers_mut(&mut self) -> &mut ReactSubscribers {
        &mut self.react_subscribers
    }
}

#[cfg(test)]
mod tests;
