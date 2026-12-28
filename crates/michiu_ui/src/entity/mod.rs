//! # `entity`
//!
//! Builds the UI tree from lightweight [`Entity`] handles, manages hierarchy and events,
//! and applies declarative styling via [`Modifier`].
//!
//! ---
//!
//! ## Architecture
//!
//! `michiu_ui` has no fixed widget structs such as `Button` or `TextInput`.
//! Every UI node is a lightweight, copyable [`Entity`] key, and its capabilities are
//! determined entirely by which internal SoA tables hold a slot for that key:
//!
//! ```ignore
//! pub struct Entity(KeyData);
//! ```
//!
//! ### Attaching Capabilities (SoA Registration)
//! Chaining methods on an [`Entity`] does not mutate fields on a widget struct; instead,
//! each call **registers the entity key in the corresponding internal SoA table**:
//!
//! * **`.text(...)`**: Registers the entity in the Text Content SoA so it behaves as shaped text.
//! * **`.input(...)`**: Registers the entity in the Input Content SoA, turning it into an editable text field.
//! * **`.on_click(...)`**: Registers a listener in the Event SoA to make the entity interactive.
//! * **`.draggable(...)`**: Registers the entity in the DnD SoA to enable drag-and-drop.
//!
//! ### Why [`Modifier`] Is Separated from [`Entity`]
//! Rather than exposing styling methods like `.bg_color(...)` directly on [`Entity`],
//! styles are constructed independently via [`Modifier`] ([`ii()`](crate::ii)) and passed in:
//!
//! 1. **DOD Consistency**:
//!    [`Entity`] owns no layout or visual fields—it only indexes into SoA style tables.
//!    Passing external style definitions matches this data-oriented model.
//! 2. **Zero-Cost Sharing & Reusability (CoW)**:
//!    Styles can be extracted into reusable definitions (like CSS classes) and shared across
//!    multiple entities. Because [`Modifier`] wraps its inner state in an [`Arc`], cloning is
//!    allocation-free and mutations copy only when needed via **CoW (`Arc::make_mut`)**.
//!
//! ---
//!
//! ## Unified Input Model & Naming Conventions
//!
//! ### Static, Reactive, and Dependency-Injected Inputs
//! Property and style methods on both [`Entity`] and [`Modifier`] share a unified input model
//! (`IntoProp`, `IntoOptionProp`, `IntoTextProp`, `IntoEffectProp`, `IntoChildren`, `IntoMod`)
//! that accepts three forms through the **same method**:
//!
//! * **Static values**: Direct literals or structs (e.g., `.modify(ii().bg_color(Color::BLUE))`, `.disable(true)`).
//! * **Reactive values**: [`ReadSignal`] instances or zero-argument closures (`|| ...`).
//! * **Dependency injection (DI)**: Closures taking `1..=10` shared references to provided context types
//!   (e.g., `.modify(|theme: &Theme| theme.card())`, `.children(|state: &AppState| ...)`).
//!
//! ### Standardized Suffixes
//!
//! * **`_with` suffix**:
//!   Passes `&mut Context` as the first argument to callbacks (event handlers, custom effects, etc.).
//!
//! ---
//!
//! ## Basic Steps for Building a UI
//!
//! 1. Initialize a [`Context`].
//! 2. Declare the UI tree inside [`build_ui`] (must return a root [`Entity`]).
//! 3. Create base nodes with layout primitives (`div`, `h_flex`, etc.).
//! 4. Attach styles via factory arguments or `.modify(...)`.
//! 5. Attach children, text, inputs, and event handlers.
//!
//! ```ignore
//! use michiu_ui::prelude::*;
//!
//! let root = build_ui(&mut context, || {
//!     h_flex(ii().p(12.0).size(500.0).bg_color(Color::WHITE))
//!         .child(
//!             div(ii().size((40.0, 40.0)).bg_color(Color::BLUE))
//!                 .hovered(ii().bg_color(Color::RED))
//!                 .on_click(|| println!("Clicked!"))
//!         )
//!         .label("Button Text", ii().text_color(Color::BLACK))
//! });
//! ```
//!
//! ---
//!
//! ## Entity Factory Primitives
//!
//! | Function | Initial `Display` / Layout Attribute | Primary Use Case |
//! | :--- | :--- | :--- |
//! | **`div(style)`** | `Display::Block` | Standard block container |
//! | **`div_n()`** | `NO_STYLE: Option<Modifier> = None` | Lightweight container that bypasses style processing |
//! | **`flex(style)`** | `Display::Flex` | General-purpose Flexbox container |
//! | **`h_flex(style)`** | `Display::Flex` + `FlexDirection::Row` | Horizontal (row) layout container |
//! | **`v_flex(style)`** | `Display::Flex` + `FlexDirection::Column` | Vertical (column) layout container |
//! | **`hidden_box(style)`** | `Display::None` | Conditional rendering or hidden layout boundary |
//!
//! ---
//!
//! ## Styling Specifications ([`Modifier`] / `ii()`)
//!
//! Styles are applied via `.modify(...)`, which accepts static [`Modifier`] instances,
//! reactive signals/closures, and DI closures. When the same property is chained multiple times,
//! **later declarations override earlier ones (last write wins)**.
//!
//! ### 1. Pseudo-Classes (Interaction Styles)
//! Interaction-responsive styles are defined by nesting a [`Modifier`] one level deep
//! (pseudo-classes nested deeper than one level are ignored):
//!
//! * **Core Pseudo-Classes**:
//!   `.hovered(...)`, `.focused(...)`, `.focused_visible(...)` (keyboard navigation only),
//!   `.pressed(...)`, `.disabled(...)`, `.actived(...)`, `.selected(...)`, `.dragged(...)`
//! * **`_within` (Descendant-Triggered)**:
//!   Applies styles to the parent when a descendant is in the given state (e.g., `.hovered_within(...)`).
//! * **`_parent` (Parent-Triggered)**:
//!   Applies styles to a child when its parent is in the given state (e.g., `.pressed_parent(...)`
//!   to change label text color while the enclosing button is pressed).
//!
//! ### 2. Focus Control (`focusable`)
//! By default, only input entities accept focus; regular entities must opt in explicitly:
//!
//! * **Device Suffixes**:
//!   `_mouse` (mouse only), `_keyboard` (keyboard navigation only), `_both` (mouse and keyboard)
//! * **Target Suffixes**:
//!   * `_self`: Applies `.focused(...)` / `.focused_visible(...)` defined directly on the entity.
//!   * `_inherit`: **Inherits and applies the parent entity's focus styles**, useful for composite children.
//!   * `_none`: Explicitly disables focus.
//! * **Focus Steal Prevention**:
//!   * `.prevent_focus_steal(true)`: Prevents this entity from stealing focus from the active entity.
//!   * `.prevent_focus_steal_within(true)`: Prevents descendants from stealing focus.
//!
//! ### 3. Drag-and-Drop (`draggable` / `droppable`)
//! * **Behavior by `DndDragMode`**:
//!   * `Interactive`: On drop, automatically updates tree topology (SoA) to reparent/move the entity.
//!   * `Passive`: Leaves tree topology unchanged and only dispatches drag/drop events.
//! * **Placeholder Positioning**:
//!   * `.dnd_draggable_root(...)`: Spawns the drag placeholder directly under the root, tracking the cursor via absolute coordinates.
//!   * `.dnd_draggable_parent(...)`: Spawns the placeholder under a specified ancestor, tracking via absolute coordinates.
//! * **DnD Pseudo-Classes**:
//!   * `.dnd_draggable_original(...)`: Style applied to the source entity while dragged.
//!   * `.dnd_draggable_placeholder(...)`: Style applied to the floating placeholder following the pointer.
//!   * `.dnd_drag_over(...)`: Style applied to a drop target while hovered by a payload.
//!
//! ### 4. Additional Style Attributes
//! * **Resizing (`resizable`)**: Enables border-edge dragging. `.resizable_cursor(...)` overrides the pointer cursor with highest precedence.
//! * **Cursor Precedence**: `resizable_cursor` (highest) > `cursor(...)` (entity-specific) > `cursor_global(...)` (ancestor baseline).
//! * **Backdrop Materials (`backdrop`)**: Applies OS window materials such as Mica or Acrylic (requires a transparent window background).
//! * **Diagnostics (`debug...`)**: Shorthands that render colored borders or outlines to visualize layout bounds.
//! * **Style Merging**: Combines external styles via `.merge(other_style)`.
//!
//! ---
//!
//! ## Attaching Features and Events
//!
//! ### 1. Text vs. Labels
//! Although visually similar, `.text(...)` and `.label(...)` differ in SoA placement and hierarchy:
//!
//! * **`entity.text(content)`**:
//!   Registers **`entity` itself** in the Text Content SoA. It participates directly in text
//!   measurement (`measure_content`) and receives pointer events directly.
//!   *The free function `text(content)` is shorthand for `div_n().text(content)`.*
//! * **`entity.label(content, style)`**:
//!   Spawns a **new child entity** registered in the Text Content SoA and appends it to `entity`.
//!   Because the child automatically sets **`PointerEvents::None`**, it never intercepts pointer hits
//!   intended for the parent (ideal for button labels).
//!
//! ### 2. Children and Dynamic Content
//! * **Appending**: `.child(...)` and `.children(...)` accept static entities/iterators as well as
//!   reactive signals, closures, and DI callbacks.
//! * **Swapping (`set_contents`)**:
//!   Atomically replaces child hierarchies without rebuilding the parent entity, safely disposing of
//!   reactive effects owned by the removed children.
//!
//! ### 3. Input and External Surfaces
//! * **Text Input**: `.input(contents)` (the free function `input(contents)` is shorthand for `div_n().input(contents)`).
//! * **External Textures**: `.external_texture(...)`
//! * **External Visuals**: `.external_visual(...)` (hardware-composited `IDCompositionVisual2`)
//!
//! ### 4. Accessibility Semantics
//! * `.a11y(...)`: Attaches an accessibility node.
//! * `.a11y_with(|node| ...)`: Attaches a node and provides a **mutable reference (`&mut`)** for detailed setup.
//! * `.a11y_role(...)`: Sets the semantic role only.
//! * `.a11y_label(...)`: Sets both the semantic role and accessible name.
//!
//! ### 5. Tag Queries
//! * **Registration**: `.tag::<MyTag>()`, `.tag_a11y::<CustomInferenceTag>()` (for custom `A11yInferenceTag` types).
//! * **Descendant Traversal**:
//!   * `entity.query_descendant::<T>()` / `entity.try_query_descendant::<T>()`
//!   * `entity.query_descendants::<T>()` (collects all matches into a `Vec`)
//!   * `entity.for_each_descendants::<T>(|child| ...)` (iterates lazily over matches)
//!   * For global queries or arbitrary roots, use [`Context`] methods such as `cx.query_first::<T>()`.
//!
//! ### 6. Event Handlers
//! Every event provides both a standard method and a `_with` variant (receiving `|cx|`).
//! Multiple callbacks registered for the same event execute sequentially in registration order.
//!
//! | Category | Method | Dispatch Condition / Notes |
//! | :--- | :--- | :--- |
//! | **Pointer & Mouse** | `on_click`, `on_click_with` | Released over the same entity where pressed |
//! | | `on_right_click`, `on_right_click_with` | Secondary click confirmed |
//! | | `on_mouse_input`, `on_mouse_input_with` | Raw button press/release transitions |
//! | | `on_mouse_enter`, `on_mouse_enter_with` | Pointer enters entity bounds |
//! | | `on_mouse_leave`, `on_mouse_leave_with` | Pointer leaves entity bounds |
//! | | `on_cursor_moved`, `on_cursor_moved_with` | Pointer moves within entity bounds |
//! | | `on_mouse_wheel`, `on_mouse_wheel_with` | Scroll wheel rotation (stops bubbling if consumed) |
//! | | `on_drag`, `on_drag_with` | Pointer moves while holding down a button |
//! | | `on_hover`, `on_hover_with` | Sustained hover state |
//! | **Keyboard & Text** | `on_char_input`, `on_char_input_with` | Resolved Unicode character input |
//! | | `on_keyboard_input`, `on_keyboard_input_with` | Physical hardware key state changes |
//! | | `on_ime`, `on_ime_with` | IME composition events |
//! | **File Drag & Drop** | `on_file_dropped`, `on_file_dropped_with` | OS native file drop completed |
//! | | `on_file_drag_enter`, `on_file_drag_enter_with` | OS file drag enters entity bounds |
//! | | `on_file_drag_leave`, `on_file_drag_leave_with` | OS file drag leaves entity bounds |
//! | **State Transitions** | `on_focus`, `on_focus_with` | Focus gained (coupled with `focus(true)`) |
//! | | `on_blur`, `on_blur_with` | Focus lost |
//! | | `on_disable`, `on_disable_with` | Disabled state applied (coupled with `disable(true)`) |
//! | | `on_active`, `on_active_with` | Active state applied (coupled with `active(true)`) |
//! | | `on_select`, `on_select_with` | Selection state altered (coupled with `select(true)`) |
//! | **In-App DnD** | `on_dnd_drag_start`, `on_dnd_drag_start_with` | Pointer movement exceeds drag threshold |
//! | | `on_dnd_drag_interactive(_with)`, `on_dnd_drag_passive(_with)` | Active dragging (branches by `DndDragMode`) |
//! | | `on_dnd_drop_interactive(_with)`, `on_dnd_drop_passive(_with)` | Drop confirmed |
//! | **A11y** | `on_a11y_action_request`, `on_a11y_action_request_with` | Events via the Accessibility API |
//! | | `on_a11y_action`, `on_a11y_action_with` | Process only `&accesskit::Action` |
//! | | `on_a11y_action_data`, `on_a11y_action_data_with` | Process only `Action` and `ActionData` |
//! | | `on_a11y_set_value`, `on_a11y_set_value_with` | Process `Action::SetValue` and `ActionData::Value(v)` |
//! | | `on_a11y_set_num_value`, `on_a11y_set_num_value_with` | Process `Action::SetValue` and `ActionData::NumericValue(v)` |
//! | | `on_a11y_set_expand`, `on_a11y_expand_with` | Process  `Action::Expand` and `Collapse` |
//! | | `on_a11y_step`, `on_a11y_step_with` | Process  `Action::Increment` and `Decrement` |
//! | | `on_a11y_tooltip`, `on_a11y_tooltip_with` | Process  `Action::ShowTooltip` and `HideTooltip` |
//! | | `on_a11y_show_context_menu`, `on_a11y_show_context_menu_with` | Process `Action::ShowContextMenu` |
//!
//! ### 7. Custom Effects
//! Custom reactive side effects can be attached to an [`Entity`] via [`IntoEffectProp<T, M>`](crate::IntoEffectProp)
//! (accepting `ReadSignal<T>`, `ModValue<T>`, `Prop<T>`, `Option<T>`, closures, and DI callbacks):
//!
//! * **Unkeyed (`.effect`, `.effect_with`)**:
//!   Registered under `EffectCategory::Custom(None)`. Unlike other categories, multiple unkeyed
//!   effects can be attached to the same entity and all remain active concurrently.
//! * **Keyed (`.effect_keyed`, `.effect_keyed_with`)**:
//!   Registered under `EffectCategory::Custom(Some(key))`. Attaching a new effect with an existing
//!   `u64` key discards and replaces the previous effect for that key.
//! * **Callback signatures**:
//!   Standard variants pass `(entity, val)`, while `_with` variants pass `(&mut Context, entity, val)`.
//!
//! ```ignore
//! div_n()
//!     .effect(count_sig, |id, count| println!("{id:?}: {count}"))
//!     .effect_keyed_with(1, |theme: &Theme| theme.accent, |cx, id, color| {
//!         // Replaces any previously registered effect with key `1`
//!     });
//! ```
//!
//! ---
//!
//! ## Thread Safety and Execution Context
//!
//! * **[`Entity`] Methods**: Must be called on the **main thread (UI thread)** because they access SoA storage directly.
//! * **[`Modifier`]**: Pure data wrapped in a thread-safe [`Arc`], so it can be passed across threads safely.
//!   Mutations use `Arc::make_mut` to guarantee exclusive access without data races:
//!   ```ignore
//!   #[derive(Debug, Clone, Default)]
//!   pub struct Modifier {
//!       pub(crate) inner: Arc<ModInner>,
//!   }
//!   ```

