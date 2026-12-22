//! # `Context`
//!
//! A central database maintaining the entire state of the UI application, serving as the core struct that aggregates pipeline operations.
//!
//! ---
//!
//! ## Overview
//!
//! `Context` is not a bloated “god object” that encapsulates logic; rather, it is designed as a centralized database bundling multiple role-specific stores.
//! Each store contains a Structure of Arrays (SoA) categorized by its responsibility along with dedicated associated functions. By explicitly passing only the required SoA slices to each processing phase via split borrowing, it achieves a zero-cost, memory-safe internal pipeline.
//!
//! For application developers, these functions are aggregated and exposed as convenient methods directly on `Context`.
//!
//! ---
//!
//! ## Important Constraint: Threading Model
//!
//! > **Warning: UI Thread Affinity**
//! > `Context` is bound to a thread-local context and **can only be accessed and manipulated on the main thread (UI thread)**.
//! > Direct manipulation of `Context` from background (worker) threads is not supported.
//!
//! To update state from a worker thread, dispatch messages back to the UI thread using the crate's asynchronous task dispatch system or standard channels (such as `std::sync::mpsc`).
//!
//! ---
//!
//! ## Two Primary Usage Scenarios
//!
//! In application development, you will primarily interact with `Context` (or `&mut Context`) in the following two contexts:
//!
//! ### 1. Lifecycle Control Within the Main Loop
//! When driving your own window procedure or event loop, you explicitly invoke each phase of the pipeline:
//!
//! * [`inject_action`](Context::inject_action): Enqueues OS input events
//! * [`process_events`](Context::process_events): Flushes the event queue and updates interaction states
//! * [`tick_system_frame`](Context::tick_system_frame): Advances animations and internal timers
//! * [`sync_layout`](Context::sync_layout): Executes two-pass Flexbox layout resolution
//! * [`collect_render_data`](Context::collect_render_data): Collection and Processing of Data for Rendering
//! * [`update_accessibility`](Context::update_accessibility): Synchronizes the AccessKit tree
//!
//! ### 2. Entity Manipulation Within Event Handlers
//! In `_with`-style handlers (such as `on_click_with`), the context is provided via the `cx: &mut Context` parameter:
//!
//! * `cx.current()`: Retrieves the entity that triggered the event
//! * `cx.query_first::<T>()` / `cx.try_query_first::<T>()`: Searches for other entities using a marker tag
//! * `cx.find_root()`: Retrieves the root entity
//! * `cx.pointer_position()` / `cx.window_last_size()`: Retrieves the current pointer position or window dimensions
//!
//! For additional methods, please refer to the [`Context`] method documentation.
//!
//! ---
//!
//! ## Internal Structure: Independent Stores
//!
//! Internally, `Context` is divided into distinct stores aligned with the execution phases of the pipeline:
//!
//! | Category | Store | Responsibilities & Stored Data |
//! | :--- | :--- | :--- |
//! | **Environment & System** | `window` | Window properties |
//! | | `system` | Text layout engine and task messaging subsystem |
//! | **Structure & State** | `events` | Event listeners and active interaction states (hover, focus, etc.) |
//! | | `reactive` | Signals, reactive dependencies, and effect runtimes |
//! | | `contents` | Text strings and dynamic input content |
//! | | `topology` | Primary entity lifecycle map and structural tree hierarchies |
//! | | `states` | Drag-and-drop, resize, scrolling, and text selection state |
//! | **Computation & Evaluation** | `layouts` | Base, current, and resolved layout measurements |
//! | **Rendering & Output** | `renders` | Non-layout visual properties and animation states |
//! | | `outputs` | Absolute coordinate caches across current and previous frames |
//! | | `acce` | Node tree synchronized with AccessKit |
//! | **Diagnostics** | `debug` | Logs, profiling traces, and snapshot data for MichiuInspector |
//!
//! ---
//!
//! ## Internal Architecture
//!
//! In Rust, inter-method state mutation on a monolithic struct (`Context`) typically triggers `&mut self` borrow conflicts.
//! `michiu_ui` circumvents this without runtime overhead using a clean three-layer model:
//!
//! 1. **Store Layer**:
//!    Domain logic is encapsulated within associated functions on each store. This keeps namespaces clean, and each function takes only the exact SoA slices it needs.
//!    All parameters use store-specific prefixes, and argument ordering is strictly defined *(not that we always stick to it ourselves, though)*.
//! 2. **[`Pipeline`] Layer**:
//!    Executes **split borrowing** across the stores in `Context`, treating them as distinct fields, and dispatches them into the relevant store functions in sequential order. The entire frame lifecycle is centralized here.
//! 3. **Context Layer**:
//!    Wraps the store and pipeline invocations into a coherent, developer-friendly facade API.
//!
//! ---
//!
//! ## Low-Level Operations and Escape Hatches (`RawContext`)
//!
//! While `Context` fields are encapsulated via `pub(crate)`, advanced developers implementing custom renderers or tailoring the pipeline can use [`raw_context_mut`](Context::raw_context_mut) as an escape hatch to directly access internal stores and raw SoA buffers.
//!
//! ### Why Use `RawContext`? (Enabling Split Borrows)
//!
//! Calling methods on `&mut Context` causes Rust's borrow checker to mutably borrow the entire structure exclusively.
//! Because [`RawContext<'a>`] exposes all stores as individual `pub &'a mut Store` fields, it enables advanced split borrows—such as simultaneously taking mutable borrows of the layout and render stores and passing them to distinct functions.
//!
//! ```rust,ignore
//! use michiu_ui::prelude::*;
//!
//! let mut context = Context::new();
//!
//! // 1. Obtain a RawContext where each store is exposed as an independent mutable reference
//! let mut raw = context.raw_context_mut();
//!
//! // 2. Perform split borrows across multiple stores simultaneously
//! // Example: Access the raw SoA buffers for topology and layout concurrently
//! let entities: &mut TopoEntitiesSlot = raw.topology.entities_mut();
//! let basic: &mut LayoutBasicSecondary = raw.layouts.basic_mut();
//!
//! custom_low_level_pass(entities, basic);
//! ```
//!
//! ### Primary Use Cases
//!
//! * **Custom Pipeline Assembly**:
//!   When you need to reconstruct frame execution steps with custom timing or order, bypassing the default [`Pipeline`].
//! * **Direct SoA Mutation**:
//!   When bypassing library processing to directly modify or add to the SoA.
//! * **External Diagnostics & Tooling**:
//!   When extracting live internal metrics or entity structures for custom visualization. (Note: for general logging and snapshots, [`MichiuInspector`] is recommended).
//!
//! > **Warning: Preserving Internal Invariants**
//! > Methods with the `_mut` suffix (which return raw mutable references to SoA buffers) completely bypass automatic dependency propagation and dirty-flag tracking.
//! > Use these lower-level APIs only when fully aware of the engine's internal invariants to prevent entity ID desynchronization or broken lifecycle states.

pub mod acce_store;
pub mod config;
pub mod content_store;
pub mod debug_store;
pub mod event_store;
pub mod layout_store;
pub mod output_store;
pub mod pipeline;
pub mod reactive_store;
pub mod render_store;
pub mod soa;
pub mod state_store;
pub mod system_store;
pub mod topology_store;
pub mod window_store;

