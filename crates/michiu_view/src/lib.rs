#![cfg_attr(docsrs, feature(doc_cfg))]
#![allow(
    clippy::inline_always,
    clippy::doc_markdown,
    clippy::elidable_lifetime_names,
    clippy::too_many_lines
)]
// TODO (English):
// - Improve readability of compile errors (e.g., `#[diagnostic::on_unimplemented(...)]`)
// - Verify with Miri (`cargo +nightly miri test --all-features`)
// - Add documentation and examples
// - Translate documentation into English
//
// TODO (Japanese):
// - コンパイルエラーの可読性の改善（`#[diagnostic::on_unimplemented(...)]` 等）
// - Miri による検証（`cargo +nightly miri test --all-features`）
// - ドキュメントと Example の追加
// - ドキュメントの英語訳

//! # michiu_view
//!
//! A split-borrowing and view management crate for GUI libraries adopting classical Data-Oriented Design (primarily `michiu_ui`).
//!
//! Safely extracts only the fields a function needs—as [`ViewMut`] (mutable), [`ViewRef`] (read-only), or [`View`](crate::mixed_view::View) (mixed `Mut<T>`/`Ref<T>`)—from a hierarchical `Store` containing heterogeneous data such as `SlotMap`, `SecondaryMap`, `Vec`, `bool` flags, and external trees (e.g., `TaffyTree`).
//!
//! ## Features
//! - **Explicit side effects**: `ViewMut`, `ViewRef`, and `View<(Mut<A>, Ref<B>)>` make mutation targets apparent from the function signature.
//! - **Compile-time safety**: When borrowing multiple views simultaneously from a `Store` or parent view, conflicts between `Mut` and `Mut` or between `Mut` and `Ref` are rejected as compile errors via `const` evaluation (overlapping `Ref` borrows are allowed).
//! - **Arbitrary-depth Store traversal**: With `#[view(sub)]`, fields inside nested sub-stores can be borrowed flatly at any depth, and conflicts with whole sub-store borrows are checked automatically.
//! - **IDE-friendly**: `#[view_fn]` preserves the function signature and expands a local struct inside the body to enable standard field-level split borrowing.
//!
//! ## Limitations
//! - A `Store` cannot contain two fields of the same type (a NewType wrapper is required).
//! - Similarly, a single `Store` cannot contain two sub-stores (`#[view(sub)]`) of the same type
//!   (e.g., `store_a: TestStore` and `store_b: TestStore`).
//! - To include two fields or sub-stores of the same type, mark them with `#[view(opaque)]` or wrap them in NewTypes.
//! - `#[derive(ViewStore)]` and related macros do not support generics, and a `Store` with lifetimes (e.g., `struct Store<'a>`) cannot be defined.
//!   - However, generic types such as `Vec<T>` can be used by wrapping a concrete instantiation in a NewType.
//! - Macros that expand local structs and `impl` blocks (such as `#[view_fn]`) may require
//!   `#[allow(clippy::items_after_statements)]` when lints like `clippy::pedantic` are enabled.
//!
//! ---
//!
//! ## Examples
//!
//! ```rust
//! use michiu_view::{ViewCol, ViewStore, view_fn, prelude::*};
//!
//! view_cols! {
//!     #[derive(Default)]
//!     pub Entities(Vec<u32>);
//!     #[derive(Default)]
//!     pub Positions(Vec<f32>);
//!     #[derive(Default)]
//!     pub Velocities(Vec<f32>);
//! }
//!
//! #[derive(ViewCol, Default)]
//! pub struct DebugInfo {
//!     pub frame: u64,
//! }
//!
//! #[derive(ViewStore, Default)]
//! pub struct SubStore {
//!     pub positions: Positions,
//!     pub velocities: Velocities,
//! }
//!
//! #[derive(ViewStore, Default)]
//! pub struct Context {
//!     pub entities: Entities,
//!     #[view(sub)]
//!     pub sub: SubStore,
//!     pub debug: DebugInfo,
//! }
//!
//! #[view_fn]
//! fn update(
//!     mut target: ViewMut<(Positions, Velocities)>,
//!     deps: ViewRef<(Entities, DebugInfo)>,
//! ) {
//!     if deps.entities.is_empty() && deps.debug_info.frame == 0 {
//!         target.positions.push(1.0);
//!         target.velocities.push(1.0);
//!     }
//! }
//!
//! // `View` version
//! // fn update(view: View<Mut<(Positions, Velocities)>, Ref<(Entities, DebugInfo)>>) {
//!     // ...
//! // }
//!
//! fn main() {
//!     let mut cx = Context::default();
//!     cx.run(update);
//!     assert_eq!(cx.sub.positions[0], 1.0);
//! }
//! ```
//!
//! ---
//!
//! ## API Quick Reference
//!
//! ### Borrowing from a Store ([`ViewStoreExt`](crate::store::ViewStoreExt))
//! | Method | Description |
//! | :--- | :--- |
//! | `store.run(fn)` | Resolves and executes a function's arguments (`ViewMut` / `ViewRef` / `View`, 1–6 arguments depending on `args-*` features) from the `Store` with static verification |
//! | `store.borrow()` | Directly acquires `ViewMut` / `ViewRef` / `View` (or a tuple of them) using return-type inference |
//! | `store.borrow_ref::<R, _>()` | Directly acquires a single item (or tuple) as [`ViewRef`] from `&self` |
//! | `borrow_ref!(&store, R)` | Same as above (macro version) |
//! | `refs!(&store, R)` | Performs `borrow_ref` followed by `unpack` to directly acquire the inner references of [`ViewRef`] |
//! | `store.borrow_mut::<M, _>()` | Directly acquires a single item (or tuple) as [`ViewMut`] (compile error on conflicts) |
//! | `borrow_mut!(&mut store, M)` | Same as above (macro version) |
//! | `muts!(&mut store, M)` | Performs `borrow_mut` followed by `unpack` to directly acquire the inner references of [`ViewMut`] |
//!
//! #### `borrow_ref` / `borrow_mut` vs. `refs` / `muts`
//! - `borrow_ref!` / `borrow_mut!` (returns `ViewRef` / `ViewMut`)
//!   - Use when passing the view as-is to a sub-function, or when calling `.narrow()` / `.split_view()` later.
//!
//! - `refs!` / `muts!` (directly returns `&T` / `&mut T` or a tuple of references)
//!   - Use to avoid method name collisions with `View` methods when `from_deref` / `from_deref_mut` is enabled.
//!   - Use to take an element reference out without being bound by a temporary `View`, as in `let val = refs!(&cx, Map).get(k);`.
//!   - Use to destructure multiple elements directly, as in `let (a, b) = muts!(&mut cx, (A, B));`
//!     (avoids writing `.unpack()` each time).
//!
//! ### View Operations ([`ViewMut`] / [`ViewRef`] / [`View`](crate::mixed_view::View))
//! | Method | Description |
//! | :--- | :--- |
//! | `Deref` / `DerefMut` | For single-column views, accesses inner fields and methods directly without `unpack()` (feature-gated) |
//! | `view.unpack()` | Consumes the view and unwraps it into standard Rust references (`&T` / `&mut T` or a tuple of them) |
//! | `view.reborrow()` | Reborrows as a shorter-lived `ViewMut` / `View` without consuming it (useful in loops or callbacks) |
//! | `view.as_view_ref()` | Acquires a read-only [`ViewRef`] from `ViewMut` / `View<Mut<T>>` / `View<Ref<T>>` |
//! | `into_view()` / `as_view()` / `into_view_mut()` / `into_view_ref()` | Converts between `ViewMut` / `ViewRef` and `View<Mut<T>>` / `View<Ref<T>>` |
//!
//! ### Narrowing, Splitting, and Combining (`narrow` / `split_view` / `view` / [`ViewGroupExt`](crate::pair_split::ViewGroupExt))
//! | Method | Description |
//! | :--- | :--- |
//! | `view.narrow()` / `into_narrow()` | Narrows a parent view down to the requested columns via type inference (any order; compile error on conflicts) |
//! | `view.narrow_mut()` / `narrow_ref()` | Temporarily extracts a read-only [`ViewRef`] or mutable [`ViewMut`] from a `View` / `ViewMut` |
//! | `view.split_view()` / `into_split_view()` | Redistributes a single view or a tuple of views (2–6 items, any order of `ViewMut`/`ViewRef`/`View`) into another set of views |
//! | `view.run(fn)` | Extracts sub-views directly from a `ViewMut` / `ViewRef` / `View` or a tuple of views and runs the function |
//! | `view.with_ref(r)` / `with_mut(m)` / `with_view(v)` | Combines another view into `View<'a, ViewPair<...>>` via a consuming chain (used with `into_split_view()`, `into_narrow()`, etc.) |
//! | `view.view()` / `view_mut()` | Directly extracts a single column as `&C` / `&mut C` from a `ViewRef` / `ViewMut` |
//!
//! #### `view()` / `view_mut()` vs. `narrow()` / `narrow_ref()`
//!
//! | Comparison | `view()` / `view_mut()` | `narrow()` / `narrow_ref()` |
//! | :--- | :--- | :--- |
//! | Return value | Direct `&C` / `&mut C` | Wrapper `ViewRef<'_, C>` / `ViewMut<'_, C>` / `View<'_, ...>` |
//! | Target | Single column only | Single column or tuple `(A, B)` |
//! | Chaining into bindings | Supported. Creates no temporary wrapper, so `let x = v.view_mut::<...>().get_mut(k);` compiles | Not supported. Creates a temporary `View`, so inner references cannot escape (except with `into_narrow`, etc.) |
//! | Primary use case | Accessing container contents in place (e.g., `get_mut`) or re-extracting without consuming the parent | Passing sub-views to sub-functions |
//!
//! ### Batch Processing (Visitor)
//! **Note**: Requires the `visitor` feature (`features = ["visitor"]`).
//! | Method | Description |
//! | :--- | :--- |
//! | `view.visit(&mut v)` / `visit_mut(&mut v)` | Applies a visitor to all elements via [`ViewRefVisitor`](crate::visit::ViewRefVisitor) / [`ViewMutVisitor`](crate::visit::ViewMutVisitor) (`visit_mut` on `View` is only allowed when all elements are `Mut`) |
//! | `view.try_visit(&mut v)` / `try_visit_mut(&mut v)` | Batch application with early exit via `ControlFlow::Break` using [`TryViewRefVisitor`](crate::visit::TryViewRefVisitor) / [`TryViewMutVisitor`](crate::visit::TryViewMutVisitor) |
//!
//! ---
//!
//! ## Core Traits
//! - [`RefTarget`] / [`MutTarget`] / [`ViewTarget`](crate::mixed_view::ViewTarget): Traits for single columns, tuples, and `Mut`/`Ref` wrappers targeted by `ViewRef` / `ViewMut` / `View`.
//! - [`ViewStore`] / [`ViewStoreExt`](crate::store::ViewStoreExt): Defines slots on a `Store` struct and provides `run` / `borrow` / `borrow_ref` / `borrow_mut`.
//! - [`ViewGroupExt`](crate::pair_split::ViewGroupExt): Provides `split_view` / `run` for tuples of multiple views (2–6 items in any order, such as `(&mut m, r)` or `(r1, &mut v, &mut m)`).
//! - [`ViewRefVisitor`](crate::visit::ViewRefVisitor) / [`ViewMutVisitor`](crate::visit::ViewMutVisitor) / [`TryViewRefVisitor`](crate::visit::TryViewRefVisitor) / [`TryViewMutVisitor`](crate::visit::TryViewMutVisitor): Visitors for batch dispatch across heterogeneous tuples. Requires the `visitor` feature (`features = ["visitor"]`).
//!
//! ---
//!
//! ## Core Macros
//!
//! ### 1. Column Definition and Targeting
//! - [`view_cols!`]: Generates NewType definitions along with `Deref` / `DerefMut` / `From` and core traits.
//! - [`impl_view_target!`] / [`#[derive(ViewCol)]`](crate::ViewCol): Implements only the minimal core traits for existing types or hand-written NewTypes.
//!
//! ### 2. Store Construction
//! - [`#[derive(ViewStore)]`](crate::ViewStore): Applied to an existing `Store` struct to generate `ViewStore`, `BorrowStoreCol`, and `ViewCol` implementations.
//!   - `#[view(sub)]`: Enables traversal into a nested sub-store.
//!   - `#[view(opaque)]`: Excludes a field from individual borrowing (accessible only when borrowing the whole `Store`; consumes 0 slots, with a minimum total of 1).
//! - [`impl_view_store!`] / [`view_store!`]: Declarative macro versions for `Store` construction (supports generating NewTypes in a module via `in mod cols`).
//!
//! ### 3. In-Function / Local Expansion (proc-macro)
//! - [`#[view_fn]`](crate::view_fn): Preserves the function parameter signature (`ViewMut` / `ViewRef` / `View`) while expanding local structs at the start of the function body.
//!   - Tuple arguments: Enables standard field-level split borrowing via `target.field_name` (also implements `as_view`, `narrow`, `split_view`, `run`, `with_*`, `visit`, etc.).
//!   - Single-item / 1-element tuple arguments: Automatically `unpack()`ed for direct `&T` / `&mut T` access.
//!   - `#[view_fn(alias(mod_a::Dirty = a_dirty, ...))]`: Specifies aliases to resolve name collisions between identically named types.
//! - [`view_borrow!`](crate::view_borrow): Calls `borrow` / `borrow_ref` on a `Store` and immediately expands the result into local structs (or direct references for single items); supports `as alias`.
//! - [`view_split!`](crate::view_split): Calls `split_view` on an existing view or `ViewGroupExt` tuple and immediately expands the result into local structs.
//! - [`view_struct!`](crate::view_struct): Shadows existing `ViewMut` / `ViewRef` / `View` variables in place with local structs (useful inside closures, etc.).
//!
//! ---
//!
//! ## Feature Flags
//! - `macros` (enabled by default): Enables the `ViewCol`, `ViewStore`, and `view_fn` proc-macros.
//! - `view-10` to `view-100` (default `view-30`): Progressively enables maximum tuple arities in increments of 10.
//! - `args-1` / `args-2` / `args-4` / `args-6`: Progressively enables the supported argument and split counts for `run` / `borrow` / `split_view` / `ViewGroupExt`.
//! - `from_deref` / `from_deref_mut`: Enables `Deref` / `DerefMut` implementations on `ViewRef` / `ViewMut` / `View`.
//! - `visitor`: Enables visitor traits.
//!
//! ---
//!
//! ## Usage Guide
//!
//! ### 1. Defining Types and Stores
//!
//! ```ignore
//! // A: Generating NewTypes, struct definitions, and trait implementations together
//! view_store! {
//!     #[derive(Default)]
//!     pub struct WorldStore in mod cols {
//!         pub pos: new Positions(Vec<f32>),     // Auto-generates NewType cols::Positions
//!         pub vel: new Velocities(Vec<f32>),    // Auto-generates NewType cols::Velocities
//!         pub physics: sub PhysicsStore,        // Nested sub-store
//!         pub cache: opaque HashMap<u64, u64>,  // Internal data excluded from individual borrowing
//!     }
//! }
//!
//! // B: Implementing on existing types or structs separately
//! view_cols! { pub Healths(Vec<i32>); }          // Single-column definition
//! impl_view_target!(MyCustomCol);                // Implements core traits on an existing type
//! impl_view_store!(MyStore { ... });             // Implements view traits on an existing Store
//! ```
//!
//! This implements `RefTarget`, `MutTarget`, `BorrowStoreCol` (computing `SLOT_COUNT` and `BIT_OFFSET` via `&raw mut` / `&raw const`), `FetchRef`, `FetchMut`, and related traits.
//!
//! #### Proc-macro Version
//!
//! ```ignore
//! // Implements core traits on column types (such as NewTypes, without generics)
//! #[derive(ViewCol, Default)]
//! pub struct Positions(pub Vec<f32>);
//!
//! #[derive(ViewCol, Default)]
//! pub struct Velocities(pub Vec<f32>);
//!
//! // Implements `ViewStore` and related traits on a Store struct (named fields, without generics)
//! #[derive(ViewStore, Default)]
//! pub struct WorldStore {
//!     pub pos: Positions,              // Regular column (`#[view(col)]` can also be specified explicitly)
//!     pub vel: Velocities,
//!     #[view(sub)]
//!     pub physics: PhysicsStore,       // Nested sub-store
//!     #[view(opaque)]
//!     pub cache: HashMap<u64, u64>,    // Internal data excluded from individual borrowing
//! }
//! ```
//!
//! In addition to `ViewStore` and `BorrowStoreCol`, `#[derive(ViewStore)]` also implements `RefTarget` through `FetchMut` and `Extract*` traits so that the `Store` itself can be borrowed as a whole.
//!
//! Duplicate regular column types within the same `Store` are detected during macro expansion, producing a compile error that suggests creating a `ViewCol` NewType or using `#[view(opaque)]`.
//!
//! #### Treating View Arguments as Structs with `#[view_fn]` and `view_struct!`
//!
//! ```ignore
//! #[view_fn]
//! // #[view_fn(alias(mod_a::Data = data_a))] // For resolving field name collisions or non-path types
//! fn update_physics(view: ViewMut<(Positions, Velocities)>, dt: f32) {
//!     // Tuples of 2 or more elements allow field access via snake_case type names (split borrowing applies)
//!     for i in 0..view.positions.0.len() {
//!         view.positions.0[i] += view.velocities.0[i] * dt;
//!     }
//!
//!     // Methods such as `narrow`, `split_view`, `run`, `visit`, `as_view`, and `into_view` can also be called directly
//!     view.run(|v: ViewRef<Velocities>| {
//!         let _ = v.unpack();
//!     });
//! }
//!
//! // Single items and 1-element tuples are directly `unpack()`ed into `&mut T` / `&T`
//! #[view_fn]
//! fn clear_positions(pos: ViewMut<Positions>) {
//!     pos.0.clear();
//! }
//!
//! // Macro version
//! fn foo(pos: ViewMut<Positions>, view: ViewRef<(Velocities, Healths)>) {
//!     view_struct!(pos: mut Positions, view: ref (Velocities, Healths));
//!     // pos: &mut Positions
//!     // view.velocities: &Velocities
//!     // view.healths: &Healths
//!     pos.0.clear();
//! }
//! ```
//!
//! Because the function signature itself is unchanged, the function can be passed directly to `store.run(update_physics)` and similar methods.
//!
//! ### 2. Borrowing Views from a Store (or References)
//!
//! Once `let mut world = WorldStore::default();` is created, extract only the data needed for processing.
//!
//! #### 2.1. Borrowing Directly from a Store (`ViewStoreExt`)
//!
//! ```ignore
//! // A: Pass a closure or function directly for execution (`ViewMut`, `ViewRef`, and `View` can be mixed)
//! world.run(|mut pos: ViewMut<Positions>, vel: ViewRef<Velocities>| {
//!     // ...
//! });
//!
//! // When inferable from the function body, `<_>` works as well.
//! // However, when `Deref`/`DerefMut` is implemented, type inference can sometimes fail;
//! // specifying the tuple arity such as `ViewMut(_, _)` helps type inference succeed.
//! world.run(|mut pos: ViewMut<_>, vel: ViewRef<_>| {
//!     // ...
//! });
//!
//! // B: Bind multiple views (or a mixed `View`) into variables
//! // As in A, tuples can also be written as `(mut pos, vel): (_, _)`.
//! let (mut pos, vel): (ViewMut<Positions>, ViewRef<Velocities>) = world.borrow();
//! let mixed: View<(Mut<Positions>, Ref<Velocities>)> = world.borrow();
//!
//! // Macro version
//! let _: ViewRef<(Positions, Velocities)> = borrow_ref!(&world, (Positions, Velocities));
//! let (_, _): (&Positions, &Velocities) = refs!(&world, (Positions, Velocities));
//!
//! // Expanding store fields into local structs mid-function
//! view_borrow!(world => {
//!     pos: mut Positions,
//!     view: ref (Velocities, Healths)
//! });
//! // pos: &mut Positions
//! // view.velocities: &Velocities
//! // view.healths: &Healths
//! ```
//!
//! At compile time, `Task` / `BorrowOutput` builds a `BorrowAccessSpec`, and `AssertNoConflict` checks for conflicts—such as borrowing a parent sub-store and its child column simultaneously—via interval intersection on `AccessNode` / `RangeNode`.
//!
//! #### 2.2. Constructing from Plain References (Standalone Use Without a Store)
//!
//! ```ignore
//! let v_ref = ViewRef::new((&pos, &vel));            // or (&pos, &vel).into()
//! let mut v_mut = ViewMut::new((&mut pos, &mut vel)); // or (&mut pos, &mut vel).into()
//! let mut v_mix = View::from((&mut pos, &vel));       // Mixed Mut/Ref view (inferred via IntoViewElem)
//! ```
//!
//! Internally, the references are converted into a lifetime-erased tuple of raw pointers (`ptrs`), while the lifetime is tracked by `PhantomData`.
//!
//! ### 3. Accessing Inner Values and Reborrowing
//!
//! ```ignore
//! // Unwrap back into standard references (or a tuple of references)
//! let (pos_ref, vel_ref) = v_ref.unpack();   // ViewRef is Copy, so it remains usable
//! let (pos_mut, vel_mut) = v_mut.unpack();   // ViewMut is consumed by value
//! let (pos_m, vel_r) = v_mix.unpack();       // View is consumed by value and returns (&mut Positions, &Velocities)
//!
//! // Single-column views can be used like direct references (when `from_deref` / `from_deref_mut` is enabled)
//! let len = pos_view.len(); // Derefs from ViewRef<Positions> -> Positions -> Vec<f32>
//!
//! // Reuse ViewMut / View temporarily inside a loop without consuming them
//! for _ in 0..10 {
//!     let tmp_mut = v_mut.reborrow();        // Mutable reborrow with a shorter lifetime
//!     let tmp_ref = v_mut.as_view_ref();     // Read-only borrow with a shorter lifetime
//!     let tmp_mix = v_mix.reborrow();        // Reborrow of View
//! }
//!
//! // Debug output in a struct-like format (DumpFields: ViewRef / ViewMut)
//! println!("{:?}", v_ref);
//! ```
//!
//! ### 4. Extracting a Subset of Columns (`narrow`)
//!
//! Extracts a smaller sub-view from a larger view (e.g., `ViewMut<(Positions, Velocities, Healths)>` or `View<...>`) to pass to a sub-function.
//!
//! ```ignore
//! // From ViewRef (retains the original lifetime 'a because ViewRef is Copy)
//! let sub_ref = v_ref.narrow::<(Velocities, Positions), _>();
//!
//! // Temporarily borrow from ViewMut (the parent remains alive)
//! let mut sub_mut = v_mut.narrow::<(Healths, Positions), _>();
//! let sub_ro = v_mut.narrow_ref::<Velocities, _>(); // Read-only
//!
//! // Consume ViewMut to extract while preserving the original lifetime 'a
//! let owned_sub = v_mut.into_narrow::<(Healths, Positions), _>();
//!
//! // narrow / into_narrow / narrow_mut / narrow_ref are also supported on mixed View
//! let sub_mix = v_mix.narrow::<(Mut<Positions>, Ref<Velocities>), _>();
//! ```
//!
//! Positions (`Idx<N>` or `ViewStep<K, Tail>`) are inferred in the second `_` type parameter. `AssertUnique` (for `ViewMut`) and `AssertViewNarrow` / `AssertViewNarrowValid` (for `View`) reject invalid duplicates and parent-child conflicts at compile time.
//!
//! ### 5. Splitting a Single View into Mutable and Immutable Views (`split_view` / `run`)
//!
//! Used when extracting multiple views simultaneously from a single large `ViewMut` / `View` with a mix of mutable and read-only access.
//!
//! ```ignore
//! // Split into bound variables (temporarily borrowed; use `into_split_view` to consume)
//! let (mut pos, vel, hp_ro): (ViewMut<Positions>, ViewRef<Velocities>, ViewRef<Healths>)
//!     = big_view_mut.split_view();
//!
//! // Pass directly to a closure or sub-function (`ViewRef` and `View` provide the same `.split_view()` / `.run()` methods)
//! big_view_mut.run(|mut pos: ViewMut<Positions>, vel: View<(Ref<Velocities>, Ref<Healths>)>| {
//!     ...
//! });
//! ```
//!
//! Markers (`TagMut` / `TagRef` / `TagView`) and `Indices` (`ViewPathList`) are inferred, and `AssertSplitValid` allows overlapping immutable accesses while rejecting mutable overlaps and parent-child containment as compile errors.
//!
//! ### 6. Combining Separate Views for Unified Processing (`ViewGroupExt` / `with_*`)
//!
//! Combines multiple views borrowed from different `Store`s or scopes, then splits or executes functions on them as in step 5.
//!
//! ```ignore
//! // A: Group into a tuple and run/split directly (2–6 items, any order of ViewMut / ViewRef / View)
//! (&mut view_mut_1, view_ref_2, &mut view_3).run(
//!     |mut p: ViewMut<Positions>, c: ViewRef<Config>, mut h: ViewMut<Healths>| {
//!         ...
//!     }
//! );
//!
//! // B: Consume the original views in a builder chain to combine and use later
//! let merged = view_mut_1.with_ref(view_ref_2).with_view(view_3);
//! let (p, c, h) = merged.into_split_view();
//!
//! // Macro version (the same syntax works for splitting a single view)
//! view_split!((&mut big_view_mut, big_view_ref) => {
//!     pos: mut Positions,  // from big_view_mut
//!     vel: ref Velocities, // from big_view_mut
//!     rects: ref Rects,    // from big_view_ref
//! });
//! // pos: &mut Positions
//! // vel: &Velocities
//! // rects: &Rects
//! ```
//!
//! Internally, this builds a left-associative binary tree using `ViewPair<L, R>`, avoiding path collisions across distinct sources via `ViewStep<0, I>` (left) and `ViewStep<1, I>` (right) while checking conflicts uniformly with `AssertSplitValid`.
//!
//! ### 7. Applying a Common Operation Across Heterogeneous Elements (`visit`)
//!
//! Runs a batch operation (such as clearing all containers or summing sizes) via a common trait over all columns of different types in a view.
//!
//! ```ignore
//! // Pass a Visitor implementing ViewRefVisitor / ViewMutVisitor / TryView*Visitor
//! v_ref.visit(&mut my_visitor);          // Read-only traversal of all elements
//! v_mut.visit(&mut my_visitor);          // ViewMut also supports read-only traversal
//! v_mut.visit_mut(&mut my_mut_visitor);  // Mutable traversal of all elements
//! v_mix.visit(&mut my_visitor);          // Read-only traversal of a mixed View (`visit_mut` compiles only when all elements are Mut)
//!
//! // Variant supporting early exit via ControlFlow::Break
//! let flow = v_mut.try_visit_mut(&mut my_try_visitor);
//! ```
//!
//! To satisfy Rust's orphan rules, traversal is executed recursively via `VisitRefPtrs` / `VisitMutPtrs` implemented on the internal raw pointers `*const T` / `*mut T` and their tuples rather than on the original column types.
//!
//! ---
//!
//! ## How It Works Under the Hood
//!
//! ### 1. Defining Types and Stores
//! When macros (`view_cols!`, `#[derive(ViewCol)]`, `#[derive(ViewStore)]`, `view_store!`, etc.) are applied, the following traits are generated behind the scenes:
//!
//! - View eligibility (Target traits)
//!   - `RefTarget` / `MutTarget` / `ViewTarget`
//!     -> Traits marking types that can be held in `ViewRef` / `ViewMut` / `View`.
//!   - `Mut<T>` / `Ref<T>` / `IntoViewElem`
//!     -> Wrappers and conversions used when constructing a mixed `View`.
//! - Store layout (Store traits)
//!   - `ViewStore` (overall Store definition)
//!   - `BorrowStoreCol` (`Leaf` / `Step`): Holds address and size metadata for each column (`BIT_OFFSET`, `SLOT_COUNT`, `RangeNode`, and raw pointer getters).
//!   - `FetchRef` / `FetchMut` / `FetchView`: Traits that extract raw pointers from the `Store`.
//!   - `#[derive(ViewStore)]` also generates the target and extraction traits above so that a sub-store can be borrowed as a whole.
//!
//! ### 2. Creating Views from a Store
//! User calls: `store.run(fn)` / `store.borrow()` / `store.borrow_ref()` / `store.borrow_mut()`
//!
//! ```text
//! [1. Entry]        ViewStoreExt
//!      ↓
//! [2. Dispatcher]   Task (for run) / BorrowOutput (for borrow)
//!      ↓
//! [3. Access Spec]  BorrowAccessSpec<Store> (const ENTRIES: &[AccessNode])
//!                   Note: borrow_mut() merges into this via an adapter spec, BorrowMutSpec<M, Path>
//!      ↓
//! [4. Check Data]   AccessNode (wraps Store interval data: RangeNode::Span / Group)
//!      ↓
//! [5. Validator]    AssertNoConflict<Store, Spec> (checks conflicts via const OK: ())
//!      ↓
//! [6. Extraction]   FetchRef / FetchMut / FetchView -> Produces ViewRef / ViewMut / View
//! ```
//!
//! Note:
//! - When constructing a view from plain references via `ViewRef::new`, `ViewMut::new`, or `View::from`, these steps are skipped and the view is constructed directly.
//! - Because `#[view_fn]` only expands field bindings inside the function body, the function keeps its external signature and can be passed directly to `run(fn)`.
//!
//! ### 3. Direct Usage
//!
//! - `Deref` / `DerefMut` (for single-column views when the corresponding feature is enabled)
//! - `unpack()` / `reborrow()` / `as_view_ref()`
//! - `DumpFields` (for `Debug` formatting of `ViewRef` / `ViewMut`)
//! - `into_view()` / `as_view()` / `into_view_mut()` / `into_view_ref()` (type conversions)
//!
//! ### 4. Narrowing: `narrow` / `into_narrow` / `narrow_mut` / `narrow_ref`
//! From here on, views are extracted from an existing `View` rather than a `Store`. This splits into two routes depending on whether the source is a flat view or a mixed `View`.
//!
//! #### Route A: Extracting from `ViewRef` / `ViewMut` (Flat Extraction)
//! ```text
//! [1. Index Marker]      Idx<N> (single) / FieldIdxList (multiple): inferred into the user's `_`
//!      ↓
//! [2. Extraction Trait]  HasColRef / HasColMut -> ExtractRef / ExtractMut
//!      ↓
//! [3. Validator]         AssertUnique (rejects duplicates for ViewMut)
//! ```
//!
//! #### Route B: Extracting from a Mixed `View` (Hierarchical Path Extraction)
//! ```text
//! [1. Path Marker]       ViewStep<K, Tail> (single) / ViewPathList (multiple; holds PathTree)
//!      ↓
//! [2. Extraction Trait]  HasViewRefCol / HasViewMutCol -> Extract*FromView / ExtractView
//!      ↓
//! [3. Access Spec]       ViewNarrowAccess<Indices> (const ACCESS: &[PathAccessNode])
//!      ↓
//! [4. Validator]         AssertViewNarrow<Sub, Indices>
//!                        (narrow_mut(), where all elements are Mut, bypasses the access spec
//!                         and invokes AssertViewNarrowValid<Indices> directly)
//! ```
//!
//! ### 5. Splitting and Running: `split_view` / `into_split_view` / `run`
//! Redistributes a single view into separate `Mut`, `Ref`, and `View` targets.
//!
//! ```text
//! [1. Kind Marker]   TagMut / TagRef / TagView (indicates the requested view kind)
//! [2. Path Marker]   ViewPathList (collection of ViewSteps; holds PathTree)
//!      ↓
//! [3. Dispatcher]    ViewSplitOutput (for split_view) / ViewTask (for run)
//!      ↓
//! [4. Access Spec]   SplitAccessSpec (holds PathAccessNode)
//!      ↓
//! [5. Validator]     AssertSplitValid<Spec>
//! ```
//!
//! ### 6. Combining: `ViewGroupExt` / `with_ref` / `with_mut` / `with_view`
//! Preprocessing that bundles views from separate sources and feeds them into the pipeline in step 5.
//!
//! ```text
//! [1. Entry]          ViewGroupExt (tuples of 2–6 views) / with_* (value chain)
//!      ↓
//! [2. Binary Tree]    ViewPair<L, R> (combined into a left-associative binary tree)
//!      ↓
//! [3. Disambiguation] ViewStep<0, I> (left child) / ViewStep<1, I> (right child)
//!      ↓
//! [4. Merge]          Feeds into SplitAccessSpec -> AssertSplitValid from step 5
//! ```
//!
//! ### 7. Batch Traversal: `visit` / `try_visit` / `visit_mut` / `try_visit_mut`
//! (When the `visitor` feature is enabled)
//!
//! ```text
//! [User-implemented]    ViewRefVisitor / ViewMutVisitor / TryViewRefVisitor / TryViewMutVisitor
//!      ↓
//! [Recursive dispatch]  VisitRefPtrs / VisitMutPtrs
//!                       (Implemented on *const T / *mut T and tuples rather than original types
//!                        to avoid orphan rule conflicts)
//! ```
//!
//! ### Summary of Traits and Marker Types
//!
//! | Role | Borrowing from a Store (Offsets / Intervals) | Splitting from a View (Tree Paths) |
//! | :--- | :--- | :--- |
//! | Location / Path | `RangeNode` (`BIT_OFFSET`) | `PathTree` / `Idx` / `ViewStep` |
//! | Access entry data | `AccessNode` | `PathAccessNode` |
//! | Spec trait | `BorrowAccessSpec` / `BorrowMutSpec` | `ViewNarrowAccess` / `SplitAccessSpec` |
//! | Validator (`const OK`) | `AssertNoConflict` | `AssertViewNarrow` / `AssertViewNarrowValid` / `AssertSplitValid` |
//!
//! 1. **`*Target`**: Eligibility to be stored inside a view.
//! 2. **`Idx` / `ViewStep` / `Tag*`**: Location and kind markers inferred by the compiler into `_` (generally do not need to be written manually).
//! 3. **`*Spec` / `*Access`**: Specifications describing which targets are borrowed as `Mut` and which as `Ref`.
//! 4. **`Assert*`**: Gatekeepers that trigger `const OK: ()` at compile time to reject conflicts.
//!
//! ---
//!
//! ## Architecture Overview
//!
//! ### 1. Core Views and Type Conversions
//! `ViewRef` / `ViewMut` / `View` and `RefTarget` / `MutTarget` / `ViewTarget`
//!
//! Separates the inner values into a tuple of raw pointers while tracking variance and lifetimes via `PhantomData`. Provides `reborrow`, `Deref` (for single-column views), `Debug` formatting via `DumpFields` (`ViewRef`/`ViewMut`), and mixed views using `Mut<T>`/`Ref<T>` with `IntoViewElem` conversions.
//!
//! ### 2. Extraction
//! - Flat extraction (`ViewRef` / `ViewMut`): `HasColRef` / `HasColMut`, `ExtractRef` / `ExtractMut`, `Idx<N>`, and `FieldIdxList` -> `AssertUnique`.
//! - Hierarchical path extraction (`View`): `HasViewRefCol` / `HasViewMutCol`, `Extract*FromView` / `ExtractView`, `ViewStep<K, Tail>` / `ViewPathList`, and `ViewNarrowAccess` -> `AssertViewNarrow` / `AssertViewNarrowValid`.
//!
//! ### 3. Splitting and Execution
//! `ViewSplitOutput` / `ViewTask`, `TagMut` / `TagRef` / `TagView`, and `AssertSplitValid`
//!
//! Models Rust's shared/exclusive aliasing rules with `PathAccessNode`, while resolving type inference using pre-generated implementations and `for<'a> FnMut`.
//!
//! ### 4. Combining Multiple Views
//! `ViewPair<L, R>` and `ViewStep<0, I>` / `ViewStep<1, I>`
//!
//! Bundles arbitrary `ViewTarget`s into a left-associative binary tree (`ViewPair`), avoiding path collisions across distinct sources with `ViewStep` to combine views via `ViewGroupExt` (2–6 items, any order) or `with_ref` / `with_mut` / `with_view`.
//!
//! ### 5. Batch Traversal
//! `View*Visitor` / `TryView*Visitor` and `Visit*Ptrs`
//!
//! Implemented on raw pointers (`*const T` / `*mut T`) and their tuples to satisfy orphan rules and coherence, recursively traversing heterogeneous tuples, nested pairs, and `View` with early exit via `ControlFlow` (`VisitRefPtrs` is also implemented for `*mut T`).
//!
//! ### 6. Store and Interval Intersection Checking
//! `ViewStore` / `BorrowStoreCol` (`Leaf` / `Step`), `FetchRef` / `FetchMut` / `FetchView`, `Task` / `BorrowOutput`, and `AssertNoConflict`
//!
//! Prevents parent-child conflicts across arbitrarily nested `Store`s via interval intersection on `RangeNode::Span`, `Group`, and `AccessNode`, while maintaining Stacked Borrows soundness through a single parent pointer conversion combined with `col_ptr` (`&raw mut`) / `col_const_ptr` (`&raw const`).
//!
//! ### 7. User-Facing Macros
//! `view_cols!` / `impl_view_target!` / `impl_view_store!` / `view_store!`
//!
//! Generates NewType definitions, struct definitions, `BIT_OFFSET` calculations, and core trait implementations together.
//!
//! #### Proc-macro Version
//!
//! `#[derive(ViewCol)]` / `#[derive(ViewStore)]` / `#[view_fn]`
//!
//! ---
//!
//! ## Compile-Time Checks
//!
//! ### Comparison Table
//!
//! | Role | Borrowing from Store (`store.rs`) | Narrowing from View (`mixed_view.rs`) | Splitting / Running Views (`split.rs`) |
//! | :--- | :--- | :--- | :--- |
//! | Access spec (type listing accesses) | `BorrowAccessSpec<Store>` | `ViewNarrowAccess<Indices>` | `SplitAccessSpec` |
//! | Trigger (`const OK: ()`) | `AssertNoConflict<Store, Spec>` | `AssertViewNarrow<Sub, Indices>` | `AssertSplitValid<Spec>` |
//! | Verification data | `AccessNode` (Store interval `RangeNode`) | `PathAccessNode` (View path `PathTree`) | `PathAccessNode` (View path `PathTree`) |
//! | Single-call all-`Mut` methods | `BorrowMutSpec<M, Path>`<br>(for `store.borrow_mut()`) | `AssertViewNarrowValid<Indices>`<br>(for `view.narrow_mut()`) | (None) |
//!
//! - When borrowing from a `Store`: `BorrowAccessSpec` (or `BorrowMutSpec`) -> `AssertNoConflict::OK`
//! - When calling `narrow` on a `View` (allowing mixed `Mut`/`Ref`): `ViewNarrowAccess` -> `AssertViewNarrow::OK`
//! - When calling `narrow_mut` on a `View` (all `Mut`): `ViewPathList` -> `AssertViewNarrowValid::OK`
//! - When calling `split_view` / `run` on a `View`: `SplitAccessSpec` -> `AssertSplitValid::OK`
//!
//! ### Role of Each Component
//!
//! #### `BorrowAccessSpec` ≈ `ViewNarrowAccess` (Access Spec Traits)
//!
//! Both are interface traits that pass a constant slice to the compiler specifying which targets are borrowed as `Mut` (`true`) and which as `Ref` (`false`).
//!
//! - `BorrowAccessSpec`: Defines `const ENTRIES: &'static [AccessNode]` (`Task` and `BorrowOutput` return a type implementing this as `type Spec`).
//! - `ViewNarrowAccess`: Defines `const ACCESS: &'static [PathAccessNode]` (implemented directly on `Sub` since it consists of `Mut<...>` / `Ref<...>`).
//!
//! #### `AssertNoConflict` ≈ `AssertViewNarrow` (Check Triggers)
//!
//! Both are empty structs holding `PhantomData` that evaluate a `const fn` conflict check inside `pub const OK: () = ...`.
//!
//! - `AssertNoConflict`: Evaluates `assert_no_access_conflicts(Spec::ENTRIES)`.
//! - `AssertViewNarrow`: Evaluates `assert_no_path_access_conflicts(Sub::ACCESS)`.
//!
//! #### Different Approaches Between `BorrowMutSpec` and `AssertViewNarrowValid`
//!
//! Although both serve single-call methods that return only `ViewMut`, they feed into the checker differently:
//!
//! - `BorrowMutSpec<M, Path>` (for `store.borrow_mut()`): Adapter approach
//!   - `borrow_mut` calls `FetchMut` directly, but `FetchMut` itself only has `M::RANGES` (an array of ranges without `true`/`false` labels).
//!   - Therefore, `BorrowMutSpec` acts as an adapter spec that wraps it in `AccessNode::Group(M::RANGES, true)` with a `true` (`Mut`) label, routing it into the general `AssertNoConflict` pipeline.
//! - `AssertViewNarrowValid<Indices>` (for `view.narrow_mut()`): Shortcut approach
//!   - In contrast, `narrow_mut` does not construct an adapter spec like `PathAccessNode::Group(Indices::TREES, true)` to join `AssertViewNarrow`; instead, it uses a dedicated trigger `AssertViewNarrowValid` to invoke `assert_path_list_internal_disjoint(Indices::TREES)` directly.
//!
//! Internally, `BorrowMutSpec` also goes through `assert_access_node_internal` to make a single call to `assert_group_internal_disjoint(M::RANGES)`, so it performs essentially the same check as `AssertViewNarrowValid`.
//!
//! Historically, `store.rs` consolidated all Store checks into `AssertNoConflict` by introducing the adapter type (`BorrowMutSpec`), whereas `mixed_view.rs`—added later—took a shortcut because `narrow_mut` is always mutable and calling `disjoint` directly avoids an extra type.
//!
//! ---
//!
//! ## Pre-generated Code
//! See the [generated module](crate::generated).

