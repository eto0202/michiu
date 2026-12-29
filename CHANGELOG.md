## [unreleased]

### BREAKING_CHANGE:

- _(michiu_ui)_ [**breaking**] Integrate `michiu_view` (#77)
  - As a result, nearly all fields within `Context` have been converted to NewType and their type names have been changed.
  - Change the folder structure.
  - Rename a folder.
  - Rename a file.

### 🚀 Features

- _(michiu_view)_ Add crate `michiu_view`
- _(michiu_view_macros)_ Add crate `michiu_view_macros`

### 📚 Documentation

- _(michiu_view)_ Add docs

### 🚜 Refactor

- _(michiu_ui)_ [**breaking**] Integrate `michiu_view` (#77)

### ⚙️ Miscellaneous Tasks

- Update README.md
- Add `xtask`

## [0.4.1] - 2026-12-11

### 🐛 Bug Fixes

- _(michiu_ui)_ Fix `trace_lifecycle!`

## [0.4.0] - 2026-12-11

### BREAKING_CHANGE:

- _(michiu_ui)_ Rename `ContentStore::active_webviews_mut` to `ContentStore::active_external_visual_mut`
- _(michiu_ui)_ Rename `TopologyStore::flat_dfs_sequence` to `TopologyStore::flat_dfs_sequence_mut`
- _(michiu_ui)_ Rename `Context::debug` to `Context::debug_mut`
- _(michiu_ui)_ Rename `Context::begin_frame` to `Context::process_events`
- _(michiu_ui)_ Rename `use_provided` and `use_provided_setter`
  - `use_provided` -> `use_r_provided`
  - `use_provided_setter` -> `use_w_provided`
  - `try_use_provided` -> `try_use_r_provided`
  - `try_use_provided_setter` -> `try_use_w_provided`
- _(michiu_ui)_ `auto_focus_switch_by_trigger` now requires `FocusOptions` as an argument.
- _(michiu_ui)_ Rename `find_root` to `try_find_root`
  - `fn try_find_root() -> Option<Entity>`
  - `fn find_root() -> Entity`
- _(michiu_ui)_ Change `dbg_trace_queue` to `RefCell<MichiuTraceVec>`
  - `&mut self -> &self` (`Context` Methods):
    - `current`, `rect`, `prev_rect`, `clip_rect`, `prev_clip_rect`
    - `target_backdrop`, `query_first`, `has_active_frame`, `find_root`
  - `&mut Context -> &Context`:
    - `cx.tap_with`, `A11yInferenceTag::inference`
  - `fn foo<F, T>(self, f: F) -> T`:
    - `basic_layout`, `flex_layout`, `visual_property`
- _(michiu_ui)_ reorganize From/Into conversions and unify static, reactive, and DI APIs
  - Clean up and modularize the monolithic conversion layer while improving developer experience by allowing `Entity` and `Modifier` methods to accept static values, reactive signals/closures, and dependency-injected callbacks through unified signatures.
    - Split `from_into.rs` into focused modules (`taffy_conv`, `unit_conv`, `mod_value`, `prop`, `provided_fn`).
    - Macro-ize taffy enum and unit/container boilerplate conversions; restrict `FontWeight` integer conversion to `u16` to avoid implicit truncation and literal ambiguity.
    - Consolidate IntoMod* traits into a single marker-based `IntoMod<T, M>` trait supporting static values, `ReadSignal`, closures, and `ProvidedFn`
    - Introduce `IntoProp<T, M>`, `IntoTextProp<M>`, `IntoEffectProp<T, M>`, `IntoOptionProp<T, M>`, and `IntoChildren<M>` to unify static, reactive, and DI inputs on `Entity`
    - Refactor `ProvidedFn<Args>` to use an associated `Output` type for 1–10 injected arguments, enabling seamless composition with unit/geometry conversions
    - Removed _d-suffixed methods (e.g., `Entity::modify_d`, `Entity::children_d`, and related _d variants).
    - Pass DI closures directly to the corresponding base methods (e.g., `.modify(...)`, `.children(...)`) instead.
    - Removed the dynamic helper function (`ModValue::dynamic`). Pass reactive closures or DI callbacks directly to `Modifier` methods instead.
- _(iu_ui)_ Remove `button_group.rs`

### 🚀 Features

- _(michiu_ui)_ Add `ActionHandler` and `EventAction::A11y`
  - Add `EffectCategory::Custom(Option<u64>)`
  - If the key is None, the old effect is not discarded. The old effect is discarded only if the key is `Some` and matches the new key.
  - Modify `bind_prop` to include the above condition for `Prop::Static` as well.
- _(michiu_ui)_ Add `on_a11y_action_with` and `on_a11y_action`
  - `EventStore::inject_a11y` handles only clicks and focus/blur events. All other events are passed directly to `handle_on_a11y_action`.
  - `on_a11y_action_request`
  - `on_a11y_action_data`
  - `on_a11y_action`
  - `on_a11y_set_value` etc.
- _(michiu_ui)_ Add `use_provided` and `try_` method
  - `use_provided<T>() -> (ReadSignal<T>, WriteSignal<T>)`
- _(michiu_ui)_ Add `effect` method
  - `Entity`:
    - `effect_with`, `effect_keyed_with`, `effect`, `effect_keyed`
  - `Context`:
    - `create_effect_with`, `create_effect`, `create_effect_keyed_with`, `create_effect_keyed`
  - `utils.rs`:
    - `create_effect`, `create_effect_keyed`, `create_effect_with`, `create_effect_keyed_with`
- _(michiu_ui)_ Automatically scroll when the focused element is off-screen
  - Update `auto_focus_switch_by_trigger` to issue `ScrollRequest::new(id).margin(8.0)` when `ActiveFocusTrigger::Keyboard` is used.
  - Check `focus_pending_scroll_into_view` and execute `resolve_pending_scroll_into_view` in `Pipeline::resolve_scroll`.
  - `ScrollAlignment::Nearest` does not adjust the scroll position if the element is already on-screen.
  - Other `ScrollAlignment` variants align the element to the position specified by each variant, even if it is already on-screen.
  - Execute `auto_focus_switch_by_trigger` in `cycle_keyboard_focus_internal` and `resolve_focus` so that keyboard focus via the Tab key triggers automatic scrolling.
  - Add `scroll_into_view` to explicitly issue a scroll request and scroll an element into view, even for unfocused elements or non-keyboard focus.
  - Move scroll processing (including regular scroll handling) from `Pipeline::sync_layout` to `Pipeline::resolve_scroll`.
- _(michiu_ui)_ Add `Entity::tap` and `Entity::tap_with`
- [**breaking**] _(michiu_ui)_ Rename `find_root` to `try_find_root`
- _(michiu_ui)_ Add `Entity::scroll_req`

### 📚 Documentation

- _(iu_ui)_ Update docs
- _(michiu_ui)_ Update docs

### 🚜 Refactor

- [**breaking**] Rename `begin_frame` to `process_events`
- _(michiu_ui)_ Remove the Clone constraint from `use_provided`
- [**breaking**] Rename `use_provided` and `use_provided_setter`
- [**breaking**] Rename `ScrollRequest` to `FocusScrollRequest`
- [**breaking**] Change `dbg_trace_queue` to `RefCell<MichiuTraceVec>`
- _(michiu_ui)_ Refactor the conversion between Taffy types.
- _(iu_ui)_ Organizing Folders and Modifying `MichiuTheme`
- _(iu_ui)_ Modify `MichiuTheme` to add typography, spacing, and other features.
  - `MichiuWidget::build` does not accept `MichiuTheme` directly; instead, it retrieves it internally using `use_r_provided`.
  - Therefore, wrap `MichiuTheme` in `ActiveTheme` at the root or parent element and `provide` it.

### ⚙️ Miscellaneous Tasks

- Update README.md

## [0.3.0] - 2026-12-03

### BREAKING_CHANGE:

- _(michiu_ui)_ Move `TextureAtlas` to `atlas.rs`.
- _(michiu_ui)_ Add CPU/GPU initialization and write operations to `TextureAtlas`.
- _(michiu_renderer)_ Move the atlas-related code from `WgpuRenderer` to `Atlases`.
- _(michiu_renderer)_ Implement `michiu_renderer` and move the rendering logic that is not related to atlases to it.
- Rename `MichiuError` for each crate.
  - michiu_window: `MichiuWindowError`, `MichiuWindowResult`
  - michiu_ui: `MichiuUiError`, `MichiuUiResult`
  - michiu_renderer: `MichiuRendererError`, `MichiuRendererResult`
- _(michiu_ui)_ Move `dispatch_raw_input_to_external_visual` to michiu_renderer.
- _(michiu_ui)_ Rename `cx.interaction_id` to `cx.interacted_entity`.
- _(michiu_ui)_ Change the signature of `interaction_states` from `Option<Entity>` to `Entity`.
- _(michiu_ui)_ Remove webview2 feature flags.
  - Move implementation to sample_collection.
- _(michiu_ui)_ Remove lightningcss from dependencies.
  - Remove CSS feature flags.
  - Move implementation to sample_collection.
- _(michiu_ui)_ Add intrinsic sizing and fit-content variants to `Val`.
- _(michiu_ui)_ Remove `gap_auto`.
- _(michiu_ui)_ Remove `gap_fill`.
- _(michiu_ui)_ Remove `m_fill`.
- _(michiu_window)_ Remove the `Other` variant from `MichiuAnyEvent`.
- _(michiu_window)_ Refactor `MichiuWindowBuilder::with_inner_size`.
  - `with_inner_size(LogicalSize::new(width, height))` -> `with_inner_size(width, height)`.
- _(michiu_ui)_ Rename `active_entities` to `active_entities_len`

### 🚀 Features

- _(michiu_renderer)_ Add tiny-skia and implement CPU fallback.
- _(michiu_renderer)_ optimization of the redraw process involving the blinking cursor.
- _(michiu_renderer)_ Rename `MichiuRenderer::draw` to `draw_frame`.
  - Modify the original `draw` method so that it no longer clears flags or sends logs.
- _(michiu_ui)_ Add a method to `QuadInstance`.
- _(michiu_ui)_ Add a test to `QuadInstance`.
- _(michiu_renderer)_ Refactor `shader.wgsl`.
- [**breaking**] Add intrinsic sizing and fit-content variants to `Val`.
- _(iu_ui)_ Add and update Components.
- _(iu_ui)_ Update Components.
- _(michiu_window)_ Add lifecycle and wake-up events to `MichiuEvent`.
- Add `accessible_name` to `SimpleButton`.
- _(iu_ui)_ Update `SimpleButtonGroup`.
- _(iu_ui)_ Update components.
- _(michiu_window)_ Add `Raw` to `MichiuAnyEvent`.
- _(iu_ui)_ Update components.
- _(michiu_ui)_ Add `create_r_signal` and `create_w_signal`.
- _(iu_ui)_ Add `SimpleText`.
- _(michiu_ui)_ Add `layout_dirty_entities`.
- _(michiu_ui)_ Add `render_dirty_entities`.
- _(michiu_ui)_ Add `layout_dirty_entities_len`.
- _(michiu_ui)_ Add `render_dirty_entities_len`.

### 🐛 Bug Fixes

- Fix Clippy warning

### 📚 Documentation

- _(iu_ui)_ Add docs to `SimpleIcon`
- _(michiu)_ Update docs

### 🚜 Refactor

- [**breaking**] Remove the `Other` variant from `MichiuAnyEvent`.
- _(iu_ui)_ Remove the `Button` variant from `IconCategory`.
- _(iu_ui)_ Change the file structure of `examples/catalog`.
- [**breaking**] Remove `css.rs` from michiu_ui.
- [**breaking**] Remove `webview2.rs` from michiu_ui.
- Organize the dependencies across the entire workspace.

### 🧪 Testing

- _(cargo-iu_ui)_ Add unit test.
- _(cargo-iu_ui)_ Add test.

### ⚙️ Miscellaneous Tasks

- _(iu_ui)_ Update `registry.json` and `CHANGELOG.md`
- [**breaking**] Rustup update and update dependency crate.

## [0.2.3] - 2026-11-09

### 🚀 Features

- Add `SimpleTheme1` to `a11y_catalog`.
- Update `a11y_catalog`
- _(a11y_catalog)_ Add `group_button_1_light` and `group_button_1_dark`
- Setting up the pipeline for `ExternalMask` and adding samples (`external_mask.rs`)
  - Add `push_external_mask_instance`
  - Rendered using the same Draw call as text, etc.
  - Color is specified by `text_color`.
- _(iu_ui)_ Update components
- _(tools)_ Init
- _(cargo-iu_ui)_ Implement a Cargo subcommand for `iu_ui`
- _(cargo-iu_ui)_ Add the `add` command
- _(cargo-iu_ui)_ Add `theme`, `tag`, `utils` and `check` commands

### 🐛 Bug Fixes

- _(cargo-iu_ui)_ Fix `init` command
- _(cargo-iu_ui)_ Fix `add` and `init` commands

### 🚜 Refactor

- _(a11y_catalog)_ Change to the Directory Structure
- Rename the folder `a11y_catalog` to `iu_ui`
- _(iu_ui)_ Update `README.md`
- _(cargo-iu_ui)_ Update `init` command
- _(cargo-iu_ui)_ Update `init` command
- _(iu-ui)_ Remove `include_bytes` for testing

### ⚙️ Miscellaneous Tasks

- Updated `minimal_sample` and `README`
- Update `README.md`
- Cargo fmt
- Update `CHANGELOG.md`
- Cargo fmt

## [0.2.2] - 2026-11-06

### 🚀 Features

- _(michiu_window)_ Implement file open and save dialogs.
  - Add `open_file_dialog` and `save_file_dialog` to `FileDialog`, `WindowHandle`, and `MichiuWindow`.
  - Implement file open and save dialogs
- Add `STYLE_CONTENT_VISIBILITY` and the `intersects_*` methods
- Implement `ContentVisibility` and subtree skip optimization
- Add a test for `visibility_auto` to `sample_collection`

### 🐛 Bug Fixes

- Fix docs

### 🚜 Refactor

- Add a subtree size property to `FlatDfsSequence`
- Slim down `sample_collection` in `michiu_ui`

### ⚙️ Miscellaneous Tasks

- Update `CHANGELOG.md`
- Cargo fmt

## [0.2.1] - 2026-11-04

### 🐛 Bug Fixes

- Fix `RendererViewTrace`

## [0.2.0] - 2026-11-04

### Breaking Changes

- Change the internal structure of `MichiuRenderer`.
- Change the argument for `Modifier::font_style` from `u32` to `FontStyle`.
- Remove `CursorIcon::create_from_path` to reduce dependencies.
- Add `FontWeight` and change the arguments for `font_weight()`
- Add `FontFamily` and change the `font_family()` argument to `IntoModFamily`.

### 🚀 Features

- Add `Compositor` and `DispatcherQueueController`
  - `MichiuRenderer` now calls `ShutdownQueueAsync` when dropped to ensure safe termination.
- Support color emoji rendering with separate RGBA texture atlas
- Added `line_height` and `LineHeight`.
  - `LineHeight::Fixed(f32)` sets the line height to a specified fixed value.
  - `LineHeight::Factor(f32)` sets the line height to `font_size * factor`.
- Add `LetterSpacing` and `Modifier::letter_spacing`
- Add a method to load font data to `Entity`
- Add `with_config` to `MichiuRenderer` and `WgpuRenderer` to support custom configurations.
- Add `RendererUserConfig`

### 🐛 Bug Fixes

- Fix `sample_collection`

### 📚 Documentation

- Update the documentation for `MichiuRenderer`

### 🚜 Refactor

- [**breaking**] Restructured `MichiuRenderer` because it had become bloated.
- [**breaking**] Fix to `FontDate`
- [**breaking**] Change to the `font_family` argument
- [**breaking**] Add `FontWeight` and change the arguments for `font_weight()`
- [**breaking**] Remove `CursorIcon::create_from_path` to reduce dependencies

## [0.1.2] - 2026-11-01

### 🚀 Features

- _(a11y_catalog)_ Add samples and updated `README.md`

### 🐛 Bug Fixes

- Fix absolute positioning by resolving containing block (#58) (#59)

## [0.1.1] - 2026-10-30

### 🚀 Features

- _(a11y_catalog)_ Introduce accessible component catalog and preview (#57)

## [0.1.0] - 2026-10-30

### Breaking Changes

- Upgrade taffy to 0.15:
  - Remove Grid layout
  - Adapt alignment handling to `AlignItems::Normal` (remove Option wrapping)
  - Add `Fixed`, `Static`, and `Sticky` to `Position` enum
  - Maintain `Position::Relative` as library default
  - Update resize dragging and scrollable bounds calculation for Fixed position

### ⚙️ Miscellaneous Tasks

- Fix the translation of `LANGUAGE_POLICY.md`
- _(security)_ Add security policy and restrict workflow permissions
- Add `pull_request_template`.

### 💼 Other

- [**breaking**] Update dependencies and adapt to taffy 0.15

### ⚙️ Miscellaneous Tasks

- Fix the translation of `LANGUAGE_POLICY.md`

## [0.0.5] - 2026-10-29

### Breaking Changes

- Replace `LinearGradient` builder/factory methods:
  - `LinearGradient::two_stops`
  - `LinearGradient::new`
  - `LinearGradient::four_corners`
  - `LinearGradient::to_corner`
  - Remove legacy fields (gradient_start_color, gradient_end_color, etc.)
- Rename `find_root_entity` -> `find_root`
- Rename `parent_entity` -> `parent`
- `EntityId` and `Element` are unified as `Entity`
- Rename `DndDragPayload` -> `DndDragMode`
  - Rename `Element` -> `Interactive`
  - Rename `EntityId` -> `Passive`
  - Rename `on_dnd_element_drag` -> `on_dnd_drag_interactive`
  - Rename `on_dnd_id_drag` -> `on_dnd_drag_passive`
  - Rename `on_dnd_element_drop` -> `on_dnd_drop_interactive`
  - Rename `on_dnd_id_drop` -> `on_dnd_drop_passive`
- Rename `ThisStyle` -> `Modifier`
  - Rename `StyleInner` -> `ModInner`
  - Rename `StyleValue` -> `ModValue`
  - Rename `IntoStyle_` -> `IntoMod_`
  - Rename `ts()` -> `ii()`, `m!()`
  - Rename `StyleTarget` -> `ModTarget`
- Rename element.rs -> entity.rs
- Rename style.rs -> modifier.rs

### 🚀 Features

- Add extension traits for `LPARAM` and `WPARAM`
- Add Oklab/Oklch support and color manipulation builders
- [**breaking**] Implement 4-stop and four-corner gradients
- Add a sample of `LinearGradient::new` to `sample_collection`

### 📚 Documentation

- Added `# Errors` docs to the public API

### 🚜 Refactor

- Introduce conversion traits to reduce type mapping boilerplate
- [**breaking**] Rename style-related types and functions to modifier
- [**breaking**] Unify Element and EntityId into Entity
- [**breaking**] Remove redundant _entity suffix from method names
- Address clippy cast warnings and error handling
- Reorder ComponentMask flags and add unit tests
- Fix the rendering order of `collect_render_data`
- Fix `sample_collection`

### 🧪 Testing

- Add unit tests for `FlexDirection` and `LinearGradient`
- Add unit tests for Transform
- Add unit tests for ByteIndex, CharIndex, and RangeExt
- Add unit tests for MichiuString
- Add unit tests for `debug_store.rs`
- Add unit tests for `soa.rs`
- Add unit tests for `TopologyStore`
- Add unit tests for `entity.rs`
- Add unit tests for `signal.rs`
- Add unit tests for `ReactiveStore`
- Add unit tests for `LayoutStore`

### ⚙️ Miscellaneous Tasks

- _(michiu_ui)_ Modify `README.md`

## [0.0.4] - 2026-10-17

### Breaking Changes

- Rename `inject_user_action` to `inject_action`
- Rename `UserAction` to `EventAction`

### 🚀 Features

- Add `a11y_label` to `Entity`
- Add ‘context_menu’ sample
- Add a custom title bar to the `examples/sample_collection`
- Fix the custom title bar in `examples/sample_collection`
- Add a sample `transform.rs` file
- Add a sample to `transform.rs`
- Add a sample to `scrollbar.rs`
- Add a sample to `gradient.rs`

### 🐛 Bug Fixes

- Fix the custom title bar in `examples/sample_collection` (#41)

### 📚 Documentation

- Update the documentation for `michiu`
- [**breaking**] Add documentation to `utils.rs`
- Add a top-level document to `michiu_ui`
- Remove the original text from `lib.rs` (#42)
- Add a top-level document to `context.rs`
- Add a document to `Context`
- Add documentation to `pipeline.rs`
- Add documentation to `element.rs`

### 🚜 Refactor

- Rename the sample file `image.rs` to `external_texture.rs`
- [**breaking**] Renamed `inject_user_action` and `UserAction`

### ⚙️ Miscellaneous Tasks

- Modify the `Cargo.toml` and `README.md`
- Add `ACCESSIBILITY.md` and `accessibility_issue.md`.
- Add `CODE_OF_CONDUCT.md`
- Add `CONTRIBUTING.md` and `LANGUAGE_POLICY.md`
- Update `CONTRIBUTING.md` and `README.md`.
- Move `CODE_OF_CONDUCT.md` and `CONTRIBUTING.md`.
- Modify the `assets` folder
- Rename the folder and update `README.md`

## [0.0.3] - 2026-10-07

### Breaking Changes

- `poll_event()` no longer returns `Option<MichiuEvent>`.
  - Use `event_pump.poll_event(|event, id, raw| { ... })` instead.
- `wait_event()` now takes a closure and returns `Result<bool>`.
  - Use `event_pump.wait_event(|event, id, raw| { ... })` instead.
- Other variant has been added to `MichiuEvent`.
  - Unhandled library events are now dispatched here.
- `UnsafeRaw` event variant has been removed.
  - Raw Win32 message data is now directly accessible via the `RawEvent` closure argument.
- `WM_PAINT` no longer automatically calls `BeginPaint` and `EndPaint`.
  - Use `begin_paint` to obtain a `GDI` context. `EndPaint` is automatically called when PaintContext is dropped.
- Redesign `Event::MouseWheel` fields to `raw_delta_x` and `raw_delta_y` typed as `Unvalidated<WheelDelta>`.
  - `translate_and_dispatch` now preserves the raw `i32` value inside `WheelDelta` without implicit division.
  - Use `WheelDelta::raw()` to obtain the raw value, or `WheelDelta::notches()` to get the value normalized by `120`.
- Rename `ComposedRenderer` to `MichiuRenderer`
  - Move `dispatch_raw_input_to_external_visual` to a method of `MichiuRenderer`
- Rename `EventPump` to `MichiuEventPump`
- Rename `MichiuEvent` to `MichiuAnyEvent`
- Rename `Event` to `MichiuEvent`
- Rename `RawEvent` to `MichiuRawEvent`
- Rename `EventSender` to `MichiuEventSender`
- Rename `EventBus` to `MichiuEventBus`
- Rename `ComContext` to `MichiuComContext`
- Rename `Window` to `MichiuWindow`
  - Move `init_dpi_awareness` to a method of `MichiuWindow`
- Rename `WindowBuilder` to `MichiuWindowBuilder`
- Rename `Icon` to `MichiuIcon`
- Rename `Tray` to `MichiuTray`
- Rename `TrayBuilder` to `MichiuTrayBuilder`
- Rename `TrayMenuItem` to `MichiuTrayMenuItem`
- Rename `CustomTrayMenu` to `MichiuCustomTrayMenu`
- Rename `BuilderConfig` to `MichiuBuilderConfig`

### 🚀 Features

- Fixed the parsing of `CssMap`
- Add a sample to `michiu`
- Changes for the integration of `michiu`
- Add `MichiuAppBuilder` and `MichiuApp` to `michiu`.

### 🐛 Bug Fixes

- Modify the `michiu` sample

### 🚜 Refactor

- Change `div()` to `flex()` (#27)
- [**breaking**] Redesign EventPump to use callback-based dispatch
- [**breaking**] Update `MouseWheel` and IME event handling
- [**breaking**] Changes in Preparation for the `michiu` Integration
- Overhaul workspace structure and update documentation

### ⚙️ Miscellaneous Tasks

- Changes to `README.md`

## [0.0.2] - 2026-09-30

### 🚀 Features

- ExternalVisual の実装と webview2 の分離 (#16)
- ExternalVisual と webview2 周りの不具合の修正 (#16)
- Webview2 周りの調整 (#16)
- ExternalStyle の実装 (#18)
- ExternalStyleSet の実装 (#18)
- ExternalStyleSet の実装 (18)
- 簡単なドキュメントを追加 (#18)
- 依存関係の追加 (#21)
- AccessibilityStore を実装(#21)
- 必要な構造体を定義 (#21)
- 構造体を修正 (#21)
- 構造体を修正 (#21)
- AccessibilityStore に関連メソッドを実装 (#21)
- スナップショットの作成 (#21)
- ベース機能を実装 (#21)
- `tag` の統合とサンプルに `accessibility` を追加
- A11y 関連を修正 (#21)

### 🚜 Refactor

- Sample_collection に統合
- サンプルの修正
- バグ修正とファイル整理
- Context の tag 関連を修正
- ユーザー定義の推論タグの修正 (#21)
- A11y() メソッドと推論ロジックの修正 (#21)

### Other

- `CHANGELOG.md` を追加
- `release.yml` を追加
- `cliff.toml` を追加

## [0.0.1] - 2026-09-21

- Initial release

[unreleased]: https://github.com/eto0202/michiu/compare/v0.4.1...HEAD
[0.4.1]: https://github.com/eto0202/michiu/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/eto0202/michiu/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/eto0202/michiu/compare/v0.2.3...v0.3.0
[0.2.3]: https://github.com/eto0202/michiu/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/eto0202/michiu/compare/v0.2.1...v0.2.2
[0.2.1]: https://github.com/eto0202/michiu/compare/v0.2.0...v0.2.1
[0.2.0]: https://github.com/eto0202/michiu/compare/v0.1.2...v0.2.0
[0.1.2]: https://github.com/eto0202/michiu/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/eto0202/michiu/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/eto0202/michiu/compare/v0.0.5...v0.1.0
[0.0.5]: https://github.com/eto0202/michiu/compare/v0.0.4...v0.0.5
[0.0.4]: https://github.com/eto0202/michiu/compare/v0.0.3...v0.0.4
[0.0.3]: https://github.com/eto0202/michiu/compare/v0.0.2...v0.0.3
[0.0.2]: https://github.com/eto0202/michiu/compare/v0.0.1...v0.0.2
[0.0.1]: https://github.com/eto0202/michiu/releases/tag/v0.0.1