pub use acce_store::*;
pub use config::*;
pub use content_store::*;
pub use debug_store::*;
pub use event_store::*;
pub use layout_store::*;
use michiu_view::{ViewStore, prelude::ViewStoreExt};
pub use output_store::*;
pub use pipeline::*;
pub use reactive_store::*;
pub use render_store::*;
pub use state_store::*;
pub use system_store::*;
pub use topology_store::*;
pub use window_store::*;

#[cfg(feature = "trace-lifecycle")]
use crate::trace_lifecycle;
use crate::{
    Backdrop, BasicLayout, CaretBlinkState, ComponentMask, ContextGuard, CursorIcon, Entity,
    ExternalTexture, ExternalVisual, FlexLayout, InteractionState, IntoEffectProp, LayoutPoint,
    LayoutRect, LayoutSize, MichiuSoA, MichiuUiError, PropertyList, QuadInstance, ReadSignal,
    RendererView, SysTextEngine, VisualProperty, WriteSignal, a11y::A11yInferenceTag, bind_context,
    flush_trace, handle_on_click,
};
use std::{borrow::Cow, sync::Arc};
use windows::Win32::Foundation::HWND;

/// A central database maintaining the entire state of the UI application, serving as the core struct that aggregates pipeline operations.
///
/// Internally, `Context` is divided into distinct stores aligned with the execution phases of the pipeline:
///
/// | Category | Store | Responsibilities & Stored Data |
/// | :--- | :--- | :--- |
/// | **Environment & System** | `window` | Window properties |
/// | | `system` | Text layout engine and task messaging subsystem |
/// | **Structure & State** | `events` | Event listeners and active interaction states (hover, focus, etc.) |
/// | | `reactive` | Signals, reactive dependencies, and effect runtimes |
/// | | `contents` | Text strings and dynamic input content |
/// | | `topology` | Primary entity lifecycle map and structural tree hierarchies |
/// | | `states` | Drag-and-drop, resize, scrolling, and text selection state |
/// | **Computation & Evaluation** | `layouts` | Base, current, and resolved layout measurements |
/// | **Rendering & Output** | `renders` | Non-layout visual properties and animation states |
/// | | `outputs` | Absolute coordinate caches across current and previous frames |
/// | | `acce` | Node tree synchronized with AccessKit |
/// | **Diagnostics** | `debug` | Logs, profiling traces, and snapshot data for MichiuInspector |
#[derive(ViewStore)]
pub struct Context {
    /// Responsibilities & Stored Data: Window properties
    #[view(sub)]
    pub(crate) window: WindowStore,

    /// Responsibilities & Stored Data: Text layout engine and task messaging subsystem
    #[view(sub)]
    pub(crate) system: SystemStore,

    /// Responsibilities & Stored Data: Signals, reactive dependencies, and effect runtimes
    #[view(sub)]
    pub(crate) reactive: ReactiveStore,

    /// Responsibilities & Stored Data: Event listeners and active interaction states (hover, focus, etc.)
    #[view(sub)]
    pub(crate) events: EventStore,

    /// Responsibilities & Stored Data: Text strings and dynamic input content
    #[view(sub)]
    pub(crate) contents: ContentStore,

    /// Responsibilities & Stored Data: Primary entity lifecycle map and structural tree hierarchies
    #[view(sub)]
    pub(crate) topology: TopologyStore,

    /// Responsibilities & Stored Data: Drag-and-drop, resize, scrolling, and text selection state
    #[view(sub)]
    pub(crate) states: StateStore,

    /// Responsibilities & Stored Data: Base, current, and resolved layout measurements
    #[view(sub)]
    pub(crate) layouts: LayoutStore,

    /// Responsibilities & Stored Data: Non-layout visual properties and animation states
    #[view(sub)]
    pub(crate) renders: RenderStore,

    /// Responsibilities & Stored Data: Absolute coordinate caches across current and previous frames
    #[view(sub)]
    pub(crate) outputs: OutputStore,

    /// Responsibilities & Stored Data: Node tree synchronized with AccessKit
    #[view(sub)]
    pub(crate) acce: AccessibilityStore,

    /// Responsibilities & Stored Data: Logs, profiling traces, and snapshot data for MichiuInspector
    #[view(sub)]
    pub(crate) debug: DebugStore,
}

impl Default for Context {
    fn default() -> Self {
        Self::new()
    }
}