#[macro_use]
mod inner_macros;

mod index;
mod mixed_view;
mod narrow;
mod pair_split;
mod split;
mod store;
mod store_macros;
mod view_macros;

#[cfg(feature = "visitor")]
mod visit;

// cargo xtask codegen で全ファイルを生成
// cargo xtask codegen --check で差分がないかのチェック
/// `view-N` feature フラグで N 連タプルまで、`args-N` feature フラグで N 引数・分割までの事前生成実装を有効化。
///
/// ## `view_target_*.rs`
///
/// - タプルへの [`RefTarget`], [`MutTarget`], [`ViewTarget`](crate::mixed_view::ViewTarget) の実装。
/// - 入れ子可。
///   - `impl<P0: ViewTarget, P1: ViewTarget> ViewTarget for (P0, P1)` により、
///     `((Mut<A>, Ref<B>), Ref<C>)` のような任意の深さのネストもそのまま `ViewTarget` になる。
/// - `IntoViewElem<'a>`
///   - 各タプルサイズに1個の `From` 実装で `(&mut, &)` 混在の型推論を解決。
/// - [`ViewRef::new`], [`ViewMut::new`], [`View::new`](crate::mixed_view::View::new) は逆推論が失敗しやすいため `From` を実装する。
///   ただし、`From` は入れ子は許可せず、フラットなタプルから作る専用ルートとする。
///   - `IntoViewElem<'a>` は `MutPtrs = *mut T` / `ConstPtrs = *const T`（単体カラム）にしか実装されていないため、
///     `ViewRef` / `ViewMut` と同じく `View::from(...)` も入れ子不可のフラット専用。
///     呼び出し時点で `&mut` と `&` の非重複を借用チェッカーが保証しているため、`Self::from_ptrs` は安全。
/// - `unsafe { Self::from_ptrs(...) }`
///   - トレイト境界で `ConstPtrs = *const P0` とは縛っているものの、
///     `P0::Refs<'a>` が `&'a P0` であることまではトレイト境界で縛っていない。
///     もし `new` を呼ぶと型が一致するか保証できないと怒られる。
///   - [`ViewMut`] の方で `From<(&'a mut P0, &'a mut P1)>` を受け取るとき、
///     `refs.0` と `refs.1` が同じ変数への可変参照ではないことは、関数に渡される時点で借用チェッカーがすでに保証済みなので、
///     この `unsafe` は安全が保証されている。
///
/// ---
///
/// ## `narrow_*.rs`
///
/// ### `View` の階層パス抽出（`HasView*Col` / `ExtractView` / `ViewNarrowAccess`）
///
/// - 親が `View<'_, Mut<Pos>>`（タプル外）のとき
///   - `Mut<Pos>` の中の `Pos` は `HasColRef<Pos, Idx<0>>` を持つため、
///     パスはそのまま `Idx<0>`（`PathNode::Leaf(0)`）になる。
/// - 親が `View<'_, (Mut<Pos>, Ref<Vel>)>`（タプル内）のとき
///   - `(P0, P1)` に対して生成された `HasViewRefCol<Col, ViewStep<0, I>>` が反応するため、
///     パスは `ViewStep<0, Idx<0>>`（`Step(0, &Leaf(0))`）になる。
/// - 親が `View<'_, ((Mut<Pos>, Ref<Vel>), Mut<(Hp, Mp)>)>`（任意の深さのネスト）のとき
///   - `Pos` -> `ViewStep<0, ViewStep<0, Idx<0>>>`
///   - `Vel` -> `ViewStep<0, ViewStep<1, Idx<0>>>`
///   - `Mp` -> `ViewStep<1, Idx<1>>`
///     （`Mut<(Hp, Mp)>` 自身が `(Hp, Mp)` 内で `Idx<1>` を解決し、外側タプルが `ViewStep<1, ...>` を被せる）
///
/// #### `ExtractView` と `ViewNarrowAccess` の対称性
///
/// - 実行時:
///   ```ignore
///   impl<From, S0, S1, I0, I1> ExtractView<From, (I0, I1)> for (S0, S1)
///   ```
///   `S0` と `S1` のそれぞれに対して `ExtractView` を再帰呼び出しし、ポインタタプル `(ptr0, ptr1)` を組み立てる。
///
/// - コンパイル時チェック:
///   ```ignore
///   impl<S0, S1, I0, I1> ViewNarrowAccess<(I0, I1)> for (S0, S1)
///   ```
///   `S0` と `S1` の `ACCESS` をそれぞれ `PathAccessNode::List` で包んでネスト木を作る。
///
/// ### `ViewRef` / `ViewMut` のフラット抽出（`HasCol*` / `Extract*` / `FieldIdxList`）
///
/// 親の可変ビューが `ViewMut<'a, (Pos, Vel, Hp)>` だとして、そこから `narrow::<(Hp, Pos), _>()` を呼んだとする。
///
/// 1: `(Hp, Pos)` は2要素タプル。
///
/// `ExtractMut<From, Indices> for (S0, S1)` の実装にマッチする。
///
/// ```ignore
/// impl<From, S0, S1, I0, I1> ExtractMut<From, (I0, I1)> for (S0, S1)
/// where
///     From: MutTarget + HasColMut<S0, I0> + HasColMut<S1, I1>,
///     ...
/// ```
///
/// これにより当てはめるべき変数が決まる。
/// - `From` = `(Pos, Vel, Hp)`
/// - `S0` = `Hp`
/// - `S1` = `Pos`
/// - `Indices` = `(I0, I1)`
///
/// 2: 親 `(Pos, Vel, Hp)` の中で `Hp` と `Pos` は何番目か。
///
/// `where` 句の `From: HasColMut<Hp, I0> + HasColMut<Pos, I1>` を解くために、3要素タプル用の `HasColMut` を探す。
/// - `(Pos, Vel, Hp)` は `Idx<2>` に `Hp` を持っている -> `I0` = `Idx<2>`
/// - `(Pos, Vel, Hp)` は `Idx<0>` に `Pos` を持っている -> `I1` = `Idx<0>`
///
/// **Note**:
/// もし親に `Pos` が含まれていなければ、該当する `HasColMut` が見つからずコンパイルエラー。
/// また、親が `(Pos, Pos, Hp)` のように同じ型が2個あると、`Idx<0>` か `Idx<1>` か一意に決まらないためコンパイルエラー。
///
/// 3: インデックスに重複はないか。
///
/// `Indices` が `(Idx<2>, Idx<0>)` と確定したので次にこの実装が呼ばれる。
///
/// ```ignore
/// impl<I0: FieldIdx, I1: FieldIdx> FieldIdxList for (I0, I1) {
///     const POSITIONS: &'static [usize] = &[I0::POS, I1::POS];
/// }
/// ```
///
/// `POSITIONS` = `&[2, 0]` が出来上がり、
/// [`AssertUnique`](crate::index::AssertUnique) がコンパイル時に走って重複をチェック。
///
/// 4: ポインタを取り出して合体。
///
/// 最後に `extract_mut_ptrs` が呼ばれる。
///
/// ```ignore
/// (
///     <From as HasColMut<Hp, Idx<2>>>::get_mut_ptrs(ptrs),  // -> ptrs.2
///     <From as HasColMut<Pos, Idx<0>>>::get_mut_ptrs(ptrs), // -> ptrs.0
/// )
/// ```
///
/// 結果、`(ptrs.2, ptrs.0)` だけが入った新しい `ViewMut<'_, (Hp, Pos)>` が完成する。
///
/// **Note**:
/// - 完全修飾構文: 将来 `From` が別トレイトで同名メソッドを持っていても衝突しないよう `<From as HasColRef<S0, I0>>::get_ref_ptrs(ptrs)` と書く。
/// - 入れ子タプルが入っていても安全が保たれる理由:
///   `HasColMut<P0, Idx<0>>` は親タプルの1階層目の要素だけを見ている（`P0` の内側までは潜らない）。
///   `((A, B), C)` のような入れ子から `A` 単体を抜き出すことはできず、抜き出せるのはトップレベルの `(A, B)` 塊か `C` だけ。
///   これにより、外側の `(A, B)` と内側の `A` を同時に抜き出して `usize` の位置比較をすり抜ける抜け道も構造上防がれている。
///   （階層貫通したい場合は `View` の `ViewStep` + `PathAccessNode` を使う）
///
/// ---
///
/// ## `view_splits_*.rs`
///
/// `ViewMut` / `ViewRef` / `View` すべてに共通して使われる統一分割・実行エンジン（`args-1`, `args-2`, `args-4`, `args-6` ごとに生成）。
///
/// `TagMut` / `TagRef` / `TagView` のすべての組み合わせを総当たりで事前生成（3のN乗通り）。
/// もし間に共通のジェネリックトレイトを挟むと、利用者が `view.run(|a: ViewMut<Pos>, b: View<(Mut<Vel>, Ref<Hp>)>| { ... })` と書いたとき、コンパイラがクロージャ引数から `T0` や `T1` を逆算できない可能性があるため、具体型シグネチャで展開している。
///
/// `SplitAccessSpec` はコンパイル時定数（`const ENTRIES: &'static [PathAccessNode]`）であり、1パターンごとにリテラル配列で定義される：
///
/// ```ignore
/// // TagMut / TagRef の場合: I0 のパス群に true / false を貼る
/// PathAccessNode::Group(<I0 as ViewPathList>::TREES, true),
/// PathAccessNode::Group(<I0 as ViewPathList>::TREES, false),
///
/// // TagView の場合: ViewNarrowAccess に構築済みのツリーをそのまま List で包む
/// PathAccessNode::List(<T0 as ViewNarrowAccess<I0>>::ACCESS),
/// ```
///
/// `TagView<T0>` が受け取る `View<'a, T0>` は、内部自体に `Mut` と `Ref` が混在している可能性がある（例: `View<(Mut<A>, Mut<A>)>` のような不正な型や `View<(Mut<A>, Ref<B>)>`）。
/// `ViewNarrowAccess` の木を丸ごと `PathAccessNode::List` として差し込むことで、1つの `View` 引数内部の重複チェックと、他の `ViewMut`/`ViewRef`/`View` 引数との間の衝突チェックの両方を同じ1回の [`AssertSplitValid`](crate::split::AssertSplitValid) で検証する。
///
/// どのパターンも必ず次の3つが1セットになっている：
///
/// 1: `SplitAccessSpec`
/// - `((TagMut<T0>, TagView<T1>), (I0, I1))` のようなタグタプルとインデックスタプルのペア型に対して実装。
///
/// 2: `ViewTask` (`run` 用)
/// - クロージャ引数のパターン（`Marker`）から同じ `Spec` 型を指定して紐づけ、`ptrs` から各引数を切り出して `self(arg0, arg1, ...)` を呼ぶ。
///
/// 3: `ViewSplitOutput` (`split_view` / `into_split_view` 用)
/// - 戻り値型（`(ViewMut<'a, T0>, View<'a, T1>)` 等）から同じ `Spec` 型を指定して紐づけ、切り出したタプルを返す。
///
/// **Note**:
/// - **1要素版**: `(ViewMut<'a, T0>,)`（1要素タプル）ではなく素の `ViewMut<'a, T0>` / `ViewRef<'a, T0>` / `View<'a, T0>` に対して実装しているため、`let pos: ViewMut<Pos> = view_mut.split_view();` のようにタプルなしでも受け取れる。
/// - **`ViewRef` の分割**: 不変参照同士の重複は `false` 同士になるため `AssertSplitValid` を問題なく通過し、`ViewMut` と同じ `.split_view()` / `.run()` の操作感で統一されている（誤って `ViewRef` から `ViewMut` を抜こうとした場合は `Ref<T>` が `HasViewMutCol` を持たないため型エラーになる）。
/// - **`ViewTask` の `for<'a> FnMut(...) -> Out`（HRTB）**:
///   渡される関数 `F` はどんなに短いライフタイム `'a` を渡されても動く必要があるため、クロージャ内で受け取ったビューを外の変数へ保存して持ち逃げする行為がコンパイル時に防止される。また、`fn update(pos: ViewMut<Pos>, vel: ViewRef<Vel>)` のようにライフタイム省略した関数もそのまま渡せる。
/// - **`TagMut<T0>` 等に `T0` が入っている理由**:
///   `SplitAccessSpec` の中では `T0` を使わないが、`ViewTask<From, (TagMut<T0>,), (I0,), Out>` の `impl` 宣言において、型パラメータ `T0` がトレイトの引数リスト内に登場しないと、使われていない型パラメータとしてコンパイルエラーになるため、`Marker` 内に保持している。
///
/// ---
///
/// ## `view_groups_*.rs`
///
/// `ViewMut` / `ViewRef` / `View` を2〜6個・順不同で束ねたタプルに対する [`ViewGroupExt`](crate::pair_split::ViewGroupExt) 実装（3のN乗通り）。
/// 3個以上のタプル `(v0, v1, v2)` は左結合の二分木 `ViewPair<ViewPair<T0, T1>, T2>` として組み立てられる。
///
/// | 要素の種類 | タプル内の受け取り方 | `where` 句の寿命制約 | 理由 |
/// | :--- | :--- | :--- | :--- |
/// | `ViewMut` | `&'out mut ViewMut<'l, T>` | なし | `&'out mut` を書いた時点で、Rust が中身の寿命 `'l` は参照自身の寿命 `'out` より長い（`'l: 'out`）と自動保証するため |
/// | `View` | `&'out mut View<'l, T>` | なし | 同上（`View` も `!Copy` で可変要素を含み得るため `&mut` でロックする） |
/// | `ViewRef` | `ViewRef<'l, T>` | `'l: 'out` 必須 | `Copy` のため `&` なしで渡せて書きやすい反面、明示的に `'l: 'out` と縛らないと、元の参照が死んだ後も `'out` が生きる危険があるため |
///
/// - `&'out mut ViewMut` と `&'out mut View` を渡すことで、`split_view()` の返り値が生きている `'out` の期間中、元の変数は借用チェッカーによって凍結され、使い終わった後にまた再利用できる。また同じ `ViewMut` を2回タプルに入れるミスも借用チェッカーが即座に止める。
/// - `ViewGroupExt::run` が呼ぶ `ViewTask` は `F: for<'a> FnMut(...) -> Out`（HRTB）を要求するため、戻り値 `Out` に `'a` を含むビューを逃がすことはできない。一方 `split_view` は `ViewSplitOutput<'out, ...>` を返し、`'out` が元のビューの借用寿命と完全に紐づいているため安全に外へ持ち出せる。
/// - `&mut` で一時借りするのではなく、元のビューを消費して元の寿命のまま合体させたいときは `view_mut_a.with_ref(view_ref_b).into_split_view()` を使う。
///
/// ```ignore
/// // ViewMut / View には &mut を付け、ViewRef はそのまま渡す
/// (&mut view_mut_a, view_ref_b).run(|mut a, b| {
///     ...
/// });
///
/// // 終わったあとも view_mut_a と view_ref_b はまだ生きているので続けて使える
/// let (x, y): (ViewMut<Pos>, ViewRef<Vel>) = (&mut view_mut_a, view_ref_b).split_view();
/// ```
///
/// ---
///
/// ## `tasks_*.rs`
///
/// `view_splits_*.rs` と完全に鏡合わせの構造を持つ、Store 用の実行・借用エンジン（$3^N$ 展開）。
///
/// - `SplitAccessSpec` (`PathAccessNode`) <-> `BorrowAccessSpec<Store>` (`AccessNode`)
/// - `ViewTask` / `ViewSplitOutput` <-> `Task` / `BorrowOutput`
/// - `TagView<T>` では `AccessNode::List(<T as FetchView<Store, P>>::ACCESSES)` を差し込むことで、`store.run()` / `store.borrow()` でも `View<(Mut<A>, Ref<B>)>` をシームレスに扱える。
/// - 1引数版では `(View<'a, T0>,)` ではなく素の `View<'a, T0>` / `ViewMut<'a, T0>` / `ViewRef<'a, T0>` に対して `BorrowOutput` を実装しているため、`let v: View<(Mut<Pos>, Ref<Vel>)> = store.borrow();` がタプルなしでそのまま書ける。
///
/// | 役割 | `View::split_view` / `run` 版 | `ViewStore::borrow` / `run` 版（`ViewStore`） |
/// | :--- | :--- | :--- |
/// | 取り出す道具 | `ExtractMutFromView` / `ExtractRefFromView` / `ExtractView` | `FetchMut` / `FetchRef` / `FetchView` |
/// | 場所の型 | `I0`（`Idx<N>` / `ViewStep<K, Tail>`） | `P0`（`Leaf` / `Step<FIELD_IDX, Tail>`） |
/// | 申請書 | `SplitAccessSpec`（`PathAccessNode` 配列） | `BorrowAccessSpec<Store>`（`AccessNode` 配列） |
///
/// **Note**:
/// ```ignore
/// let ptr = ::core::ptr::from_mut(store);
/// self(
///     unsafe { ViewMut::from_ptrs(<T0 as FetchMut<Store, P0>>::fetch_mut_ptrs(ptr)) },
///     unsafe { ViewRef::from_ptrs(<T1 as FetchRef<Store, P1>>::fetch_ref_ptrs(ptr.cast_const())) },
/// )
/// ```
/// もし引数の位置で毎回 `from_mut(store)` を2回呼んでしまうと、2回目の `from_mut(store)` のタイミングで `store: &mut Store` がもう一度使われたとみなされ、1回目に作ったポインタのアクセス権が取り消されて未定義動作になる。最初に1回だけ `let ptr` に変換してから配ることで健全性を維持している。
///
/// ---
///
/// ## `fetch_*.rs`
///
/// - `FetchRef` (`*const Store`): `RangeNode::Group(T0::RANGES)` で範囲をネスト（`ViewRef<((A, B), C)>` 対応）
/// - `FetchMut` (`*mut Store`): 同じく `RangeNode::Group(T0::RANGES)` で範囲をネスト（`ViewMut<((A, B), C)>` 対応）
/// - `FetchView` (`*mut Store`): `AccessNode::List(T0::ACCESSES)` で `Mut`/`Ref` 混在のツリーをネスト（`View<((Mut<A>, Ref<B>), C)>` 対応）
///
/// `RangeNode::Group` がどう繋がっているか:
/// ```ignore
/// const RANGES: &'static [RangeNode] = &[
///     RangeNode::Group(T0::RANGES),
///     RangeNode::Group(T1::RANGES),
/// ];
/// ```
/// - `T0` が単体カラム `Pos` なら `Group(&[Span(0, 1)])`
/// - `T0` がさらにタプル `(Pos, Vel)` なら `Group(&[Group(&[Span(0, 1)]), Group(&[Span(1, 1)])])`
///
/// `Group` で包んで木構造にしてそのまま渡すことで、深くネストしたタプル `ViewMut<((Pos, Vel), Hp)>` でも `store.borrow()` / `store.run()` できるようになっている。
///
/// ---
///
/// ## `visit_*.rs`（`visitor` フラグ有効時）
///
/// 入れ子のタプル（`ViewPair` やネストビュー）も自動で潜る。
///
/// ```ignore
/// impl<P0: VisitRefPtrs<V>, P1: VisitRefPtrs<V>, V: ?Sized> VisitRefPtrs<V> for (P0, P1)
/// ```
///
/// `P0: *const ...` ではなく `P0: VisitRefPtrs<V>`（再帰的）になっているため、以下のどれに対しても深さ優先（左から順番）ですべての末端ポインタを自動走査する。
/// - フラットなタプル `(*const A, *const B)` や混在タプル `(*mut A, *const B)`
/// - 入れ子のタプル `((*const A, *const B), *const C)`
/// - 空タプルを含む `(*const A, ())`
///
/// `try_visit_*` の方では、`P0` で `Break(b)` が返ってきた瞬間に `P1` 以降を一切実行せずに即 `return` している。
/// `?` 演算子と同じ動作だが、自動生成コードのため `Try` トレイト解決を省いて明示的に `if let ControlFlow::Break(b)` で展開している。
pub mod generated;