pub mod handler;
pub mod input_func;

use crate::{
    A11yNodes, BasicLayout, ComponentMask, ContExternalMasks, ContExternalTextures,
    ContExternalVisuals, ContTexts, Context, DebugStore, DndDragProperties, DndDropProperties,
    EffectCategory, ExternalMask, ExternalTexture, ExternalVisual, FlexLayout, FocusScrollRequest,
    IntoChildren, IntoEffectProp, IntoOptionProp, IntoProp, IntoTextProp, LayoutBaseBasics,
    LayoutFlexes, LayoutSize, MichiuSoA, MichiuUiError, ModTarget, Modifier, ReactEffectToEntities,
    ReactEffects, ReactEntityEffects, ReactPendingEffects, ReactiveStore, ReadSignal,
    RenderBaseVisuals, RenderInteractions, ResultTraceExt, ScrollBarState, ScrollbarDisplay,
    ScrollbarStyle, ScrollbarStyles, SystemStore, TopoChildren, TopoIsSortDirty,
    TopoIsStructureDirty, TopoMasks, Val, VisualProperty, a11y::A11yInferenceTag, div_n,
};
#[cfg(feature = "trace-lifecycle")]
use crate::{ContextState, MichiuTrace, trace_lifecycle};
use accesskit::{Node, Role};
use michiu_view::{borrow_mut, borrow_ref, prelude::ViewStoreExt};
use slotmap::{KeyData, new_key_type};
use smallvec::SmallVec;
use std::{borrow::Cow, cell::Cell, rc::Rc, sync::Arc};

