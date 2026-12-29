use crate::{
    BasicLayout, CapacityConfig, Entity, FlexDirection, FlexLayout, MichiuSoA, TextAlign,
    define_secondary, define_vec,
};
use michiu_view::{ViewStore, view_cols};
use slotmap::SecondaryMap;
use taffy::TaffyTree;

pub use scrollbar_store::*;

pub mod scrollbar_store;
mod system;

define_secondary!(pub struct LayoutTaffyNodes(taffy::NodeId));
define_secondary!(pub struct LayoutBasics(BasicLayout));
define_secondary!(pub struct LayoutFlexes(FlexLayout));
define_secondary!(pub struct LayoutBaseBasics(BasicLayout));
define_secondary!(pub struct LayoutBaseFlexes(FlexLayout));
define_secondary!(pub struct LayoutResolvedBasics(BasicLayout));
define_secondary!(pub struct LayoutResolvedFlexes(FlexLayout));

impl LayoutFlexes {
    #[inline]
    pub(crate) fn flex_direction(&self, id: Entity) -> FlexDirection {
        self.find(id).map_or_default(|f| f.flex_direction)
    }
}

impl LayoutResolvedFlexes {
    #[inline]
    pub(crate) fn text_algin(&self, id: Entity) -> TextAlign {
        self.find(id).map_or_default(|f| f.text_align)
    }
}

define_vec!(pub struct LayoutDirtyEntities(Entity));

view_cols! {
    #[derive(Debug, Clone)]
    pub LayoutTaffyTree(pub taffy::TaffyTree<Entity>);
}

#[derive(ViewStore)]
pub struct LayoutStore {
    #[view(sub)]
    pub(crate) scrollbar: ScrollbarStore,
    pub(crate) lay_dirty_entities: LayoutDirtyEntities,
    pub(crate) lay_taffy_tree: LayoutTaffyTree,
    pub(crate) lay_taffy_nodes: LayoutTaffyNodes,
    pub(crate) lay_basic: LayoutBasics,
    pub(crate) lay_flex: LayoutFlexes,
    pub(crate) lay_base_basic: LayoutBaseBasics,
    pub(crate) lay_base_flex: LayoutBaseFlexes,
    pub(crate) lay_resolved_basic: LayoutResolvedBasics,
    pub(crate) lay_resolved_flex: LayoutResolvedFlexes,
}

impl Default for LayoutStore {
    fn default() -> Self {
        Self::new()
    }
}

impl LayoutStore {
    #[must_use]
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            scrollbar: ScrollbarStore::new(),
            lay_dirty_entities: LayoutDirtyEntities(Vec::new()),
            lay_taffy_tree: TaffyTree::new().into(),
            lay_taffy_nodes: LayoutTaffyNodes(SecondaryMap::new()),
            lay_basic: LayoutBasics(SecondaryMap::new()),
            lay_flex: LayoutFlexes(SecondaryMap::new()),
            lay_base_basic: LayoutBaseBasics(SecondaryMap::new()),
            lay_base_flex: LayoutBaseFlexes(SecondaryMap::new()),
            lay_resolved_basic: LayoutResolvedBasics(SecondaryMap::new()),
            lay_resolved_flex: LayoutResolvedFlexes(SecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            scrollbar: ScrollbarStore::with_capacity(c),
            lay_dirty_entities: LayoutDirtyEntities(Vec::with_capacity(c.lay_dirty_entities)),
            lay_taffy_tree: TaffyTree::with_capacity(c.lay_taffy_tree).into(),
            lay_taffy_nodes: LayoutTaffyNodes(SecondaryMap::with_capacity(c.lay_taffy_nodes)),
            lay_basic: LayoutBasics(SecondaryMap::with_capacity(c.lay_basic)),
            lay_flex: LayoutFlexes(SecondaryMap::with_capacity(c.lay_flex)),
            lay_base_basic: LayoutBaseBasics(SecondaryMap::with_capacity(c.lay_base_basic)),
            lay_base_flex: LayoutBaseFlexes(SecondaryMap::with_capacity(c.lay_base_flex)),
            lay_resolved_basic: LayoutResolvedBasics(SecondaryMap::with_capacity(
                c.lay_resolved_basic,
            )),
            lay_resolved_flex: LayoutResolvedFlexes(SecondaryMap::with_capacity(
                c.lay_resolved_flex,
            )),
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.scrollbar.clear();
        self.lay_dirty_entities.clear();
        self.lay_taffy_tree = TaffyTree::new().into();
        self.lay_taffy_nodes.clear();
        self.lay_basic.clear();
        self.lay_flex.clear();
        self.lay_base_basic.clear();
        self.lay_base_flex.clear();
        self.lay_resolved_basic.clear();
        self.lay_resolved_flex.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.scrollbar.despawn(id);
        self.lay_dirty_entities.retain(|&x| x != id);
        self.lay_taffy_nodes.remove(id);
        self.lay_basic.remove(id);
        self.lay_flex.remove(id);
        self.lay_base_basic.remove(id);
        self.lay_base_flex.remove(id);
        self.lay_resolved_basic.remove(id);
        self.lay_resolved_flex.remove(id);
    }
}