extern crate self as michiu_view;

#[cfg(feature = "macros")]
pub use michiu_view_macros::*;

#[doc(hidden)]
pub mod __private {
    pub use crate::{
        __if_visitor,
        index::{AssertUnique, FieldIdx, FieldIdxList, assert_unique_positions},
        mixed_view::{
            AccessNode, AssertViewNarrow, AssertViewNarrowValid, IntoViewElem, PathAccessNode,
            PathNode, PathTree, ViewNarrowAccess, ViewPath, ViewPathList,
            assert_no_access_conflicts, assert_no_path_access_conflicts,
        },
        pair_split::ViewPair,
        prelude::*,
        private::Sealed,
        split::{
            AssertSplitValid, SplitAccessSpec, TagMut, TagRef, TagView, ViewSplitOutput, ViewTask,
        },
        store::{AssertNoConflict, BorrowAccessSpec, BorrowOutput, Task},
    };

    #[cfg(feature = "visitor")]
    pub use crate::visit::{TryVisitMutPtrs, TryVisitRefPtrs, VisitMutPtrs, VisitRefPtrs};

    pub use core::marker::PhantomData;
}

#[doc(hidden)]
#[macro_export]
#[cfg(feature = "visitor")]
macro_rules! __if_visitor {
    ($($tt:tt)*) => { $($tt)* };
}
#[doc(hidden)]
#[macro_export]
#[cfg(not(feature = "visitor"))]
macro_rules! __if_visitor {
    ($($tt:tt)*) => {};
}