thread_local! {
    // 現在構築中のUIコンテキストへの生ポインタを一時的にバインドするグローバルスレッド領域
    static ACTIVE_CONTEXT: Cell<Option<*mut Context>> = const { Cell::new(None) };
}

/// Builds the UI and returns the root entity.
///
/// # Examples
///
/// ```rust
/// use michiu_ui::prelude::*;
///
/// let mut cx = Context::new();
/// let root = build_ui(&mut cx, || {
///     div(ii().bg_color(Color::GREEN))
///         .child(div_n()) // empty container
/// });
///
/// ```
pub fn build_ui(cx: &mut Context, f: impl FnOnce() -> Entity) -> Entity {
    let old = ACTIVE_CONTEXT.get();
    let current = std::ptr::from_mut::<Context>(cx);

    ACTIVE_CONTEXT.set(Some(current));
    let _guard = ContextGuard { current, old };

    // // 未定義動作を避けるためこれ以降は `cx` を直接触らない
    let marker = unsafe { (*current).start_session() };
    let result = f();
    unsafe {
        // 戻り値に含まれるハンドルをルート要素として登録
        (*current).register_root(result);
        // 親子関係に組み込まれなかった無駄な孤児を自動一掃
        (*current).end_session(marker);

        // ツリーのすべてのトポロジーおよび provide 関係が組み上がったこの瞬間に、
        // キューされて保留されていた全子孫要素のエフェクトを一括して初回評価
        (*current).run(ReactiveStore::evaluate_pending_entity_effects);
    }

    #[cfg(feature = "trace-lifecycle")]
    trace_lifecycle!(None, &cx.debug, || MichiuTrace::BuildEntity {
        old: old.map(<*mut Context>::addr),
        current: <*mut Context>::addr(current),
        root: result,
        add: None,
    });

    result
}

/// スレッドローカルから安全にContextへのアクセスを解決する内部ヘルパー
///
/// Context が無く、トレースが送信出来ないためパニックで落とす。
#[track_caller]
#[expect(clippy::panic)]
#[inline]
pub(crate) fn with_context<R>(f: impl FnOnce(&mut Context) -> R) -> R {
    let Some(ptr) = ACTIVE_CONTEXT.get() else {
        use crate::{RED_BOLD, RESET, UNDERLINE, YELLOW};
        let caller = std::panic::Location::caller();
        panic!(
            "\n=======================================================\n\
            {RED_BOLD}[Michiu UI Fatal Error: No Active Context]{RESET}\n\
            Called at: {UNDERLINE}{caller}{RESET}\n\
            \n\
            {YELLOW}Possible causes:{RESET}\n\
             - Calling UI / Reactive APIs from a background thread (must be called on the UI main thread).\n\
             - Accessing Context before it was initialized or after it was dropped.\n\
             - Calling UI methods outside of the application event loop.\n\
            ======================================================="
        );
    };
    // UIスレッドは単一かつ非同期にまたがらないため、ポインタの生存期間は保証される。
    unsafe { f(&mut *ptr) }
}

// コンテキストを復元するための一時的なガード構造体
#[allow(unused)]
pub struct ContextGuard {
    // drop 時にログを出すために自身がバインドしたポインタを保持
    current: *mut Context,
    // drop 時に復元するために過去のポインタを保持
    old: Option<*mut Context>,
}