impl Context {
    /// Initializes the `Context`.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            topology: TopologyStore::new(),
            states: StateStore::new(),
            layouts: LayoutStore::new(),
            renders: RenderStore::new(),
            outputs: OutputStore::new(),
            contents: ContentStore::new(),
            events: EventStore::new(),
            reactive: ReactiveStore::new(),
            window: WindowStore::new(),
            system: SystemStore::new(
                SysTaskSender {
                    inner: tx,
                    waker: None,
                },
                rx.into(),
            ),
            acce: AccessibilityStore::new(),
            debug: DebugStore::new(),
        }
    }

    /// Initialize it by passing [`CapacityConfig`].
    #[inline]
    #[must_use]
    pub fn with_capacity(capacity: &CapacityConfig) -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self {
            window: WindowStore::new(),
            system: SystemStore::with_capacity(
                SysTaskSender {
                    inner: tx,
                    waker: None,
                },
                rx.into(),
                capacity,
            ),
            reactive: ReactiveStore::with_capacity(capacity),
            events: EventStore::with_capacity(capacity),
            contents: ContentStore::with_capacity(capacity),
            topology: TopologyStore::with_capacity(capacity),
            states: StateStore::with_capacity(capacity),
            layouts: LayoutStore::with_capacity(capacity),
            renders: RenderStore::with_capacity(capacity),
            outputs: OutputStore::with_capacity(capacity),
            acce: AccessibilityStore::with_capacity(capacity),
            debug: DebugStore::new(),
        }
    }

    /// Initialize it by passing [`MichiuInspector`].
    #[cfg(feature = "trace-error")]
    #[inline]
    #[must_use]
    pub fn with_inspector(inspector: &MichiuInspector) -> Self {
        let mut cx = Self::new();
        cx.set_inspector(inspector);

        #[cfg(feature = "trace-lifecycle")]
        trace_lifecycle!(None, &cx.debug, || MichiuTrace::Init {
            capacity: None,
            add: None,
        });

        cx
    }

    /// Initialize it by passing [`CapacityConfig`] and [`MichiuInspector`].
    #[cfg(feature = "trace-error")]
    #[inline]
    #[must_use]
    pub fn with_capacity_and_inspector(cap: &CapacityConfig, inspector: &MichiuInspector) -> Self {
        let mut cx = Self::with_capacity(cap);
        cx.set_inspector(inspector);

        #[cfg(feature = "trace-lifecycle")]
        trace_lifecycle!(None, &cx.debug, || MichiuTrace::Init {
            capacity: Some(Arc::new(*cap)),
            add: None,
        });

        cx
    }

    /// Initialize the accessibility features.
    #[inline]
    #[must_use]
    pub fn with_accessibility(mut self, hwnd: HWND) -> Self {
        self.acce = AccessibilityStore::init(hwnd, self.system.sys_task_sender.clone());
        self
    }

    /// Clear the status.
    #[inline]
    pub fn clear(&mut self) {
        self.topology.clear();
        self.states.clear();
        self.layouts.clear();
        self.renders.clear();
        self.outputs.clear();
        self.contents.clear();
        self.events.clear();
        self.reactive.clear();
        self.window.clear();
        self.acce.clear();
        self.system.clear();
    }

    /// 親を持たないルート要素の破棄に使用。
    #[expect(unused)]
    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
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

    #[inline]
    pub fn window_store(&self) -> &WindowStore {
        &self.window
    }
    #[inline]
    pub fn system_store(&self) -> &SystemStore {
        &self.system
    }
    #[inline]
    pub fn reactive_store(&self) -> &ReactiveStore {
        &self.reactive
    }
    #[inline]
    pub fn events_store(&self) -> &EventStore {
        &self.events
    }
    #[inline]
    pub fn contents_store(&self) -> &ContentStore {
        &self.contents
    }
    #[inline]
    pub fn topology_store(&self) -> &TopologyStore {
        &self.topology
    }
    #[inline]
    pub fn states_store(&self) -> &StateStore {
        &self.states
    }
    #[inline]
    pub fn layouts_store(&self) -> &LayoutStore {
        &self.layouts
    }
    #[inline]
    pub fn renders_store(&self) -> &RenderStore {
        &self.renders
    }
    #[inline]
    pub fn outputs_store(&self) -> &OutputStore {
        &self.outputs
    }
    #[inline]
    pub fn acce_store(&self) -> &AccessibilityStore {
        &self.acce
    }
    #[inline]
    pub fn debug_store(&self) -> &DebugStore {
        &self.debug
    }

    /// Temporarily binds the Context to the current thread-local. When the return value's guard object goes out of scope, it is automatically restored to its original context.
    #[inline]
    pub fn bind_context(&mut self) -> ContextGuard {
        bind_context(self)
    }

    #[inline]
    pub fn debug_mut(&mut self) -> &mut DebugStore {
        self.raw_context_mut().debug
    }

    #[inline]
    pub fn flush_trace(&mut self) {
        flush_trace!(self);
    }

    /// Sets the margin for visibility checks outside the window bounds (builder format).
    ///
    /// Primarily used for pre-rendering elements with [`ContentVisibility::Auto`](crate::ContentVisibility::Auto) specified.
    /// By setting a margin (Default: 200px top and bottom), the element is laid out and rendered slightly before it appears on screen, preventing flickering during scrolling.
    #[inline]
    #[must_use]
    pub fn with_visibility_margin(mut self, m: LayoutSize) -> Self {
        self.window.win_visibility_margin.0 = Some(m);
        self
    }

    /// Updates the visibility margin outside the window boundaries.
    ///
    /// For details, see [`with_visibility_margin`](Self::with_visibility_margin).
    #[inline]
    pub fn set_visibility_margin(&mut self, m: LayoutSize) {
        self.window.win_visibility_margin.0 = Some(m);
    }

    /// Retrieves the parent entity of the specified entity.
    #[track_caller]
    #[inline]
    pub fn parent(&self, e: Entity) -> Option<Entity> {
        self.topology
            .topo_parents
            .find(e)
            .and_then(|f| f.map(Entity::from))
    }

    /// Get the list of handles for the child entities.
    #[inline]
    pub fn children_list(&self, e: Entity) -> impl Iterator<Item = Entity> + '_ {
        let list = self.topology.topo_children.find(e);
        list.into_iter().flatten().copied()
    }

    #[inline]
    pub fn active_entities(&self) -> &TopoActiveEntitiesVec {
        &self.topology.topo_active_entities
    }
    #[inline]
    pub fn layout_dirty_entities(&self) -> &LayoutDirtyEntitiesVec {
        &self.layouts.lay_dirty_entities
    }
    #[inline]
    pub fn render_dirty_entities(&self) -> &RenderDirtyEntitiesVec {
        &self.renders.rnd_dirty_entities
    }

    /// Retrieves the total number of active entities on the screen.
    #[inline]
    pub fn active_entities_len(&self) -> usize {
        self.topology.topo_active_entities.len()
    }
    #[inline]
    pub fn layout_dirty_entities_len(&self) -> usize {
        self.layouts.lay_dirty_entities.len()
    }
    #[inline]
    pub fn render_dirty_entities_len(&self) -> usize {
        self.renders.rnd_dirty_entities.len()
    }

    /// Get the [`BasicLayout`] currently set for the specified entity.
    #[inline]
    #[must_use]
    pub fn try_basic_layout(&self, e: Entity) -> Option<&BasicLayout> {
        self.layouts.lay_basic.find(e)
    }

    /// Get the [`BasicLayout`] currently set for the specified entity.
    #[inline]
    #[must_use]
    pub fn basic_layout(&self, e: Entity) -> &BasicLayout {
        self.layouts
            .lay_basic
            .find(e)
            .unwrap_or_trace(Some(e), &self.debug, || MichiuUiError::ComponentNotFound {
                e,
                component: "LayoutBasicSecondary",
            })
    }

    /// Get the [`FlexLayout`] currently set for the specified entity.
    #[inline]
    #[must_use]
    pub fn try_flex_layout(&self, e: Entity) -> Option<&FlexLayout> {
        self.layouts.lay_flex.find(e)
    }

    /// Get the [`FlexLayout`] currently set for the specified entity.
    #[inline]
    #[must_use]
    pub fn flex_layout(&self, e: Entity) -> &FlexLayout {
        self.layouts
            .lay_flex
            .find(e)
            .unwrap_or_trace(Some(e), &self.debug, || MichiuUiError::ComponentNotFound {
                e,
                component: "LayoutFlexSecondary",
            })
    }

    /// Get the [`VisualProperty`] currently set for the specified entity.
    #[inline]
    #[must_use]
    pub fn try_visual_property(&self, e: Entity) -> Option<&VisualProperty> {
        self.renders.rnd_visual.find(e)
    }

    /// Get the [`VisualProperty`] currently set for the specified entity.
    #[inline]
    #[must_use]
    pub fn visual_property(&self, e: Entity) -> &VisualProperty {
        self.renders
            .rnd_visual
            .find(e)
            .unwrap_or_trace(Some(e), &self.debug, || MichiuUiError::ComponentNotFound {
                e,
                component: "RenderVisualSecondary",
            })
    }

    /// Sets whether the window has been resized.
    #[inline]
    pub fn set_window_resized(&mut self, resized: bool) {
        self.window.win_is_resized.0 = resized;
    }

    /// Determines whether the specified entity is currently being hovered over.
    #[track_caller]
    #[inline]
    pub fn is_hovered(&self, e: Entity) -> bool {
        self.topology
            .topo_active_masks
            .at(e)
            .has(ComponentMask::STATE_HOVERED)
    }

    /// Determine if the specified entity currently has focus.
    #[track_caller]
    #[inline]
    pub fn is_focused(&self, e: Entity) -> bool {
        self.topology
            .topo_active_masks
            .at(e)
            .has(ComponentMask::STATE_FOCUSED)
    }

    /// Determine if the specified entity is currently pressed.
    #[track_caller]
    #[inline]
    pub fn is_pressed(&self, e: Entity) -> bool {
        self.topology
            .topo_active_masks
            .at(e)
            .has(ComponentMask::STATE_PRESSED)
    }

    /// Determine if the specified entity is currently disabled.
    #[track_caller]
    #[inline]
    pub fn is_disabled(&self, e: Entity) -> bool {
        self.topology
            .topo_active_masks
            .at(e)
            .has(ComponentMask::STATE_DISABLED)
    }

    /// Determine if the specified entity is currently actived.
    #[track_caller]
    #[inline]
    pub fn is_actived(&self, e: Entity) -> bool {
        self.topology
            .topo_active_masks
            .at(e)
            .has(ComponentMask::STATE_ACTIVED)
    }

    /// Determine if the specified entity is currently selected.
    #[track_caller]
    #[inline]
    pub fn is_selected(&self, e: Entity) -> bool {
        self.topology
            .topo_active_masks
            .at(e)
            .has(ComponentMask::STATE_SELECTED)
    }

    /// Determine if the specified entity is currently dragged.
    #[track_caller]
    #[inline]
    pub fn is_dragged(&self, e: Entity) -> bool {
        self.topology
            .topo_active_masks
            .at(e)
            .has(ComponentMask::STATE_DRAGGED)
    }

    /// Determine if there is a redraw request (for entities marked as dirty).
    #[inline]
    pub fn has_dirty(&self) -> bool {
        !self.renders.rnd_dirty_entities.is_empty()
            || !self.layouts.lay_dirty_entities.is_empty()
            || self.topology.topo_is_structure_dirty.0
    }

    #[inline]
    pub fn has_pending_events(&self) -> bool {
        !self.events.evt_pending_actions.is_empty()
    }

    /// Gets the entity currently executing the event handler.
    #[inline]
    pub fn try_current(&self) -> Option<Entity> {
        crate::signal::ACTIVE_ENTITY.with(std::cell::Cell::get)
    }

    /// Gets the entity currently executing the event handler.
    #[track_caller]
    #[inline]
    pub fn current(&self) -> Entity {
        self.try_current()
            .unwrap_or_trace(None, &self.debug, || MichiuUiError::NoActiveEntity)
    }

    /// Mark the specified entity as drity, causing it to redraw and re-render.
    #[inline]
    pub fn mark_dirty(&mut self, id: Entity) {
        TopologyStore::mark_dirty(
            id,
            &mut self.topology.topo_active_masks,
            &self.topology.topo_parents,
            &mut self.layouts.lay_dirty_entities,
            &mut self.layouts.lay_taffy_tree,
            &self.layouts.lay_taffy_nodes,
            &mut self.renders.rnd_dirty_entities,
            &self.debug,
        );
    }

    /// Mark the specified entity as drity, causing it to redraw.
    #[inline]
    pub fn mark_layout_dirty(&mut self, id: Entity) {
        LayoutStore::mark_layout_dirty(
            id,
            &mut self.topology.topo_active_masks,
            &self.topology.topo_parents,
            &mut self.layouts.lay_dirty_entities,
            &mut self.layouts.lay_taffy_tree,
            &self.layouts.lay_taffy_nodes,
            &self.debug,
        );
    }

    /// Mark the specified entity as drity, causing it to re-render.
    #[inline]
    pub fn mark_render_dirty(&mut self, id: Entity) {
        RenderStore::mark_render_dirty(
            id,
            &mut self.topology.topo_active_masks,
            &mut self.renders.rnd_dirty_entities,
        );
    }

    /// Clear all the dirty marks.
    #[inline]
    pub fn clear_dirty(&mut self) {
        LayoutStore::clear_layout_dirty(
            &mut self.topology.topo_active_masks,
            &mut self.layouts.lay_dirty_entities,
        );
        RenderStore::clear_render_dirty(
            &mut self.topology.topo_active_masks,
            &mut self.renders.rnd_dirty_entities,
        );
    }

    /// Clear all the layout dirty marks.
    #[inline]
    pub fn clear_layout_dirty(&mut self) {
        LayoutStore::clear_layout_dirty(
            &mut self.topology.topo_active_masks,
            &mut self.layouts.lay_dirty_entities,
        );
    }

    /// Clear all the render dirty marks.
    #[inline]
    pub fn clear_render_dirty(&mut self) {
        RenderStore::clear_render_dirty(
            &mut self.topology.topo_active_masks,
            &mut self.renders.rnd_dirty_entities,
        );
    }

    #[inline]
    pub fn mark_sort_dirty(&mut self) {
        self.run(TopologyStore::mark_sort_dirty);
    }
    #[inline]
    pub fn mark_structure_dirty(&mut self) {
        self.run(TopologyStore::mark_structure_dirty);
    }
    #[inline]
    pub fn clear_sort_dirty(&mut self) {
        self.run(TopologyStore::clear_sort_dirty);
    }
    #[inline]
    pub fn clear_structure_dirty(&mut self) {
        self.run(TopologyStore::clear_structure_dirty);
    }
    #[inline]
    pub fn sort_dirty(&mut self) -> bool {
        self.run(TopologyStore::sort_dirty)
    }
    #[inline]
    pub fn structure_dirty(&mut self) -> bool {
        self.run(TopologyStore::structure_dirty)
    }

    #[inline]
    pub fn contains_entities(&self, e: Entity) -> bool {
        self.topology.topo_entities.contains_key(e)
    }

    /// Get the absolute coordinates of the specified entity on the screen.
    #[inline]
    pub fn rect(&self, e: Entity) -> LayoutRect {
        self.outputs.out_rects.find_or_default(e, &self.debug)
    }

    /// Get the absolute coordinates of the specified entity on the screen.
    #[inline]
    pub fn try_rect(&self, e: Entity) -> Option<LayoutRect> {
        self.outputs.out_rects.find(e).copied()
    }

    #[inline]
    pub fn prev_rect(&self, e: Entity) -> LayoutRect {
        self.outputs.out_prev_rects.find_or_default(e, &self.debug)
    }

    #[inline]
    pub fn try_prev_rect(&self, e: Entity) -> Option<LayoutRect> {
        self.outputs.out_prev_rects.find(e).copied()
    }

    /// Get the on-screen clipping boundary of the specified entity.
    #[inline]
    pub fn clip_rect(&self, e: Entity) -> LayoutRect {
        self.outputs.out_clip_rects.find_or_default(e, &self.debug)
    }

    /// Get the on-screen clipping boundary of the specified entity.
    #[inline]
    pub fn try_clip_rect(&self, e: Entity) -> Option<LayoutRect> {
        self.outputs.out_clip_rects.find(e).copied()
    }

    /// Get the on-screen clipping boundary of the specified entity.
    #[inline]
    pub fn prev_clip_rect(&self, e: Entity) -> LayoutRect {
        self.outputs.out_clip_rects.find_or_default(e, &self.debug)
    }

    /// Get the on-screen clipping boundary of the specified entity.
    #[inline]
    pub fn try_prev_clip_rect(&self, e: Entity) -> Option<LayoutRect> {
        self.outputs.out_prev_clip_rects.find(e).copied()
    }

    #[inline]
    pub fn target_backdrop(&self) -> Backdrop {
        let root =
            self.topology
                .topo_active_entities
                .first()
                .unwrap_or_trace(None, &self.debug, || MichiuUiError::RootEntityNotFound);
        let visual_prop =
            self.renders
                .rnd_visual
                .find(*root)
                .unwrap_or_trace(Some(*root), &self.debug, || {
                    MichiuUiError::ComponentNotFound {
                        e: *root,
                        component: "rnd_visual",
                    }
                });
        visual_prop.backdrop
    }

    #[inline]
    pub fn try_target_backdrop(&self) -> Option<Backdrop> {
        let root_id = self.topology.topo_active_entities.first()?;
        let visual_prop = self.renders.rnd_visual.find(*root_id)?;
        Some(visual_prop.backdrop)
    }

    #[inline]
    pub fn external_textures(&self) -> Vec<(Entity, Arc<dyn ExternalTexture + 'static>)> {
        self.contents
            .cont_external_textures
            .iter()
            .map(|(entity, texture)| (entity, texture.clone()))
            .collect()
    }

    #[inline]
    pub fn set_external_textures(
        &mut self,
        e: Entity,
        static_tex: Arc<dyn ExternalTexture + 'static>,
    ) {
        self.contents.cont_external_textures.insert(e, static_tex);
        self.topology
            .topo_active_masks
            .at_mut(e)
            .set(ComponentMask::COMP_EXTERNAL_TEXTURE_CONTENT);
        self.renders.rnd_active_external_visual.remove(&e);
    }

    #[inline]
    pub fn unset_external_textures(&mut self, e: Entity) {
        self.topology
            .topo_active_masks
            .at_mut(e)
            .unset(ComponentMask::COMP_EXTERNAL_TEXTURE_CONTENT);
        self.renders.rnd_active_external_visual.insert(e);
        self.contents.cont_external_textures.remove(e);
    }

    #[inline]
    pub fn has_external_visual(&self, e: Entity) -> bool {
        self.topology
            .topo_active_masks
            .find(e)
            .is_some_and(ComponentMask::has_external_visual_content)
    }

    #[inline]
    pub fn external_visual(&self, e: Entity) -> Option<Arc<dyn ExternalVisual>> {
        self.contents.cont_external_visual.find(e).cloned()
    }

    #[inline]
    pub fn external_visual_despawned_queue(&self) -> Vec<Entity> {
        self.topology.topo_despawned_queue.iter().copied().collect()
    }

    #[inline]
    pub fn external_visual_entries(&self) -> Vec<(Entity, Arc<dyn ExternalVisual + 'static>)> {
        self.contents
            .cont_external_visual
            .iter()
            .map(|(id, v)| (id, Arc::clone(v)))
            .collect()
    }

    /// Whether any part of the `Entity`'s visible area overlaps with the window area (i.e., whether it is visible).
    #[inline]
    pub fn intersects_window_with_margin(&self, id: Entity, margin: LayoutSize) -> bool {
        OutputStore::intersects_window(
            id,
            self.window.win_last_size,
            Some(margin).into(),
            &self.outputs.out_rects,
        )
    }

    /// Whether any part of the `Entity`'s visible area overlaps with the window area (i.e., whether it is visible).
    #[inline]
    pub fn intersects_window(&self, id: Entity) -> bool {
        OutputStore::intersects_window(
            id,
            self.window.win_last_size,
            None.into(),
            &self.outputs.out_rects,
        )
    }

    /// Whether the visible area of the specified `Entity` (`target`) overlaps with the window area, even partially.
    #[inline]
    pub fn intersects_rect_with_margin(
        &self,
        id: Entity,
        target: Entity,
        margin: LayoutSize,
    ) -> bool {
        OutputStore::intersects_rect(id, target, Some(margin).into(), &self.outputs.out_rects)
    }

    /// Whether the visible area of the specified `Entity` (`target`) overlaps with the window area, even partially.
    #[inline]
    pub fn intersects_rect(&self, id: Entity, target: Entity) -> bool {
        OutputStore::intersects_rect(id, target, None.into(), &self.outputs.out_rects)
    }

    /// Gets the selected text within the currently focused entity.
    #[inline]
    pub fn get_selected_text(&self) -> Option<String> {
        TextEditStore::get_selected_text(
            &self.events.evt_interaction_states,
            &self.contents.cont_text_contents,
            &self.renders.rnd_visual,
            &self.states.edit.edit_selections,
        )
        .map(std::convert::Into::into)
    }

    /// Get current scroll position
    #[inline]
    #[must_use]
    pub fn scroll_offset(&self, e: Entity) -> Option<LayoutPoint> {
        self.states.scroll.sc_offsets.find(e).copied()
    }

    /// Moves relative to the current scroll position.
    #[inline]
    pub fn scroll_by(&mut self, e: Entity, dx: f32, dy: f32) -> bool {
        ScrollStore::scroll_by(
            e,
            dx,
            dy,
            self.window.win_last_size,
            &mut self.topology.topo_active_masks,
            &self.topology.topo_parents,
            &mut self.layouts.lay_dirty_entities,
            &mut self.layouts.lay_taffy_tree,
            &mut self.layouts.scrollbar.bar_styles,
            &self.layouts.lay_taffy_nodes,
            &self.layouts.lay_resolved_basic,
            &mut self.states.scroll.sc_offsets,
            &self.outputs.out_rects,
            &self.states.scroll.sc_sizes,
            &self.debug,
        )
    }

    /// Get the cut text
    #[inline]
    pub fn cut_text(&self) -> Option<Cow<'_, str>> {
        self.contents.cont_cut_text.0.clone().map(|f| f.0)
    }

    /// Generates signals directly from the `Context`.
    #[inline]
    pub fn create_signal<T: Send + 'static>(
        &mut self,
        initial_value: T,
    ) -> (ReadSignal<T>, WriteSignal<T>) {
        ReactiveStore::create_signal(
            initial_value,
            &mut self.reactive.react_signals,
            &mut self.reactive.react_subscribers,
        )
    }

    /// Generates read signal directly from the `Context`.
    #[inline]
    pub fn create_r_signal<T: Send + 'static>(&mut self, initial_value: T) -> ReadSignal<T> {
        let (read, _) = self.create_signal(initial_value);
        read
    }

    /// Generates write signal directly from the `Context`.
    #[inline]
    pub fn create_w_signal<T: Send + 'static>(&mut self, initial_value: T) -> WriteSignal<T> {
        let (_, write) = self.create_signal(initial_value);
        write
    }

    /// Provides a signal context to the specified entity, or to the root entity if None is specified.
    #[inline]
    pub fn provide<T: Send + 'static>(&mut self, e: Option<Entity>, read_signal: ReadSignal<T>) {
        ReactiveStore::provide::<T>(
            e,
            read_signal,
            &mut self.reactive.react_providers,
            &self.topology.topo_entities,
            &self.topology.topo_parents,
            &self.topology.topo_flat_dfs_sequence,
        );
    }

    /// From the current thread-local `Context`,
    /// we obtain a [`WriteSignal`] and [`ReadSignal`] for a signal of type `T`, automatically resolving it by traversing the parent tree.
    #[track_caller]
    #[inline]
    pub fn use_provided<T: Send + 'static>(&mut self) -> (ReadSignal<T>, WriteSignal<T>) {
        let r = self.use_r_provided::<T>();
        let w = self.use_w_provided::<T>();
        (r, w)
    }

    /// From the current thread-local `Context`,
    /// we obtain a [`WriteSignal`] and [`ReadSignal`] for a signal of type `T`, automatically resolving it by traversing the parent tree.
    #[track_caller]
    #[inline]
    pub fn try_use_provided<T: Send + 'static>(
        &mut self,
    ) -> Option<(ReadSignal<T>, WriteSignal<T>)> {
        let r = self.try_use_r_provided::<T>();
        let w = self.try_use_w_provided::<T>();
        r.zip(w)
    }

    /// From the current thread-local `Context`,
    /// we obtain a [`WriteSignal`] for a signal of type `T`, automatically resolving it by traversing the parent tree.
    #[track_caller]
    #[inline]
    pub fn use_w_provided<T: Send + 'static>(&mut self) -> WriteSignal<T> {
        let entity = ReactiveStore::resolve_entity_effect(&self.reactive.react_effect_to_entity)
            .unwrap_or_trace(None, &self.debug, || MichiuUiError::ScopeViolation {
                caller: "use_w_provided",
            });

        ReactiveStore::use_w_provided_from::<T>(
            entity,
            &self.reactive.react_providers,
            &self.topology.topo_parents,
        )
        .unwrap_or_trace(Some(entity), &self.debug, || {
            MichiuUiError::EntityNotFound { e: entity }
        })
    }

    /// From the current thread-local `Context`,
    /// we obtain a [`WriteSignal`] for a signal of type `T`, automatically resolving it by traversing the parent tree.
    #[track_caller]
    #[inline]
    pub fn try_use_w_provided<T: Send + 'static>(&mut self) -> Option<WriteSignal<T>> {
        let entity = ReactiveStore::resolve_entity_effect(&self.reactive.react_effect_to_entity)?;
        ReactiveStore::use_w_provided_from::<T>(
            entity,
            &self.reactive.react_providers,
            &self.topology.topo_parents,
        )
    }

    /// Identify the target entity from the current thread-local `Context`
    /// and resolve the [`ReadSignal`] of type `T` by traversing the parent tree.
    #[track_caller]
    #[inline]
    pub fn use_r_provided<T: 'static>(&mut self) -> ReadSignal<T> {
        let entity = ReactiveStore::resolve_entity_effect(&self.reactive.react_effect_to_entity)
            .unwrap_or_trace(None, &self.debug, || MichiuUiError::ScopeViolation {
                caller: "use_r_provided",
            });

        ReactiveStore::use_r_provided_from::<T>(
            entity,
            &self.reactive.react_providers,
            &self.topology.topo_parents,
        )
        .unwrap_or_trace(Some(entity), &self.debug, || {
            MichiuUiError::EntityNotFound { e: entity }
        })
    }

    /// Identify the target entity from the current thread-local `Context`
    /// and resolve the [`ReadSignal`] of type `T` by traversing the parent tree.
    #[inline]
    pub fn try_use_r_provided<T: 'static>(&self) -> Option<ReadSignal<T>> {
        let entity = ReactiveStore::resolve_entity_effect(&self.reactive.react_effect_to_entity)?;
        ReactiveStore::use_r_provided_from::<T>(
            entity,
            &self.reactive.react_providers,
            &self.topology.topo_parents,
        )
    }

    /// It is added as `EffectCategory::Custom(None)`. Unlike other `EffectCategory` types, Custom(None) allows duplicates.
    #[inline]
    pub fn create_effect_with<T: 'static, M>(
        &mut self,
        e: Entity,
        prop: impl IntoEffectProp<T, M>,
        f: impl FnMut(&mut Context, T) + 'static,
    ) {
        self.bind_prop_with(e, prop, EffectCategory::Custom(None), f);
    }

    /// It is added as `EffectCategory::Custom(None)`. Unlike other `EffectCategory` types, Custom(None) allows duplicates.
    #[inline]
    pub fn create_effect<T: 'static, M>(
        &mut self,
        e: Entity,
        prop: impl IntoEffectProp<T, M>,
        mut f: impl FnMut(T) + 'static,
    ) {
        self.bind_prop_with(e, prop, EffectCategory::Custom(None), move |_cx, val| {
            f(val);
        });
    }

    /// It is added as `EffectCategory::Custom(Some(key))`. Discard the old effect only if the key is the same.
    #[inline]
    pub fn create_effect_keyed_with<T: 'static, M>(
        &mut self,
        key: u64,
        e: Entity,
        prop: impl IntoEffectProp<T, M>,
        f: impl FnMut(&mut Context, T) + 'static,
    ) {
        self.bind_prop_with(e, prop, EffectCategory::Custom(Some(key)), f);
    }

    /// It is added as `EffectCategory::Custom(Some(key))`. Discard the old effect only if the key is the same.
    #[inline]
    pub fn create_effect_keyed<T: 'static, M>(
        &mut self,
        key: u64,
        e: Entity,
        prop: impl IntoEffectProp<T, M>,
        mut f: impl FnMut(T) + 'static,
    ) {
        self.bind_prop_with(e, prop, EffectCategory::Custom(Some(key)), move |_cx, v| {
            f(v);
        });
    }

    /// This entity will be tagged `T`.
    ///
    /// Multiple tags can be attached to the same entity.
    ///
    /// You can also use `A11yInferenceTag` for accessibility.
    #[inline]
    pub fn tag<T: 'static>(&mut self, e: Entity) {
        TopologyStore::tag::<T>(e, &mut self.topology.topo_tag_registry);
    }

    /// Configure the user-defined inference tags used when building the accessibility tree.
    ///
    /// `A11yInferenceTag` overrides only the default inferences.
    /// It does not override the [`Entity::a11y`] roles.
    #[inline]
    pub fn tag_a11y<T: A11yInferenceTag + 'static>(&mut self, e: Entity) {
        TopologyStore::tag_a11y::<T>(e, &mut self.topology.topo_tag_registry);
    }

    /// Get the first entity with the tag `T` found.
    #[inline]
    #[must_use]
    pub fn try_query_first<T: 'static>(&self) -> Option<Entity> {
        TopologyStore::try_query_first::<T>(&self.topology.topo_tag_registry)
    }

    /// Get the first entity with the tag `T` found.
    #[track_caller]
    #[inline]
    #[must_use]
    pub fn query_first<T: 'static>(&self) -> Entity {
        TopologyStore::query_first::<T>(&self.topology.topo_tag_registry, &self.debug)
    }

    /// Get all entities with the tag `T`.
    #[inline]
    pub fn query_all<T: 'static>(&self) -> impl Iterator<Item = Entity> + '_ {
        TopologyStore::query_all::<T>(&self.topology.topo_tag_registry)
    }

    /// Retrieve the first entity of type `T` found among the descendants.
    #[inline]
    #[must_use]
    pub fn try_query_descendant<T: 'static>(&self, parent: Entity) -> Option<Entity> {
        TopologyStore::try_query_descendant::<T>(
            parent,
            &self.topology.topo_tag_registry,
            &self.topology.topo_flat_dfs_sequence,
        )
    }

    /// Retrieve the first entity of type `T` found among the descendants.
    #[track_caller]
    #[inline]
    #[must_use]
    pub fn query_descendant<T: 'static>(&self, parent: Entity) -> Entity {
        TopologyStore::query_descendant::<T>(
            parent,
            &self.topology.topo_tag_registry,
            &self.topology.topo_flat_dfs_sequence,
            &self.debug,
        )
    }

    /// Search for an entity of type `T` among its descendants.
    #[inline]
    pub fn query_descendants<T: 'static>(
        &self,
        parent: Entity,
    ) -> impl Iterator<Item = Entity> + '_ {
        TopologyStore::query_descendants::<T>(
            parent,
            &self.topology.topo_tag_registry,
            &self.topology.topo_flat_dfs_sequence,
        )
    }

    /// Resolve [`CursorIcon`] by traversing the parent tree from the currently hovered entity.
    #[inline]
    pub fn resolve_cursor(&self, hovered: Entity) -> CursorIcon {
        RenderStore::resolve_cursor(
            hovered,
            &self.events.evt_interaction_states,
            &self.topology.topo_parents,
            &self.renders.rnd_visual,
            &self.renders.rnd_base_visual,
        )
    }

    /// Whether there is currently an active transition.
    #[inline]
    pub fn has_transitions(&self) -> bool {
        RenderStore::has_transitions(&self.renders.rnd_active_transitions)
    }

    /// Whether there is currently an active animation.
    #[inline]
    pub fn has_animations(&self) -> bool {
        RenderStore::has_animations(&self.renders.rnd_active_animations)
    }

    /// Checks whether the active caret is blinking.
    #[inline]
    pub fn has_blinking_caret(&self) -> bool {
        RenderStore::has_blinking_caret(
            &self.events.evt_interaction_states,
            &self.contents.cont_input_contents,
        )
    }

    /// Get the blinking status of the caret.
    #[inline]
    pub fn last_caret_state(&self, e: Entity) -> Option<CaretBlinkState> {
        ContentStore::last_caret_state(e, &self.contents.cont_input_contents)
    }

    /// Get the current blinking status of the caret.
    #[inline]
    pub fn current_caret_state(&self, e: Entity) -> Option<CaretBlinkState> {
        ContentStore::current_caret_state(e, &self.contents.cont_input_contents)
    }

    /// Clear the blinking state of the caret.
    #[inline]
    pub fn clear_caret_state(&mut self, e: Entity) {
        ContentStore::clear_caret_state(e, &mut self.contents.cont_input_contents);
    }

    /// Synchronizes the blinking state of the caret.
    ///
    /// Returns `true` if the state has been updated (i.e., if the blinking state has changed).
    #[inline]
    pub fn sync_caret_state(&mut self) -> bool {
        ContentStore::sync_caret_state(
            &self.events.evt_interaction_states,
            &mut self.contents.cont_input_contents,
        )
    }

    /// Whether there is currently an active transient scrollbar.
    #[inline]
    pub fn has_active_transient_scrollbar(&self) -> bool {
        RenderStore::has_active_transient_scrollbar(&self.layouts.scrollbar.bar_styles)
    }

    /// Determine if there are active transitions or animations.
    #[inline]
    pub fn has_active_frame(&self) -> bool {
        RenderStore::has_active_frame(
            &self.events.evt_interaction_states,
            &self.events.evt_current_pointer_position,
            &self.contents.cont_input_contents,
            &self.layouts.scrollbar.bar_styles,
            &self.renders.rnd_visual,
            &self.renders.rnd_active_transitions,
            &self.renders.rnd_active_animations,
            &self.outputs.out_clip_rects,
            &self.debug,
        )
    }

    /// Called before each frame is drawn, it advances all active transitions and animations by 1 tick.
    pub fn tick_system_frame(&mut self, tick: &TickType) {
        Pipeline::tick_system_frame(self, tick);
    }

    /// Get a thread-safe sender that can clone and send tasks.
    #[inline]
    pub fn task_sender(&self) -> SysTaskSender {
        self.system.sys_task_sender.clone()
    }

    /// After the window is created, register a callback for waking up.
    #[inline]
    pub fn set_waker<F>(&mut self, f: F)
    where
        F: Fn() + Send + Sync + 'static,
    {
        self.system.sys_task_sender.waker = Some(Arc::new(f));
    }

    /// This function is called at the start of each frame in the main thread,
    /// or at the beginning of an event handler,
    /// and executes tasks and other processes received from other threads in a batch.
    #[inline]
    pub fn process_main_thread_tasks(&mut self) {
        let _context_guard = bind_context(self);
        // キューに溜まっているクロージャをすべてメインスレッドのコンテキスト上で実行
        while let Ok(task) = self.system.sys_task_receiver.try_recv() {
            task(self);
        }
    }

    /// Get the `Entity` of the entity currently being interacted with.
    #[inline]
    pub fn interacted_entity(&self, state: InteractionState) -> Option<Entity> {
        match state {
            InteractionState::Hovered => self.events.evt_interaction_states.hovered,
            InteractionState::Focused => self.events.evt_interaction_states.focused,
            InteractionState::Pressed => self.events.evt_interaction_states.pressed,
            InteractionState::Dragged => self.events.evt_interaction_states.dragged,
        }
    }
    #[inline]
    pub fn hovered_entity(&self) -> Option<Entity> {
        self.events.evt_interaction_states.hovered
    }
    #[inline]
    pub fn pressed_entity(&self) -> Option<Entity> {
        self.events.evt_interaction_states.pressed
    }
    #[inline]
    pub fn focused_entity(&self) -> Option<Entity> {
        self.events.evt_interaction_states.focused
    }
    #[inline]
    pub fn dragged_entity(&self) -> Option<Entity> {
        self.events.evt_interaction_states.dragged
    }

    /// Programmatically click the specified entity.
    #[inline]
    pub fn trigger_entity_click(&mut self, e: Entity) {
        if !self.topology.topo_entities.contains_key(e) || self.is_disabled(e) {
            return;
        }
        handle_on_click(self, e);
    }

    /// Set the focus trigger ([`ActiveFocusTrigger`]).
    #[inline]
    pub fn auto_focus_switch_by_trigger(
        &mut self,
        e: Entity,
        trigger: ActiveFocusTrigger,
        options: FocusOptions,
    ) {
        FocusStore::auto_focus_switch_by_trigger(self, e, trigger, options);
    }

    #[inline]
    pub fn scroll_into_view(&mut self, req: FocusScrollRequest) {
        self.states.focus.focus_pending_scroll_into_view.0 = Some(req);
    }

    #[inline]
    pub fn text_engine(&self) -> &SysTextEngine {
        &self.system.sys_text_engine
    }

    #[inline]
    pub fn load_font_data(&mut self, data: Vec<u8>) {
        self.system.sys_text_engine.db_mut().load_font_data(data);
    }

    #[inline]
    #[expect(clippy::missing_errors_doc)]
    pub fn load_font_file<P>(&mut self, path: P) -> std::result::Result<(), std::io::Error>
    where
        P: AsRef<std::path::Path>,
    {
        self.system.sys_text_engine.db_mut().load_font_file(path)
    }

    #[inline]
    pub fn load_fonts_dir<P>(&mut self, path: P)
    where
        P: AsRef<std::path::Path>,
    {
        self.system.sys_text_engine.db_mut().load_fonts_dir(path);
    }

    #[inline]
    pub fn set_sans_serif_family<S>(&mut self, family: S)
    where
        S: Into<String>,
    {
        self.system
            .sys_text_engine
            .db_mut()
            .set_sans_serif_family(family);
    }

    #[inline]
    pub fn set_serif_family<S>(&mut self, family: S)
    where
        S: Into<String>,
    {
        self.system
            .sys_text_engine
            .db_mut()
            .set_serif_family(family);
    }

    #[inline]
    pub fn set_monospace_family<S>(&mut self, family: S)
    where
        S: Into<String>,
    {
        self.system
            .sys_text_engine
            .db_mut()
            .set_monospace_family(family);
    }

    #[inline]
    pub fn set_cursive_family<S>(&mut self, family: S)
    where
        S: Into<String>,
    {
        self.system
            .sys_text_engine
            .db_mut()
            .set_cursive_family(family);
    }

    #[inline]
    pub fn set_fantasy_family<S>(&mut self, family: S)
    where
        S: Into<String>,
    {
        self.system
            .sys_text_engine
            .db_mut()
            .set_fantasy_family(family);
    }

    /// Sets the pseudo-class ([`StateFlag`]).
    #[inline]
    pub fn set_states(&mut self, e: Entity, flag: &StateFlag, actived: bool) {
        Pipeline::set_states(self, e, flag, actived);
    }

    /// Sets the interaction state ([`InteractionState`]).
    #[inline]
    pub fn interaction_states(&mut self, e: Entity, interaction: InteractionState) {
        match interaction {
            InteractionState::Hovered => self.events.evt_interaction_states.hovered = Some(e),
            InteractionState::Focused => self.events.evt_interaction_states.focused = Some(e),
            InteractionState::Pressed => self.events.evt_interaction_states.pressed = Some(e),
            InteractionState::Dragged => self.events.evt_interaction_states.dragged = Some(e),
        }
    }

    /// Call it in the corresponding event and add the user action to the queue ([`EventAction`]).
    #[inline]
    pub fn inject_action(&mut self, action: EventAction) {
        Pipeline::inject_action(self, action);
    }

    /// Called at the start of a frame to execute the user action registered in the queue.
    #[inline]
    pub fn process_events(&mut self) {
        Pipeline::process_events(self);
    }

    /// Moves the keyboard focus to the next entity.
    #[inline]
    pub fn cycle_keyboard_focus(&mut self, reverse: bool) {
        EventStore::cycle_keyboard_focus_internal(self, reverse);
    }

    /// Whether the window is currently being resized
    #[inline]
    pub fn window_is_resized(&self) -> bool {
        self.window.win_is_resized.0
    }

    /// Retrieves the final window size.
    #[inline]
    pub fn window_last_size(&self) -> Option<LayoutSize> {
        self.window.win_last_size.0
    }

    /// Resolves and returns the `Entity` of the top-level root entity within the window.
    #[inline]
    pub fn try_find_root(&self) -> Option<Entity> {
        TopologyStore::find_root(
            &self.topology.topo_entities,
            &self.topology.topo_parents,
            &self.topology.topo_flat_dfs_sequence,
        )
    }

    /// Resolves and returns the `Entity` of the top-level root entity within the window.
    #[inline]
    pub fn find_root(&self) -> Entity {
        TopologyStore::find_root(
            &self.topology.topo_entities,
            &self.topology.topo_parents,
            &self.topology.topo_flat_dfs_sequence,
        )
        .unwrap_or_trace(None, &self.debug, || MichiuUiError::RootEntityNotFound)
    }

    /// Retrieves the coordinates of the current pointer.
    #[inline]
    pub fn pointer_position(&self) -> Option<LayoutPoint> {
        self.events.evt_current_pointer_position.0
    }

    /// Retrieves the first valid entity found at the specified coordinates.
    #[inline]
    pub fn hit_test(&mut self, point: LayoutPoint) -> Option<Entity> {
        TopologyStore::hit_test(
            point,
            self.window.win_last_size,
            &self.events.evt_interaction_states,
            &self.topology.topo_entities,
            &mut self.topology.topo_active_masks,
            &mut self.topology.topo_effective_z_indices,
            &mut self.topology.topo_sorted_entities,
            &mut self.topology.topo_sort_cache,
            &mut self.topology.topo_is_sort_dirty,
            &self.topology.topo_parents,
            &self.topology.topo_flat_dfs_sequence,
            &self.layouts.lay_basic,
            &self.renders.rnd_visual,
            &self.renders.rnd_base_visual,
            &mut self.outputs.out_clip_rects,
            &self.outputs.out_rects,
            &self.debug,
        )
    }

    /// Perform layout calculations and synchronization.
    #[inline]
    pub fn sync_layout(&mut self, root: Entity, window_size: LayoutSize) {
        Pipeline::sync_layout(self, root, window_size);
        Pipeline::resolve_scroll(self, root, window_size);
    }

    #[inline]
    pub fn collect_render_data(&mut self, view: &mut RendererView) {
        Pipeline::collect_render_data(self, view);
    }

    #[inline]
    pub fn build_quad_instance_for_entity(
        &mut self,
        e: Entity,
        instance: &QuadInstance,
    ) -> QuadInstance {
        Pipeline::build_quad_instance_for_entity(self, e, instance)
    }

    #[inline]
    pub fn is_entity_interactive(&self, e: Entity) -> bool {
        let is_focused = self.interacted_entity(InteractionState::Focused) == Some(e);
        let is_pressed = self.interacted_entity(InteractionState::Pressed) == Some(e);
        is_focused || is_pressed
    }

    #[inline]
    pub fn has_active_transform(&self, e: Entity) -> bool {
        self.renders
            .rnd_active_transitions
            .find(e)
            .is_some_and(|list| {
                list.iter()
                    .any(|t| t.property_list == PropertyList::Transform)
            })
    }

    #[inline]
    pub fn is_entity_transitioning(&self, e: Entity) -> bool {
        self.renders
            .rnd_active_transitions
            .find(e)
            .is_some_and(|list| {
                list.iter().any(|t| {
                    t.property_list == PropertyList::Width
                        || t.property_list == PropertyList::Height
                        || t.property_list == PropertyList::Size
                        || t.property_list == PropertyList::Transform
                })
            })
            || self
                .renders
                .rnd_active_animations
                .find(e)
                .is_some_and(|list| {
                    list.iter().any(|a| {
                        a.property == PropertyList::Width
                            || a.property == PropertyList::Height
                            || a.property == PropertyList::Size
                            || a.property == PropertyList::Transform
                    })
                })
    }

    /// Update accessibility. This must be called after the layout is calculated.
    #[inline]
    pub fn update_accessibility(&mut self) {
        Pipeline::handle_accessibility(self);
    }

    /// Get the `RawContext`.
    ///
    /// This is an escape hatch. While it allows you to directly manipulate the internals of `Context`,
    /// the integrity of its lifecycle and internal data is not guaranteed.
    #[inline]
    pub fn raw_context_mut(&mut self) -> RawContext<'_> {
        RawContext {
            window: &mut self.window,
            system: &mut self.system,
            reactive: &mut self.reactive,
            events: &mut self.events,
            contents: &mut self.contents,
            topology: &mut self.topology,
            states: &mut self.states,
            layouts: &mut self.layouts,
            renders: &mut self.renders,
            outputs: &mut self.outputs,
            acce: &mut self.acce,
            debug: &mut self.debug,
        }
    }
}

pub struct RawContext<'a> {
    pub window: &'a mut WindowStore,
    pub system: &'a mut SystemStore,
    pub reactive: &'a mut ReactiveStore,
    pub events: &'a mut EventStore,
    pub contents: &'a mut ContentStore,
    pub topology: &'a mut TopologyStore,
    pub states: &'a mut StateStore,
    pub layouts: &'a mut LayoutStore,
    pub renders: &'a mut RenderStore,
    pub outputs: &'a mut OutputStore,
    pub acce: &'a mut AccessibilityStore,
    pub debug: &'a mut DebugStore,
}

#[cfg(test)]
mod tests;