pub mod prelude {
    pub use crate::{
        MutTarget, RefTarget, ViewMut, ViewRef, borrow_mut, borrow_ref, impl_view_store,
        impl_view_target,
        index::Idx,
        mixed_view::{
            ExtractMutFromView, ExtractRefFromView, ExtractView, FetchView, HasViewMutCol,
            HasViewRefCol, Mut, Ref, View, ViewStep, ViewTarget,
        },
        muts,
        narrow::{ExtractMut, ExtractRef, HasColMut, HasColRef},
        pair_split::ViewGroupExt,
        refs,
        store::{
            BorrowStoreCol, FetchMut, FetchRef, Leaf, RangeNode, Step, ViewStore, ViewStoreExt,
        },
        view_cols, view_store,
    };

    #[cfg(feature = "visitor")]
    pub use crate::visit::{TryViewMutVisitor, TryViewRefVisitor, ViewMutVisitor, ViewRefVisitor};
}

use std::{fmt, marker::PhantomData};

/// 読み取り専用ビュー。[`RefTarget`] を実装している型しか入れられない。
/// `'a` に対して共変であり、中身に関わらず常に `Copy`
///
/// 長いライフタイムの `ViewRef<'long, T>` を、
/// 短いライフタイムの `ViewRef<'short, T>` が欲しい場所にそのまま渡せる（普通の `&'a T` と同じ）
///
/// `ViewRef<'a, (A, B, C)>` ＝ 実質 `(&'a A, &'a B, &'a C)` のこと
pub struct ViewRef<'a, T: RefTarget> {
    pub(crate) ptrs: T::ConstPtrs,
    // あたかも `&'a T` を実際に持っているかのように扱う。
    // `'a` の管理は `PhantomData` に任せ、使う瞬間だけ生ポインタを本物の参照タプルに戻して取り出す。
    _marker: PhantomData<&'a T>,
}