/// 現在のスレッドローカルに `Context` を一時的にバインド。
/// 戻り値のガードオブジェクトがスコープを抜ける際、自動的に元のコンテキストに復元。
#[track_caller]
#[inline]
pub(crate) fn bind_context(cx: &mut Context) -> ContextGuard {
    let old = ACTIVE_CONTEXT.get();
    let current = std::ptr::from_mut::<Context>(cx);

    ACTIVE_CONTEXT.set(Some(current));

    // 生ポインタから直接フィールドの可変参照を取り、cx の他の部分との衝突やエイリアス規則違反を防ぐ
    #[cfg(feature = "trace-lifecycle")]
    trace_lifecycle!(None, unsafe { &(*current).debug }, || {
        MichiuTrace::Context {
            current: Some(<*mut Context>::addr(current)),
            state: ContextState::Bind,
            add: None,
        }
    });

    ContextGuard { current, old }
}

impl Drop for ContextGuard {
    #[inline]
    fn drop(&mut self) {
        #[cfg(feature = "trace-lifecycle")]
        unsafe {
            trace_lifecycle!(None, &(*self.current).debug, || MichiuTrace::Context {
                current: Some(<*mut Context>::addr(self.current)), // 解除される自身のポインタアドレス
                state: ContextState::Drop,
                add: None
            });
        }

        ACTIVE_CONTEXT.set(self.old);
    }
}

/// A type that abstracts static or dynamically changing values.
pub enum Prop<T> {
    None,
    Static(T),
    Dynamic(Box<dyn Fn() -> T + 'static>),
}
impl<T: std::fmt::Debug> std::fmt::Debug for Prop<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::None => f.write_str("None"),
            Self::Static(val) => f.debug_tuple("Static").field(val).finish(),
            Self::Dynamic(_) => f
                .debug_tuple("Dynamic")
                .field(&format_args!("dyn Fn() -> {}", std::any::type_name::<T>()))
                .finish(),
        }
    }
}

new_key_type! {
    /// A unique generation management ID that identifies each entity ([`Entity`]) within the UI.
    pub struct Entity;
}

impl From<Entity> for accesskit::NodeId {
    fn from(value: Entity) -> Self {
        Self(value.0.as_ffi())
    }
}

impl From<accesskit::NodeId> for Entity {
    #[inline]
    fn from(value: accesskit::NodeId) -> Self {
        Self(slotmap::KeyData::from_ffi(value.0))
    }
}

impl Entity {
    #[inline]
    #[must_use]
    pub fn dummy() -> Self {
        Self(KeyData::default())
    }

