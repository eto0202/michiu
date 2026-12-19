use crate::{
    CapacityConfig, Entity, EventAction, EventListeners, LayoutPoint, define_vec, soa::MichiuSoA,
};
use derive_more::{Deref, DerefMut, IntoIterator};
use michiu_view::{ViewCol, ViewStore, view_cols};
use slotmap::SparseSecondaryMap;

mod system;

/// 実行時にウィンドウ内で現在アクティブになっている各状態の `Entity` を管理。
#[derive(Debug, Clone, Copy, Default, PartialEq, ViewCol)]
pub struct EventInteractionStates {
    pub hovered: Option<Entity>,
    pub focused: Option<Entity>,
    pub pressed: Option<Entity>,
    pub dragged: Option<Entity>,
}

impl EventInteractionStates {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub(crate) fn clear_entity(&mut self, id: Entity) {
        if self.hovered == Some(id) {
            self.hovered = None;
        }
        if self.focused == Some(id) {
            self.focused = None;
        }
        if self.pressed == Some(id) {
            self.pressed = None;
        }
        if self.dragged == Some(id) {
            self.dragged = None;
        }
    }
}

define_vec!(pub struct EventPendingActionsVec(EventAction));

#[derive(Debug, Default, Deref, DerefMut, IntoIterator, ViewCol)]
#[into_iterator(owned, ref, ref_mut)]
pub struct EventListenersSparse(SparseSecondaryMap<Entity, EventListeners>);

impl MichiuSoA for EventListenersSparse {
    type Item = EventListeners;
    #[inline]
    fn find(&self, id: Entity) -> Option<&Self::Item> {
        self.0.get(id)
    }
    #[inline]
    fn find_mut(&mut self, id: Entity) -> Option<&mut Self::Item> {
        self.0.get_mut(id)
    }
}

view_cols! {
    #[derive(Debug, Clone, Copy, Default)]
    pub EventCurrentPointerPos(pub Option<LayoutPoint>);
}

#[derive(ViewStore)]
pub struct EventStore {
    pub(crate) evt_listeners: EventListenersSparse,
    pub(crate) evt_interaction_states: EventInteractionStates,
    pub(crate) evt_current_pointer_position: EventCurrentPointerPos,
    pub(crate) evt_pending_actions: EventPendingActionsVec,
}

impl Default for EventStore {
    fn default() -> Self {
        Self::new()
    }
}

impl EventStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            evt_listeners: EventListenersSparse(SparseSecondaryMap::new()),
            evt_interaction_states: EventInteractionStates::new(),
            evt_current_pointer_position: None.into(),
            evt_pending_actions: EventPendingActionsVec(Vec::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            evt_listeners: EventListenersSparse(SparseSecondaryMap::with_capacity(c.evt_listeners)),
            evt_pending_actions: EventPendingActionsVec(Vec::with_capacity(c.evt_pending_actions)),
            ..Default::default()
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.evt_listeners.clear();
        self.evt_interaction_states = EventInteractionStates::new();
        self.evt_current_pointer_position.0 = None;
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.evt_listeners.remove(id);
        self.evt_interaction_states.clear_entity(id);
    }

    #[inline]
    #[must_use]
    pub fn current_pointer_position(&self) -> Option<LayoutPoint> {
        self.evt_current_pointer_position.0
    }
    #[inline]
    #[must_use]
    pub fn interaction_states(&self) -> &EventInteractionStates {
        &self.evt_interaction_states
    }
    #[inline]
    #[must_use]
    pub fn listeners(&self) -> &EventListenersSparse {
        &self.evt_listeners
    }
    #[inline]
    #[must_use]
    pub fn pending_actions(&self) -> &EventPendingActionsVec {
        &self.evt_pending_actions
    }

    #[inline]
    pub fn current_pointer_position_mut(&mut self) -> &mut Option<LayoutPoint> {
        &mut self.evt_current_pointer_position
    }
    #[inline]
    pub fn interaction_states_mut(&mut self) -> &mut EventInteractionStates {
        &mut self.evt_interaction_states
    }
    #[inline]
    pub fn listeners_mut(&mut self) -> &mut EventListenersSparse {
        &mut self.evt_listeners
    }
    #[inline]
    pub fn pending_actions_mut(&mut self) -> &mut EventPendingActionsVec {
        &mut self.evt_pending_actions
    }
}

#[cfg(test)]
mod tests;