/// 可変ビュー。[`MutTarget`] を実装している型しか入れられない。
/// `'a` に対して共変、`T` に対して不変（`&'a mut T` と同じ）であり、`Copy` ではない。もし `T` の中にライフタイムが含まれていても勝手な伸縮を許さない。
///
/// `ViewMut<'a, (A, B)>` ＝ 実質 `(&'a mut A, &'a mut B)` のこと
pub struct ViewMut<'a, T: MutTarget> {
    pub(crate) ptrs: T::MutPtrs,
    // あたかも `&'a mut T` を実際に持っているかのように扱う
    // `'a` の管理は `PhantomData` に任せ、使う瞬間だけ生ポインタを本物の可変参照タプルに戻して取り出す。
    _marker: PhantomData<&'a mut T>,
}

// 標準の &'a T と &'a mut T と同じ Send / Sync ルール
// 生ポインタ *const / *mut をフィールドに含むと、Rust は安全側に倒してその構造体を自動で !Send かつ !Sync にするため、
// 標準の参照と同じ規則を手動で復元する。
// 中身の `T` がスレッドセーフなら、`&T` や `&mut T` と同じルールでスレッドを跨げる。
unsafe impl<T: RefTarget + Sync> Send for ViewRef<'_, T> {}
unsafe impl<T: RefTarget + Sync> Sync for ViewRef<'_, T> {}
unsafe impl<T: MutTarget + Send> Send for ViewMut<'_, T> {}
unsafe impl<T: MutTarget + Sync> Sync for ViewMut<'_, T> {}

