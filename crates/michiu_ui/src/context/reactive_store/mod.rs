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

define_slotmap!(pub struct ReactSignalsSlot(SignalId, Box<dyn std::any::Any>));
define_slotmap!(pub struct ReactEffectsSlot(EffectId, Effects));

define_secondary!(pub struct ReactSubscribersSecondary(SignalId, SmallVec<[EffectId; 8]>));
define_secondary!(pub struct ReactEntityEffectsSecondary(SmallVec<[(EffectCategory, EffectId); 8]>));
define_secondary!(pub struct ReactEffectToEntitySecondary(EffectId, Entity));

define_sparse_secondary!(pub struct ReactProvidersSparse(FxHashMap<std::any::TypeId, SignalId>));

define_vec!(pub struct ReactPendingEffectsVec(EffectId));

#[derive(ViewStore)]
pub struct ReactiveStore {
    pub(crate) react_signals: ReactSignalsSlot,
    pub(crate) react_effects: ReactEffectsSlot,
    pub(crate) react_subscribers: ReactSubscribersSecondary,
    pub(crate) react_entity_effects: ReactEntityEffectsSecondary,
    pub(crate) react_effect_to_entity: ReactEffectToEntitySecondary,
    pub(crate) react_pending_entity_effects: ReactPendingEffectsVec,
    pub(crate) react_providers: ReactProvidersSparse,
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
            react_signals: ReactSignalsSlot(SlotMap::with_key()),
            react_effects: ReactEffectsSlot(SlotMap::with_key()),
            react_subscribers: ReactSubscribersSecondary(SecondaryMap::new()),
            react_entity_effects: ReactEntityEffectsSecondary(SecondaryMap::new()),
            react_effect_to_entity: ReactEffectToEntitySecondary(SecondaryMap::new()),
            react_pending_entity_effects: ReactPendingEffectsVec(Vec::new()),
            react_providers: ReactProvidersSparse(SparseSecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            react_signals: ReactSignalsSlot(SlotMap::with_capacity_and_key(c.react_signals)),
            react_effects: ReactEffectsSlot(SlotMap::with_capacity_and_key(c.react_effects)),
            react_subscribers: ReactSubscribersSecondary(SecondaryMap::with_capacity(
                c.react_subscribers,
            )),
            react_entity_effects: ReactEntityEffectsSecondary(SecondaryMap::with_capacity(
                c.react_entity_effects,
            )),
            react_effect_to_entity: ReactEffectToEntitySecondary(SecondaryMap::with_capacity(
                c.react_effect_to_entity,
            )),
            react_pending_entity_effects: ReactPendingEffectsVec(Vec::with_capacity(
                c.react_pending_entity_effects,
            )),
            react_providers: ReactProvidersSparse(SparseSecondaryMap::with_capacity(
                c.react_providers,
            )),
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
    pub fn effect_to_entity(&self) -> &ReactEffectToEntitySecondary {
        &self.react_effect_to_entity
    }
    #[inline]
    #[must_use]
    pub fn effects(&self) -> &ReactEffectsSlot {
        &self.react_effects
    }
    #[inline]
    #[must_use]
    pub fn entity_effects(&self) -> &ReactEntityEffectsSecondary {
        &self.react_entity_effects
    }
    #[inline]
    #[must_use]
    pub fn pending_entity_effects(&self) -> &ReactPendingEffectsVec {
        &self.react_pending_entity_effects
    }
    #[inline]
    #[must_use]
    pub fn providers(&self) -> &ReactProvidersSparse {
        &self.react_providers
    }
    #[inline]
    #[must_use]
    pub fn signals(&self) -> &ReactSignalsSlot {
        &self.react_signals
    }
    #[inline]
    #[must_use]
    pub fn subscribers(&self) -> &ReactSubscribersSecondary {
        &self.react_subscribers
    }

    #[inline]
    pub fn effect_to_entity_mut(&mut self) -> &mut ReactEffectToEntitySecondary {
        &mut self.react_effect_to_entity
    }
    #[inline]
    pub fn effects_mut(&mut self) -> &mut ReactEffectsSlot {
        &mut self.react_effects
    }
    #[inline]
    pub fn entity_effects_mut(&mut self) -> &mut ReactEntityEffectsSecondary {
        &mut self.react_entity_effects
    }
    #[inline]
    pub fn pending_entity_effects_mut(&mut self) -> &mut ReactPendingEffectsVec {
        &mut self.react_pending_entity_effects
    }
    #[inline]
    pub fn providers_mut(&mut self) -> &mut ReactProvidersSparse {
        &mut self.react_providers
    }
    #[inline]
    pub fn signals_mut(&mut self) -> &mut ReactSignalsSlot {
        &mut self.react_signals
    }
    #[inline]
    pub fn subscribers_mut(&mut self) -> &mut ReactSubscribersSecondary {
        &mut self.react_subscribers
    }
}

#[cfg(test)]
mod tests;