    /// Start building the new entities.
    ///
    /// Prefer using [`crate::div`], [`crate::div_n`], [`crate::v_flex`], [`crate::h_flex`] etc.
    /// functions for a cleaner syntax.
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        // スレッドローカルの Context から安全に要素を spawn
        with_context(|cx| cx.spawn(None))
    }

    /// Retrieves an `Entity` on the spot.
    ///
    /// If you want to manipulate the `Entity` reactively, use [`effect`](Self::effect) or [`effect_with`](Self::effect_with), among others.
    #[inline]
    #[must_use]
    pub fn tap<F>(self, f: F) -> Self
    where
        F: FnOnce(Entity),
    {
        f(self);
        self
    }

    /// Retrieves `&mut Context` and `Entity` on the spot.
    ///
    /// If you want to manipulate `Context` or `Entity` reactively, use [`effect`](Self::effect) or [`effect_with`](Self::effect_with), etc.
    #[inline]
    #[must_use]
    pub fn tap_with<F>(self, f: F) -> Self
    where
        F: FnOnce(&Context, Entity),
    {
        with_context(|cx| f(cx, self));
        self
    }

    #[inline]
    #[must_use]
    pub fn scroll_req(self) -> FocusScrollRequest {
        FocusScrollRequest::new(self)
    }

    /// Get the handle of the parent entity.
    #[inline]
    #[must_use]
    pub fn parent(self) -> Option<Entity> {
        with_context(|cx| cx.parent(self))
    }

    /// Get the list of handles for the child entities.
    #[inline]
    #[must_use]
    pub fn children_list(self) -> Vec<Entity> {
        with_context(|cx| cx.children_list(self).collect())
    }

    /// Get the `BasicLayout`.
    #[inline]
    pub fn basic_layout<F, T>(self, f: F) -> T
    where
        F: FnOnce(&BasicLayout) -> T,
    {
        with_context(|cx| f(cx.basic_layout(self)))
    }

    /// Get the `FlexLayout`.
    #[inline]
    pub fn flex_layout<F, T>(self, f: F) -> T
    where
        F: FnOnce(&FlexLayout) -> T,
    {
        with_context(|cx| f(cx.flex_layout(self)))
    }

    /// Get the `VisualProperty`.
    #[inline]
    pub fn visual_property<F, T>(self, f: F) -> T
    where
        F: FnOnce(&VisualProperty) -> T,
    {
        with_context(|cx| f(cx.visual_property(self)))
    }

    /// Get the `BasicLayout`.
    #[inline]
    #[must_use]
    pub fn try_basic_layout(self) -> Option<BasicLayout> {
        with_context(|cx| cx.try_basic_layout(self).copied())
    }

    /// Get the `FlexLayout`.
    #[must_use]
    pub fn try_flex_layout(self) -> Option<FlexLayout> {
        with_context(|cx| cx.try_flex_layout(self).copied())
    }

    /// Get the `VisualProperty`.
    #[must_use]
    pub fn try_visual_property(self) -> Option<VisualProperty> {
        with_context(|cx| cx.try_visual_property(self).cloned())
    }

    /// Provides a context (signal) of type `T`.
    ///
    /// Obtainable in this entity and all its descendant entities via `use_r_provided::<T>()`.
    #[inline]
    #[must_use]
    pub fn provide<T: Send + 'static>(self, read_signal: ReadSignal<T>) -> Self {
        with_context(|cx| {
            cx.provide::<T>(Some(self), read_signal);
        });
        self
    }

    #[must_use]
    #[inline]
    pub fn load_font_data(self, data: Vec<u8>) -> Self {
        with_context(|cx| cx.load_font_data(data));
        self
    }

    #[must_use]
    #[inline]
    pub fn load_font_file<P>(self, path: P) -> Self
    where
        P: AsRef<std::path::Path>,
    {
        with_context(|cx| {
            cx.load_font_file(path)
                .map_err(move |e| MichiuUiError::LoadFontFileFailed {
                    source: Arc::new(e),
                })
                .unwrap_or_trace(None, &borrow_ref!(cx, DebugStore));
        });
        self
    }

    #[must_use]
    #[inline]
    pub fn load_fonts_dir<P>(self, path: P) -> Self
    where
        P: AsRef<std::path::Path>,
    {
        with_context(|cx| cx.load_fonts_dir(path));
        self
    }

    /// This entity will be tagged `T`.
    ///
    /// Multiple tags can be attached to the same entity.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use michiu_ui::div_n;
    ///
    /// struct Tag;
    ///
    /// let _tag = div_n().tag::<Tag>();
    ///
    /// ```
    #[inline]
    #[must_use]
    pub fn tag<T: 'static>(self) -> Self {
        with_context(|cx| cx.tag::<T>(self));
        self
    }

    /// Configure the user-defined `A11yInferenceTag` used when building the accessibility tree.
    ///
    /// `A11yInferenceTag` overrides only the default inferences.
    /// It does not override the [`Entity::a11y`] roles.
    #[inline]
    #[must_use]
    pub fn tag_a11y<T: A11yInferenceTag + 'static>(self) -> Self {
        with_context(|cx| cx.tag_a11y::<T>(self));
        self
    }

    /// Retrieve the first entity of type `T` found among the descendants.
    #[inline]
    #[must_use]
    pub fn try_query_descendant<T: 'static>(&self) -> Option<Entity> {
        with_context(|cx| cx.try_query_descendant::<T>(*self))
    }

    /// Retrieve the first entity of type `T` found among the descendants.
    #[track_caller]
    #[inline]
    #[must_use]
    pub fn query_descendant<T: 'static>(&self) -> Entity {
        with_context(|cx| cx.query_descendant::<T>(*self))
    }

    /// Search for an entity of type `T` among its descendants.
    #[inline]
    #[must_use]
    pub fn query_descendants<T: 'static>(&self) -> Vec<Entity> {
        with_context(|cx| cx.query_descendants::<T>(*self).collect())
    }

    /// Search for an entity of type `T` among its descendants.
    #[inline]
    pub fn for_each_descendants<T: 'static>(&self, mut f: impl FnMut(Entity)) {
        with_context(|cx| {
            for id in cx.query_descendants::<T>(*self) {
                f(id);
            }
        });
    }

    /// Whether any part of visible area overlaps with the window area (i.e., whether it is visible).
    #[inline]
    #[must_use]
    pub fn intersects_window_with_margin(&self, margin: LayoutSize) -> bool {
        with_context(|cx| cx.intersects_window_with_margin(*self, margin))
    }

    /// Whether any part of visible area overlaps with the window area (i.e., whether it is visible).
    #[inline]
    #[must_use]
    pub fn intersects_window(&self) -> bool {
        with_context(|cx| cx.intersects_window(*self))
    }

    /// Whether the visible area of the specified `Entity` (`target`) overlaps with the window area, even partially.
    #[inline]
    #[must_use]
    pub fn intersects_rect_with_margin(&self, target: Entity, margin: LayoutSize) -> bool {
        with_context(|cx| cx.intersects_rect_with_margin(*self, target, margin))
    }

    /// Whether the visible area of the specified `Entity` (`target`) overlaps with the window area, even partially.
    #[inline]
    #[must_use]
    pub fn intersects_rect(&self, target: Entity) -> bool {
        with_context(|cx| cx.intersects_rect(*self, target))
    }

    /// 静的な値、または動的に変化する Prop を該当する `EffectCategory` を通じて自動バインド
    /// EffectCategory::Custom の場合は、key が `None` なら古いエフェクトは破棄しない。`Some` かつ key が同じ場合にのみ古いエフェクトを破棄する。
    fn bind_prop_with<T: 'static, M>(
        self,
        prop: impl IntoEffectProp<T, M>,
        category: EffectCategory,
        mut apply_fn: impl FnMut(&mut Context, Entity, T) + 'static,
    ) -> Self {
        with_context(|cx| {
            cx.bind_prop_with(self, prop, category, move |cx, val| {
                apply_fn(cx, self, val);
            });
        });
        self
    }

    /// Applies a [`Modifier`] style definition to this entity.
    ///
    /// Accepts any value convertible via [`IntoProp<Modifier, M>`](crate::IntoProp):
    ///
    /// * **Static**: A [`Modifier`] (e.g., `ii().bg_color(Color::BLUE)`), `&Modifier`, or `Option<Modifier>` (`None` is a no-op).
    /// * **Reactive**: A [`ReadSignal<Modifier>`](crate::ReadSignal), [`ModValue<Modifier>`](crate::ModValue), or zero-argument closure (`|| ...`).
    /// * **Dependency injection**: A closure taking shared references to provided context types (e.g., `|theme: &Theme| ...`).
    ///
    /// # Semantics
    /// * **Last-write-wins merging**: Applied properties are merged with styles already attached to the entity,
    ///   overriding conflicting properties while preserving unrelated ones.
    /// * **Fine-grained vs. whole-modifier reactivity**:
    ///   * A static [`Modifier`] containing dynamic setters (e.g., `ii().width(width_sig)`) mounts its static
    ///     properties once and binds its dynamic setters as a single style effect.
    ///   * A dynamic [`Modifier`] (from a signal, closure, or DI callback) re-evaluates the [`Modifier`]
    ///     whenever tracked dependencies change, merges its properties, and evaluates any nested dynamic setters.
    ///
    /// # Examples
    /// ```ignore
    /// // Static style (optionally containing reactive properties)
    /// div_n().modify(ii().p(12.0).bg_color(bg_signal));
    ///
    /// // Reactive closure
    /// div_n().modify(move || if active.get() { active_style.clone() } else { base_style.clone() });
    ///
    /// // Dependency injection
    /// div_n().modify(|theme: &Theme| theme.card_style());
    /// ```
    #[must_use]
    pub fn modify<M>(self, m: impl IntoProp<Modifier, M>) -> Self {
        match m.into_prop() {
            Prop::None => {}
            Prop::Static(m) => {
                with_context(|cx| {
                    // 静的なスタイルプロパティを通常通りマウント
                    // 静的チェーンはマージ（merge = true）
                    Entity::modify_internal(cx, self, &m, true);

                    // 動的なセッターが存在する場合、それらを単一のエフェクトとして登録
                    if !m.inner.dynamic_setters.is_empty() {
                        let setters = m.inner.dynamic_setters.clone();
                        cx.create_entity_effect(self, EffectCategory::Style, move |cx| {
                            // すべての動的セッターを実行
                            for setter in &setters {
                                setter(cx, self, ModTarget::Base);
                            }
                            // 状態が変化したため、最後に必ずスタイル解決
                            cx.resolve_entity_style_state(self, false);
                        });
                    }
                });
            }
            Prop::Dynamic(f) => {
                with_context(|cx| {
                    cx.create_entity_effect(self, EffectCategory::Style, move |cx| {
                        let m = f();

                        // 動的評価された最新スタイルは蓄積を避けるため置換（merge = false）
                        // 修正: 動的評価されたスタイルもマージ（true）としてマウント
                        Entity::modify_internal(cx, self, &m, true);

                        // 動的スタイルが自身の中で動的なプロバイダーを含む場合も評価
                        for setter in &m.inner.dynamic_setters {
                            setter(cx, self, ModTarget::Base);
                        }
                        cx.resolve_entity_style_state(self, false);
                    });
                });
            }
        }
        self
    }

    /// スタイルの適用
    pub(crate) fn modify_internal(cx: &mut Context, e: Entity, m: &Modifier, merge: bool) {
        let inner = &m.inner;
        let mask = inner.mask;

        // topo_active_masks にスタイル側のマスクをマージするが、
        // 動的なインタラクション状態フラグ（STYLE_INTERACTION_PROPERTY）は
        // 実行時にのみ制御されるべきなのでここでは除外する
        let property_only_mask = mask.0 & !ComponentMask::STYLE_INTERACTION_PROPERTY;

        let mut need_push_dirty = false;

        borrow_mut!(cx, TopoMasks).at_mut(e).set(property_only_mask);

        if mask.has_basic_layout()
            || mask.has(ComponentMask::STYLE_FONT_SIZE)
            || mask.has(ComponentMask::STYLE_AUTO_WRAP)
        {
            if merge && borrow_ref!(cx, LayoutBaseBasics).contains_key(e) {
                let base = borrow_mut!(cx, LayoutBaseBasics).unpack().at_mut(e);
                base.override_with(&inner.basic_layout, mask);
            } else {
                // 前回の設定蓄積をクリアして置換
                borrow_mut!(cx, LayoutBaseBasics).insert(e, inner.basic_layout);
            }
            need_push_dirty = true;
        }

        let has_visual =
            mask.has_visual_property() || inner.visual_property.border_lengths.is_some();
        if has_visual {
            if merge && borrow_ref!(cx, RenderBaseVisuals).contains_key(e) {
                // マスクがあるなら Some のはず
                let vis = borrow_mut!(cx, RenderBaseVisuals).unpack().at_mut(e);
                vis.override_with(&inner.visual_property, mask);
            } else {
                borrow_mut!(cx, RenderBaseVisuals).insert(e, inner.visual_property.clone());
            }
        }

        if mask.has_interaction_property()
            || mask.has(ComponentMask::STYLE_INTERACTION_WITHIN)
            || mask.has(ComponentMask::STYLE_INTERACTION_PARENT)
        {
            if merge && borrow_ref!(cx, RenderInteractions).contains_key(e) {
                // マスクがあるなら Some のはず
                let interaction = borrow_mut!(cx, RenderInteractions).unpack().at_mut(e);
                interaction.override_with(&inner.interaction_styles, mask);
            } else {
                borrow_mut!(cx, RenderInteractions).insert(e, inner.interaction_styles.clone());
            }
        }

        if mask.has_flex_layout() {
            if merge && borrow_ref!(cx, LayoutFlexes).contains_key(e) {
                let flex = borrow_mut!(cx, LayoutFlexes).unpack().at_mut(e);
                flex.override_with(&inner.flex_layout, mask);
            } else {
                borrow_mut!(cx, LayoutFlexes).insert(e, inner.flex_layout);
            }
            need_push_dirty = true;
        }

        if mask.has(ComponentMask::STYLE_SCROLLBAR)
            && let Some(ref sb) = inner.scrollbar_style
        {
            Entity::ensure_scrollbar_entities(cx, e, sb, merge);
            need_push_dirty = true;
        }

        if mask.has(ComponentMask::STYLE_DND_DRAGGABLE)
            && let Some(dp) = inner.drag_property
        {
            borrow_mut!(cx, DndDragProperties).insert(e, dp);
        }
        if mask.has(ComponentMask::STYLE_DND_DROPPABLE)
            && let Some(dp) = inner.drop_property
        {
            borrow_mut!(cx, DndDropProperties).insert(e, dp);
        }

        if need_push_dirty {
            cx.mark_layout_dirty(e);
        }

        cx.resolve_entity_style_state(e, false);
    }

    /// Add a child entity.
    #[must_use]
    #[inline]
    pub fn child<M>(self, e: impl IntoProp<Entity, M>) -> Self {
        match e.into_prop() {
            Prop::None => {}
            Prop::Static(child) => {
                with_context(|cx| cx.add_child(self, child));
            }
            Prop::Dynamic(f) => {
                with_context(|cx| {
                    // 前回配置された子要素の ID を安全に記録・保持するセル
                    // エフェクトのクロージャ内に所有権を持たせて生存期間を保証
                    let current_child: Rc<Cell<Option<Entity>>> = Rc::new(Cell::new(None));
                    let current_child_clone = current_child.clone();

                    cx.create_entity_effect(self, EffectCategory::Contents, move |cx| {
                        // 新しい子要素をクロージャから生成
                        let new_child = f();

                        if let Some(old_child) = current_child_clone.get() {
                            // 2回目以降の評価: 旧要素を直接新しい要素へ置換
                            cx.replace_child(self, old_child, new_child);
                        } else {
                            // 初回の評価: ダイレクトに親の子要素リストへ追加
                            cx.add_child(self, new_child);
                        }

                        // 最新の生成要素 ID を退避・更新
                        current_child_clone.set(Some(new_child));
                    });
                });
            }
        }
        self
    }

    /// Adds multiple child entities at once.
    #[must_use]
    #[inline]
    pub fn children<M>(self, children: impl IntoChildren<M>) -> Self {
        children.mount_children(self);
        self
    }

    /// Add a text label as a child entity that allows interactions to pass through.
    #[must_use]
    #[inline]
    pub fn label<M1, M2>(
        self,
        content: impl IntoTextProp<M1>,
        m: impl IntoProp<Modifier, M2>,
    ) -> Self {
        let style = match m.into_prop() {
            Prop::None => Prop::Static(Modifier::new().pointer_events_none()),
            Prop::Static(s) => Prop::Static(s.pointer_events_none()),
            Prop::Dynamic(f) => Prop::Dynamic(Box::new(move || f().pointer_events_none())),
        };
        let label_el = div_n().text(content).modify(style);
        self.child(label_el)
    }

    /// This will replace the contents of this container. All previous contents will be discarded.
    #[expect(clippy::return_self_not_must_use)]
    pub fn set_contents<M>(self, contents: impl IntoProp<Entity, M>) -> Self {
        match contents.into_prop() {
            Prop::None => {}
            Prop::Static(new_child) => {
                with_context(|cx| {
                    // 静的なコンテンツ上書き時のみ古い動的評価エフェクトを一括破棄
                    if let Some(effects) = borrow_mut!(cx, ReactEntityEffects).find_mut(self)
                        && let Some(i) = effects
                            .iter()
                            .position(|(cat, _)| *cat == EffectCategory::Contents)
                    {
                        let (_, old_effect) = effects.remove(i);
                        borrow_mut!(cx, ReactEffects).remove(old_effect);
                        borrow_mut!(cx, ReactEffectToEntities).remove(old_effect);
                        borrow_mut!(cx, ReactPendingEffects).retain(|&x| x != old_effect);
                    }
                    self.set_contents_internal(cx, new_child);
                });
            }
            Prop::Dynamic(f) => {
                with_context(|cx| {
                    cx.create_entity_effect(self, EffectCategory::Contents, move |cx| {
                        let new_child = f();
                        // Dynamic 実行時は自殺させないためそのままマウントを実行
                        self.set_contents_internal(cx, new_child);
                    });
                });
            }
        }
        self
    }

    /// 既存のクロージャをクリアせずに、子要素の差し替え（マウント）のみを実行する
    #[track_caller]
    fn set_contents_internal(self, cx: &mut Context, new_child: Entity) {
        // 親コンテナに紐づくスクロールバー専用要素のIDを安全に抽出
        let mut scrollbar_ids = std::collections::HashSet::new();
        if let Some(sb) = borrow_ref!(cx, ScrollbarStyles).find(self) {
            if let Some(tid) = sb.v_track_id {
                scrollbar_ids.insert(tid);
            }
            if let Some(tid) = sb.v_thumb_id {
                scrollbar_ids.insert(tid);
            }
            if let Some(tid) = sb.h_track_id {
                scrollbar_ids.insert(tid);
            }
            if let Some(tid) = sb.h_thumb_id {
                scrollbar_ids.insert(tid);
            }
        }

        // 現在の子要素のうち、スクロールバー関係の要素以外のコンテンツのみを再帰破棄
        let children_list = borrow_ref!(cx, TopoChildren).unpack().at(self);
        let old_children: SmallVec<[Entity; 8]> = children_list.iter().copied().collect();
        for child in old_children {
            if !scrollbar_ids.contains(&child) {
                cx.despawn_internal(child);
            }
        }

        // 新しい子要素を追加（親子トポロジーおよび Taffy ツリーの同期）
        cx.add_child(self, new_child);
        // レイアウトと描画の再計算を要求
        cx.mark_dirty(self);
    }

    /// Set text.
    #[must_use]
    #[inline]
    pub fn text<M>(self, content: impl IntoTextProp<M>) -> Self {
        let prop = content.into_text_prop();
        self.bind_prop_with(prop, EffectCategory::Text, |cx, e, val| {
            borrow_mut!(cx, ContTexts).insert(e, val.into());
            borrow_mut!(cx, TopoMasks)
                .at_mut(e)
                .set(ComponentMask::COMP_TEXT_CONTENT);
            SystemStore::clear_text_buffer_cache(e, cx.borrow());
            cx.mark_dirty(e);
        })
    }

    /// Bind the texture provider ([`ExternalTexture`]).
    ///
    /// - Dynamic texture updates
    ///
    ///   Dynamic requirements, such as updating the texture content every frame,
    ///   are automatically handled within the provider's internal processing
    ///   because [`ExternalTexture::resolve_view()`] is called every time just before rendering.
    ///
    /// - If you want to dynamically change the texture source itself, please choose one of the following methods:
    ///
    ///   1. Replace topology
    ///
    ///   The target UI entity is despawned and then regenerated as an entity with a new source specified
    ///   (this safely releases unnecessary resources from VRAM).
    ///
    ///   2. Switch within the provider's network.
    ///
    ///   The object that implements `ExternalTexture` is maintained,
    ///   and commands are sent to the internal decoder, etc.,
    ///   to dynamically switch the texture ([`wgpu::TextureView`]) returned by `resolve_view()`.
    ///
    /// # Design considerations
    ///
    /// Because creating or recreating a [`wgpu::BindGroup`] is computationally expensive,
    /// this method does not support dynamically swapping textures via the lightweight `Prop<T>` (reactive property).
    /// Allowing swaps through `Prop<T>` would make it too easy to write code
    /// that drastically degrades performance—such as instantiating a new provider every frame within a reactive effect.
    #[inline]
    #[must_use]
    pub fn external_texture(self, texture: impl ExternalTexture + 'static) -> Self {
        let texture_arc = Arc::new(texture);
        let metadata = texture_arc.metadata();

        with_context(|cx| {
            borrow_mut!(cx, ContExternalTextures).insert(self, texture_arc);
            borrow_mut!(cx, TopoMasks)
                .at_mut(self)
                .set(ComponentMask::COMP_EXTERNAL_TEXTURE_CONTENT);

            if !borrow_ref!(cx, LayoutBaseBasics).contains_key(self) {
                borrow_mut!(cx, LayoutBaseBasics).insert(self, BasicLayout::default());
            }
            let basic = borrow_mut!(cx, LayoutBaseBasics).unpack().at_mut(self);
            basic.size.width = Val::Px(metadata.size.width);
            basic.size.height = Val::Px(metadata.size.height);

            cx.mark_dirty(self);
        });
        self
    }

    /// Integrates an arbitrary `IDCompositionVisual2` into the layout tree.
    #[inline]
    #[must_use]
    pub fn external_visual(self, visual: impl ExternalVisual + 'static) -> Self {
        let visual_arc = Arc::new(visual);
        let metadata = visual_arc.metadata();

        with_context(|cx| {
            borrow_mut!(cx, ContExternalVisuals).insert(self, visual_arc);
            borrow_mut!(cx, TopoMasks)
                .at_mut(self)
                .set(ComponentMask::COMP_EXTERNAL_VISUAL_CONTENT);

            if metadata.size.width > 0.0 || metadata.size.height > 0.0 {
                if !borrow_ref!(cx, LayoutBaseBasics).contains_key(self) {
                    borrow_mut!(cx, LayoutBaseBasics).insert(self, BasicLayout::default());
                }
                let basic = borrow_mut!(cx, LayoutBaseBasics).unpack().at_mut(self);
                basic.size.width = Val::Px(metadata.size.width);
                basic.size.height = Val::Px(metadata.size.height);
            }

            cx.mark_dirty(self);
        });
        self
    }

    #[inline]
    #[must_use]
    pub fn external_mask(self, mask: impl ExternalMask + 'static) -> Self {
        let mask_arc = Arc::new(mask);
        let metadata = mask_arc.metadata();

        with_context(|cx| {
            borrow_mut!(cx, ContExternalMasks).insert(self, mask_arc);
            borrow_mut!(cx, TopoMasks)
                .at_mut(self)
                .set(ComponentMask::COMP_EXTERNAL_MASK_CONTENT);

            if !borrow_ref!(cx, LayoutBaseBasics).contains_key(self) {
                borrow_mut!(cx, LayoutBaseBasics).insert(self, BasicLayout::default());
            }
            let basic = borrow_mut!(cx, LayoutBaseBasics).unpack().at_mut(self);
            basic.size.width = Val::Px(metadata.size.width);
            basic.size.height = Val::Px(metadata.size.height);

            cx.mark_dirty(self);
        });
        self
    }

    /// Sets accessibility roles and labels.
    ///
    /// The `a11y::Role` set here takes precedence over [`Entity::tag_a11y`] , [`Entity::tag`].
    #[must_use]
    pub fn a11y<M>(self, node: impl IntoOptionProp<Node, M>) -> Self {
        let prop = node.into_option_prop();
        self.bind_prop_with(prop, EffectCategory::Accessibility, move |cx, e, val| {
            borrow_mut!(cx, A11yNodes).insert(e, val);
            borrow_mut!(cx, TopoMasks)
                .at_mut(e)
                .set(ComponentMask::COMP_A11Y);
            cx.mark_layout_dirty(e);
        })
    }

    /// Sets accessibility roles and labels.
    ///
    /// The `a11y::Role` set here takes precedence over [`Entity::tag_a11y`] , [`Entity::tag`].
    #[must_use]
    pub fn a11y_with<M, F>(self, node: impl IntoOptionProp<Node, M>, f: F) -> Self
    where
        F: Fn(&mut Node) + 'static,
    {
        let prop = match node.into_option_prop() {
            Prop::None => Prop::None,
            // node 自体は静的だが、クロージャ f 内部で Signal を読む可能性がある場合
            Prop::Static(base) => Prop::Dynamic(Box::new(move || {
                let mut n = base.clone();
                if let Some(ref mut node) = n {
                    f(node);
                }
                n
            })),
            // node 自体も動的で、さらにクロージャ f 内でも Signal を読む場合
            Prop::Dynamic(dyn_fn) => Prop::Dynamic(Box::new(move || {
                let mut n = dyn_fn();
                if let Some(ref mut node) = n {
                    f(node);
                }
                n
            })),
        };

        self.a11y(prop)
    }

    /// Sets accessibility roles.
    ///
    /// The `a11y::Role` set here takes precedence over [`Entity::tag_a11y`] , [`Entity::tag`].
    #[must_use]
    pub fn a11y_role<M>(self, role: impl IntoOptionProp<Role, M>) -> Self {
        let prop = role.into_option_prop();
        self.bind_prop_with(prop, EffectCategory::Accessibility, move |cx, e, val| {
            borrow_mut!(cx, A11yNodes).insert(e, val.map(Node::new));
            borrow_mut!(cx, TopoMasks)
                .at_mut(e)
                .set(ComponentMask::COMP_A11Y);
            cx.mark_layout_dirty(e);
        })
    }

    /// Sets accessibility roles and label.
    ///
    /// The `a11y::Role` set here takes precedence over [`Entity::tag_a11y`] , [`Entity::tag`].
    #[must_use]
    pub fn a11y_label<M1, M2>(
        self,
        role: impl IntoOptionProp<Role, M1>,
        label: impl IntoTextProp<M2>,
    ) -> Self {
        let label = label.into_text_prop();
        let prop = role.into_option_prop();
        let combined: Prop<(Option<Role>, Option<Cow<'static, str>>)> = match (prop, label) {
            (Prop::None, _) => return self,
            (Prop::Static(r), Prop::None) => Prop::Static((r, None)),
            (Prop::Static(r), Prop::Static(l)) => Prop::Static((r, Some(l))),
            (Prop::Static(r), Prop::Dynamic(lf)) => {
                Prop::Dynamic(Box::new(move || (r, Some(lf()))))
            }
            (Prop::Dynamic(rf), Prop::None) => Prop::Dynamic(Box::new(move || (rf(), None))),
            (Prop::Dynamic(rf), Prop::Static(l)) => {
                Prop::Dynamic(Box::new(move || (rf(), Some(l.clone()))))
            }
            (Prop::Dynamic(rf), Prop::Dynamic(lf)) => {
                Prop::Dynamic(Box::new(move || (rf(), Some(lf()))))
            }
        };

        self.bind_prop_with(
            combined,
            EffectCategory::Accessibility,
            move |cx, e, (role, label)| {
                let mut node = role.map(Node::new);
                if let (Some(n), Some(l)) = (&mut node, label) {
                    n.set_label(l);
                }
                borrow_mut!(cx, A11yNodes).insert(e, node);
                borrow_mut!(cx, TopoMasks)
                    .at_mut(e)
                    .set(ComponentMask::COMP_A11Y);
                cx.mark_layout_dirty(e);
            },
        )
    }

    /// スクロールコンテナのスタイル設定に連動し、
    /// トラック・サムに相当する要素を遅延生成して親子関係にアタッチする。
    #[track_caller]
    #[inline]
    pub(crate) fn ensure_scrollbar_entities(
        cx: &mut Context,
        e: Entity,
        sb: &ScrollbarStyle,
        merge: bool,
    ) {
        if !borrow_ref!(cx, ScrollbarStyles).contains_key(e) {
            borrow_mut!(cx, ScrollbarStyles).insert(
                e,
                ScrollBarState {
                    style: sb.clone(),
                    ..Default::default()
                },
            );
        }

        let mut state = borrow_mut!(cx, ScrollbarStyles).at(e).clone();
        state.style = sb.clone();
        let mut changed = false;

        if sb.display != ScrollbarDisplay::None {
            // 縦スクロールバー (V-Track)
            let v_track = if let Some(v_track) = state.v_track_id {
                v_track
            } else {
                let v_track = cx.spawn(Some(e));
                cx.add_child(e, v_track);
                state.v_track_id = Some(v_track);
                changed = true;
                v_track
            };

            // トラックは常に絶対配置（コンテナの右端に固定）
            let track_style = sb
                .v_track
                .clone()
                .unwrap_or_default()
                .absolute()
                .z(9999)
                .w(sb.width)
                .inset((0.0, 0.0, 0.0, crate::auto()))
                .pointer_events_auto(); // イベントを透過させない

            Entity::modify_internal(cx, v_track, &track_style, merge);

            // 縦つまみ (V-Thumb、V-Track の子要素としてアタッチ)
            let v_thumb = if let Some(v_thumb) = state.v_thumb_id {
                v_thumb
            } else {
                let v_thumb = cx.spawn(Some(v_track));
                cx.add_child(v_track, v_thumb);
                state.v_thumb_id = Some(v_thumb);
                changed = true;
                v_thumb
            };

            let mut thumb_width = sb.width;
            if let Some(ref thumb_style) = sb.v_thumb
                && let Val::Px(w) = thumb_style.inner.basic_layout.size.width
            {
                thumb_width = w.min(sb.width);
            }

            // サムは V-Track の絶対座標を原点とし、Y方向のみ absolute スライド
            let thumb_style = sb
                .v_thumb
                .clone()
                .unwrap_or_default()
                .absolute()
                .w(thumb_width)
                .inset((0.0, crate::auto(), crate::auto(), crate::auto()))
                .pointer_events_auto();

            Entity::modify_internal(cx, v_thumb, &thumb_style, merge);

            // 横スクロールバー (H-Track)
            let h_track = if let Some(h_track) = state.h_track_id {
                h_track
            } else {
                let h_track = cx.spawn(Some(e));
                cx.add_child(e, h_track);
                state.h_track_id = Some(h_track);
                changed = true;
                h_track
            };

            let track_style = sb
                .h_track
                .clone()
                .unwrap_or_default()
                .absolute()
                .z(9999)
                .h(sb.width)
                .inset((crate::auto(), 0.0, 0.0, 0.0))
                .pointer_events_auto();

            Entity::modify_internal(cx, h_track, &track_style, merge);

            // B-1. 横つまみ (H-Thumb、H-Track の子要素としてアタッチ)
            let h_thumb = if let Some(h_thumb) = state.h_thumb_id {
                h_thumb
            } else {
                let h_thumb = cx.spawn(Some(h_track));
                cx.add_child(h_track, h_thumb);
                state.h_thumb_id = Some(h_thumb);
                changed = true;
                h_thumb
            };

            let mut thumb_height = sb.width;
            if let Some(ref thumb_style) = sb.h_thumb
                && let Val::Px(h) = thumb_style.inner.basic_layout.size.height
            {
                thumb_height = h.min(sb.width);
            }

            let thumb_style = sb
                .h_thumb
                .clone()
                .unwrap_or_default()
                .absolute()
                .h(thumb_height)
                .inset((crate::auto(), crate::auto(), crate::auto(), 0.0))
                .pointer_events_auto();

            Entity::modify_internal(cx, h_thumb, &thumb_style, merge);
        }

        if changed {
            *borrow_mut!(cx, ScrollbarStyles).at_mut(e) = state;
            borrow_mut!(cx, TopoIsStructureDirty).0 = true;
            borrow_mut!(cx, TopoIsSortDirty).0 = true;
        }
    }
}

#[cfg(test)]
mod tests;