// ============================================================================
// ターゲットトレイト
// 単体カラム、およびタプルに対して実装される
// ============================================================================

mod private {
    pub trait Sealed {}
}
impl private::Sealed for () {}

/// `ViewRef` の型パラメータとして指定可能なターゲット。
///
/// | `T`（論理上の型） | `T::ConstPtrs`（内部ポインタ） | `T::Refs<'a>`（表に出る参照） |
/// | :---: | :---: | :---: |
/// | `Position`（単体） | `*const Position` | `&'a Position` |
/// | `(Position, Velocity)` | `(*const Position, *const Velocity)` | `(&'a Position, &'a Velocity)` |
/// | `()`（空タプル） | `()` | `()` |
///
/// # Safety
/// 渡されるポインタ群が有効であり、`'a` の期間中エイリアス規約（Shared）を満たすこと。
///
/// ## `unsafe` と `+ private::Sealed` の理由
/// 外部クレートが手書きで `impl RefTarget for Foo` を書いて `refs_to_ptrs` から不正なポインタを返すと、
/// ユーザー側に `unsafe` ブロックを書かせずに safe Rust の範囲内で UB を踏める状態になるため。
pub unsafe trait RefTarget: Sized + private::Sealed {
    /// 内部で保持する `*const` ポインタ（またはそのタプル）。ライフタイムを持たない。
    type ConstPtrs: Copy;
    // 参照型 &'a T が有効であるためには、参照先 T が、参照のライフタイム 'a よりも長く生きていることが絶対条件
    /// `unpack()` で返される実際の参照（またはそのタプル）。
    type Refs<'a>
    where
        Self: 'a; // 元の型 `T` 自身が `'a` より長生きでないとダメ

    /// # Safety
    /// 渡されるポインタ群が有効であり、`'a` の期間中エイリアス規約（Shared）を満たすこと。
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a>;

    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs;
}