impl LayoutStore {
    #[inline]
    #[must_use]
    pub fn base_basic(&self) -> &LayoutBaseBasics {
        &self.lay_base_basic
    }
    #[inline]
    #[must_use]
    pub fn base_flex(&self) -> &LayoutBaseFlexes {
        &self.lay_base_flex
    }
    #[inline]
    #[must_use]
    pub fn basic(&self) -> &LayoutBasics {
        &self.lay_basic
    }
    #[inline]
    #[must_use]
    pub fn dirty_entities(&self) -> &LayoutDirtyEntities {
        &self.lay_dirty_entities
    }
    #[inline]
    #[must_use]
    pub fn flex(&self) -> &LayoutFlexes {
        &self.lay_flex
    }
    #[inline]
    #[must_use]
    pub fn resolved_basic(&self) -> &LayoutResolvedBasics {
        &self.lay_resolved_basic
    }
    #[inline]
    #[must_use]
    pub fn resolved_flex(&self) -> &LayoutResolvedFlexes {
        &self.lay_resolved_flex
    }
    #[inline]
    #[must_use]
    pub fn taffy_nodes(&self) -> &LayoutTaffyNodes {
        &self.lay_taffy_nodes
    }
    #[inline]
    #[must_use]
    pub fn taffy_tree(&self) -> &TaffyTree<Entity> {
        &self.lay_taffy_tree
    }
    #[inline]
    #[must_use]
    pub fn bar_styles(&self) -> &ScrollbarStyles {
        &self.scrollbar.bar_styles
    }

    #[inline]
    pub fn base_basic_mut(&mut self) -> &mut LayoutBaseBasics {
        &mut self.lay_base_basic
    }
    #[inline]
    pub fn base_flex_mut(&mut self) -> &mut LayoutBaseFlexes {
        &mut self.lay_base_flex
    }
    #[inline]
    pub fn basic_mut(&mut self) -> &mut LayoutBasics {
        &mut self.lay_basic
    }
    #[inline]
    pub fn dirty_entities_mut(&mut self) -> &mut LayoutDirtyEntities {
        &mut self.lay_dirty_entities
    }
    #[inline]
    pub fn flex_mut(&mut self) -> &mut LayoutFlexes {
        &mut self.lay_flex
    }
    #[inline]
    pub fn resolved_basic_mut(&mut self) -> &mut LayoutResolvedBasics {
        &mut self.lay_resolved_basic
    }
    #[inline]
    pub fn resolved_flex_mut(&mut self) -> &mut LayoutResolvedFlexes {
        &mut self.lay_resolved_flex
    }
    #[inline]
    pub fn taffy_nodes_mut(&mut self) -> &mut LayoutTaffyNodes {
        &mut self.lay_taffy_nodes
    }
    #[inline]
    pub fn taffy_tree_mut(&mut self) -> &mut TaffyTree<Entity> {
        &mut self.lay_taffy_tree
    }
    #[inline]
    pub fn bar_styles_mut(&mut self) -> &mut ScrollbarStyles {
        &mut self.scrollbar.bar_styles
    }
}

#[cfg(test)]
mod tests;