/// `ViewMut` の型パラメータとして指定可能なターゲット。
/// 可変アクセスできるものは不変アクセスも可能なため `RefTarget` を継承する。
///
/// | `T`（論理上の型） | `T::MutPtrs`（内部ポインタ） | `T::MutRefs<'a>`（表に出る可変参照） |
/// | :---: | :---: | :---: |
/// | `Position`（単体） | `*mut Position` | `&'a mut Position` |
/// | `(Position, Velocity)` | `(*mut Position, *mut Velocity)` | `(&'a mut Position, &'a mut Velocity)` |
/// | `()`（空タプル） | `()` | `()` |
///
///  # Safety
/// 渡されるポインタ群が有効であり、互いに重複せず、`'a` の期間中排他（Exclusive）であること。
///
/// ## `unsafe` と `+ private::Sealed` の理由
/// [`RefTarget`] を参照。
pub unsafe trait MutTarget: RefTarget {
    /// 内部で保持する `*mut` ポインタ（またはそのタプル）。ライフタイムを持たない。
    type MutPtrs: Copy;
    /// `unpack()` で返される実際の可変参照（またはそのタプル）。
    type MutRefs<'a>
    where
        Self: 'a;

    /// # Safety
    /// 渡されるポインタ群が有効であり、互いに重複せず、`'a` の期間中排他（Exclusive）であること。
    unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a>;

    fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs;

    // `(*mut A, *mut B)` を `(*const A, *const B)` に変換する
    fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs;
}

// ============================================================================
// ViewRef / ViewMut のメソッド群
// ============================================================================
impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// 通常の参照（または参照タプル）からポインタに変換して `ViewRef` を構築する。
    #[inline(always)]
    #[must_use]
    pub fn new(refs: T::Refs<'a>) -> Self {
        Self {
            ptrs: T::refs_to_ptrs(refs),
            _marker: PhantomData,
        }
    }

    /// 内部用コンストラクタ（`SplitBorrow` や `#[derive(ViewStore)]` から呼ばれる）。
    ///
    /// # Safety
    /// ポインタ群が `'a` の間有効かつ不変借用ルールを満たしていること。
    #[inline(always)]
    #[must_use]
    pub unsafe fn from_ptrs(ptrs: T::ConstPtrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// 内部ポインタを取り出す（`narrow` や `#[view_fn]` 内部用）。
    #[inline(always)]
    #[must_use]
    pub fn as_ptrs(self) -> T::ConstPtrs {
        self.ptrs
    }

    /// ポインタを参照 `(&a, &b)`（または参照タプル） へ展開する。
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let vec = TestVec(Vec::new());
    /// let hset = TestHashSet(HashSet::new());
    ///
    /// let ref = ViewRef::from((&vec, &hset));
    ///
    /// let (vec_ref, hset_ref) = ref.unpack();
    /// ```
    #[inline(always)]
    #[must_use]
    pub fn unpack(self) -> T::Refs<'a> {
        unsafe { T::ptrs_to_refs(self.ptrs) }
    }

    // ViewRef はそもそも不変参照しか作れず Copy なので、親の寿命 'a のまま &'a C を外へ持ち出してもエイリアシング規約に違反しない。
    /// `ViewRef` から特定の1カラムへの参照を直接取得する
    #[inline(always)]
    #[must_use]
    pub fn view<C, I>(&self) -> &'a C
    where
        C: __private::ExtractRef<T, I> + RefTarget<ConstPtrs = *const C>,
    {
        unsafe { &*C::extract_ref_ptrs(self.ptrs) }
    }
}

// ============================================================================
// ViewMut
// ============================================================================

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// 通常の可変参照（または可変参照タプル）からポインタに変換して `ViewMut` を構築する。
    #[inline(always)]
    #[must_use]
    pub fn new(refs: T::MutRefs<'a>) -> Self {
        Self {
            ptrs: T::mut_refs_to_ptrs(refs),
            _marker: PhantomData,
        }
    }

    /// 内部用コンストラクタ（`SplitBorrow` や `#[derive(ViewStore)]` から呼ばれる）。
    ///
    /// # Safety
    /// ポインタ群が `'a` の間有効かつ互いに重複しない排他借用ルールを満たしていること。
    #[inline(always)]
    #[must_use]
    pub unsafe fn from_ptrs(ptrs: T::MutPtrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// ポインタを可変参照 `(&mut a, &mut b)`（または可変参照タプル） へ消費して展開する。
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let mut vec = TestVec(Vec::new());
    /// let mut hset = TestHashSet(HashSet::new());
    ///
    /// let target = ViewMut::from((&mut vec, &mut hset));
    ///
    /// let (vec_mut, hset_mut) = target.unpack();
    #[inline(always)]
    #[must_use]
    pub fn unpack(self) -> T::MutRefs<'a> {
        unsafe { T::ptrs_to_mut_refs(self.ptrs) }
    }

    /// ループ内やコールバック内で、消費せずに短いライフタイムで再借用する。
    ///
    /// `&mut self` を受け取り、その借用が続いている短い期間（`'_`）だけ有効な新しい `ViewMut` を作る。
    ///
    /// 元の `ViewMut` は `&mut self` でロックされているので、新しい `ViewMut` が使い終わるまで元の `ViewMut` には触れない。
    #[inline(always)]
    #[must_use]
    pub fn reborrow(&mut self) -> ViewMut<'_, T> {
        // &mut self を借りている間のみ有効な短い寿命の ViewMut を返すため排他性は維持される
        ViewMut {
            ptrs: self.ptrs,
            _marker: PhantomData,
        }
    }

    /// `&self` で借りている間だけ読み取り専用の `ViewRef` に変換する。
    #[inline(always)]
    #[must_use]
    pub fn as_view_ref(&self) -> ViewRef<'_, T> {
        ViewRef {
            ptrs: T::mut_to_const_ptrs(self.ptrs),
            _marker: PhantomData,
        }
    }

    // もしここで &'a C を返してしまうと、その参照を握ったまま直後に view_mut.view_mut() を呼べてしまい、
    // 同じメモリへの &C と &mut C が同時に存在する未定義動作になる。
    /// ViewMut から特定の1カラムへの不変参照を直接取得する。
    #[inline(always)]
    #[must_use]
    pub fn view<C, I>(&self) -> &C
    where
        C: __private::ExtractRef<T, I> + RefTarget<ConstPtrs = *const C>,
    {
        unsafe { &*C::extract_ref_ptrs(T::mut_to_const_ptrs(self.ptrs)) }
    }

    /// ViewMut から特定の1カラムへの可変参照を直接取得する。
    #[inline(always)]
    #[must_use]
    pub fn view_mut<C, I>(&mut self) -> &mut C
    where
        C: __private::ExtractMut<T, I> + MutTarget<MutPtrs = *mut C>,
        I: index::FieldIdxList,
    {
        unsafe { &mut *C::extract_mut_ptrs(self.ptrs) }
    }
}

// ============================================================================
// Copy / Clone
// ============================================================================

// ViewRef は参照（ポインタ）のみを持つため無条件で Copy / Clone
// #[derive(Copy, Clone)] を使ってしまうと、コンパイラが勝手に不要なトレイト境界を付けてしまい、
// Vec や SlotMap のような !Copy な型に対して ViewRef が Copy できなくなる。
impl<T: RefTarget> Copy for ViewRef<'_, T> {}
impl<T: RefTarget> Clone for ViewRef<'_, T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

// ============================================================================
// タプル
// ============================================================================

unsafe impl RefTarget for () {
    type ConstPtrs = ();
    type Refs<'a>
        = ()
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>((): Self::ConstPtrs) -> Self::Refs<'a> {}

    #[inline(always)]
    fn refs_to_ptrs((): Self::Refs<'_>) -> Self::ConstPtrs {}
}
unsafe impl MutTarget for () {
    type MutPtrs = ();
    type MutRefs<'a>
        = ()
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_mut_refs<'a>((): Self::MutPtrs) -> Self::MutRefs<'a> {}

    #[inline(always)]
    fn mut_refs_to_ptrs((): Self::MutRefs<'_>) -> Self::MutPtrs {}

    #[inline(always)]
    fn mut_to_const_ptrs((): Self::MutPtrs) -> Self::ConstPtrs {}
}

// =======================================================================
// Deref / DerefMut
//
// `T` が 単体カラムのときだけ、`ConstPtrs` が `*const T` になって一致し `Deref` が実装される。
//
// `T` が `(A, B)` のようなタプルのとき、
// `ConstPtrs` は `(*const A, *const B)` なので `*const T` とは一致せず `Deref` は実装されない。
// =======================================================================

#[cfg(feature = "from_deref")]
impl<T> ::core::ops::Deref for ViewRef<'_, T>
where
    T: RefTarget<ConstPtrs = *const T>,
{
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.ptrs }
    }
}

#[cfg(feature = "from_deref")]
impl<T> ::core::ops::Deref for ViewMut<'_, T>
where
    T: MutTarget<MutPtrs = *mut T>,
{
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.ptrs.cast_const() }
    }
}

#[cfg(feature = "from_deref_mut")]
impl<T> ::core::ops::DerefMut for ViewMut<'_, T>
where
    T: MutTarget<MutPtrs = *mut T>,
{
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.ptrs }
    }
}

// =======================================================================
// Debug
//
// `ViewRef<'a, (Pos, Vel)>` を `{:?}` で表示したとき、
// ただ (`&Pos(.`..), &Vel(...)`) と出すのではなく、ViewRef { Pos: ..., Vel: ... }` と型名付きで綺麗に出力する。
// =======================================================================

#[inline]
pub(crate) fn short_type_name<T: ?Sized>() -> &'static str {
    let full = core::any::type_name::<T>();
    let prefix = full.split('<').next().unwrap_or(full);
    match prefix.rfind("::") {
        Some(idx) => &full[idx + 2..],
        None => full,
    }
}

#[doc(hidden)]
pub trait DumpFields {
    fn fmt_fields(&self, ds: &mut fmt::DebugStruct<'_, '_>);
}

impl DumpFields for () {
    #[inline(always)]
    fn fmt_fields(&self, _ds: &mut fmt::DebugStruct<'_, '_>) {}
}

impl<T: fmt::Debug> DumpFields for &T {
    #[inline]
    fn fmt_fields(&self, ds: &mut fmt::DebugStruct<'_, '_>) {
        ds.field(short_type_name::<T>(), self);
    }
}

impl<'a, T: RefTarget> fmt::Debug for ViewRef<'a, T>
where
    T::Refs<'a>: DumpFields,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ds = f.debug_struct("ViewRef");
        self.unpack().fmt_fields(&mut ds);
        ds.finish()
    }
}

impl<'a, T: MutTarget> fmt::Debug for ViewMut<'a, T>
where
    T::Refs<'a>: DumpFields,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ds = f.debug_struct("ViewMut");
        let refs = unsafe { T::ptrs_to_refs(T::mut_to_const_ptrs(self.ptrs)) };
        refs.fmt_fields(&mut ds);
        ds.finish()
    }
}
