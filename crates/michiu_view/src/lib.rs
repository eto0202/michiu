#![cfg_attr(docsrs, feature(doc_cfg))]
#![allow(
    clippy::inline_always,
    clippy::doc_markdown,
    clippy::elidable_lifetime_names,
    clippy::too_many_lines
)]

//! # michiu_view
//!
//! 古典的な Data-Oriented Design を採用するGUIライブラリ（主に michiu_ui）向けの、分割借用・ビュー管理クレート。
//!
//! `SlotMap`・`SecondaryMap`・`Vec`・`bool` フラグ・外部ツリー（`TaffyTree` 等）などの
//! 異種データが混在する階層的な `Store` から、関数が必要とするフィールドだけを `ViewMut`（可変） と `ViewRef`（読み取り専用） に分けて安全に取り出す。
//!
//! ## 特徴
//! - **副作用の明示**: `ViewMut` と `ViewRef` を意図的に分離し、シグネチャから変更対象を一目で判別できるようにする。
//! - **コンパイル時安全性**: `Store` や親ビューからの複数ビュー同時切り出し時に、`Mut` 同士および `Mut` と `Ref` の競合を `const` 評価によってコンパイルエラーとして弾く（`Ref` 同士の重複は許可）。
//! - **任意階層の Store 貫通**: `#[view(sub)]` でネストされたサブ Store の最深部までフラットに借用でき、サブ Store 丸ごとの借用との競合も自動で検証される。
//! - **IDE フレンドリー**: `#[view_fn]` は関数シグネチャを書き換えず、内部にローカル構造体を展開して通常のフィールド分割借用を可能にする。
//!
//! ## 制約
//! - 同じ型のフィールドを2つ持つことができない（NewTypeが必須）。
//! - 上記同様、同じ型のサブ Store（`#[view(sub)]`）も1つの Store 内に2つ置けない
//!   （例：`store_a: TestStore` と `store_b: TestStore`）。
//! - 同じ型のサブStore、フィールドを2つ持ちたい場合は `#[view(opaque)]` にするかNewTypeにする必要がある。
//! - `#[derive(ViewStore)]` 等はジェネリクス非対応。ライフタイム付きのStore（例: `struct Store<'a>`）も作れない。
//!   - ただし、`Vec<T>` のようなジェネリック型は、具体型として NewType 化すれば問題なく利用可能。
//! - `#[view_fn]` などのローカル構造体 + `impl` を展開するマクロは、
//!   `clippy::pedantic` 等を有効にしている環境では `#[allow(clippy::items_after_statements)]` が必要になる場合がある。
//!
//! ## Todo
//! - コンパイルエラーの可読性の改善（`#[diagnostic::on_unimplemented(...)]` 等）
//! - Miri による検証（`cargo +nightly miri test --all-features`）
//! - ドキュメントと Example の追加
//!
//! ---
//!
//! ## API クイックリファレンス
//!
//! ### Store からの取り出し（[`ViewStoreExt`](crate::store::ViewStoreExt)）
//! | メソッド | 概要 |
//! | :--- | :--- |
//! | `store.run(fn)` | Store から関数の引数（`ViewMut` / `ViewRef` 1〜4個）を静的検証付きで解決して実行 |
//! | `store.borrow()` | 戻り値の型推論を用いて `ViewMut` / `ViewRef`（またはそのタプル）を直接取得 |
//! | `store.borrow_ref::<R, _>()` | `&self` のまま単体（またはタプル）を [`ViewRef`] として直接取得 |
//! | `borrow_ref!(store, R)` | 同上 |
//! | `refs!(store, R)` | `borrow_ref` 後、 `unpack` を行なって `ViewRef` の中身を直接取得 |
//! | `store.borrow_mut::<M, _>()` | 単体（またはタプル）を [`ViewMut`] として直接取得（競合時は静的エラー） |
//! | `borrow_mut!(store, M)` | 同上 |
//! | `muts!(store, M)` | `borrow_mut` 後、 `unpack` を行なって `ViewMut` の中身を直接取得 |
//!
//! #### `borrow_ref / borrow_mut` と `refs / muts`
//! - `borrow_ref!` / `borrow_mut!`（`ViewRef` / `ViewMut` を返す）
//!   - サブ関数へ View のまま渡したいときや、後から `.narrow()` / `.split_view()` したいとき。
//!
//! - `refs!` / `muts!`（直接 `&T` / `&mut T` または参照タプルを返す）
//!   - `from_deref` / `from_deref_mut` 有効時の View 側メソッドとの名前衝突を避けたいとき。
//!   - `let val = refs!(cx, Map).get(k);` のように、一時値 View に縛られず要素の参照を外へ持ち出したいとき。
//!   - `let (a, b) = muts!(cx, (A, B));` のように複数要素をそのまま展開して受け取りたいとき
//!     （毎回 `.unpack()` を書く手間を省略）
//!
//!
//! ### ビューの操作（[`ViewMut`] / [`ViewRef`]）
//! | メソッド | 概要 |
//! | :--- | :--- |
//! | `Deref` / `DerefMut` | 単体ビュー時、`unpack()` なしで中身のフィールド・メソッドへ直接アクセス |
//! | `view.unpack()` | 通常の Rust 参照（`&T` / `&mut T` またはそのタプル）へ消費して展開 |
//! | `view_mut.reborrow()` | ループやコールバック内で消費せず短いライフタイムの `ViewMut` として再借用 |
//! | `view_mut.as_view_ref()` | `ViewMut` から一時的な読み取り専用 [`ViewRef`] を取得 |
//!
//! ### 絞り込み・分割・合成（`narrow` / `split_view` / `view` / [`ViewGroupExt`](crate::pair_split::ViewGroupExt)）
//! | メソッド | 概要 |
//! | :--- | :--- |
//! | `view.narrow()` | 親ビューから必要なカラム群だけへ型推論で絞り込み（任意順・重複はエラー） |
//! | `view_mut.narrow_ref()` | `ViewMut` から読み取り専用サブビュー [`ViewRef`] を切り出し |
//! | `view.split_view()` | 1つのビュー、または複数ビューのタプル（2〜4個・`Mut`/`Ref` 順不同）を別の `ViewMut` / `ViewRef` 群へ再配分 |
//! | `view.run(fn)` | `ViewMut` / `ViewRef` / 複数ビューのタプルから直接サブビューを切り出して関数を実行 |
//! | `view_mut.with_ref(r)` / `with_mut(m)` | 値消費チェーンで別ビューを合成（`into_split_view()` / `into_narrow()` と併用して一時値エラーを回避） |
//! | `view.view()` / view_mut() | 親ビューから必要なカラムだけを絞り込む |
//!
//! #### view() / view_mut() と narrow() / narrow_ref() の違い
//!
//! | 比較軸 | `view()` / `view_mut()` | `narrow()` / `narrow_ref()` |
//! | :--- | :--- | :--- |
//! | 返り値 | 直接 `&C` / `&mut C` | ラッパー `ViewRef<'_, C>` / `ViewMut<'_, C>` |
//! | 対象 | 単体カラム1個のみ | 単体でも複数タプル `(A, B)`でも可 |
//! | チェーンして変数束縛 | 可。一時値を作らないため `let x = v.view_mut::<...>().get_mut(k);` がそのまま通る | 不可。`ViewMut::narrow` が一時値になるため、中の参照を変数に持ち出せない |
//! | 主な用途 | その場でコンテナの中身（`get_mut` 等）を触る / 親を消費せず引き直す | サブ関数へ `ViewMut` / `ViewRef` として渡す |
//!
//! ### 一括処理（Visitor）
//! **Note**: 要 `visitor` フラグ（`features = ["visitor"] }`）
//! | メソッド | 概要 |
//! | :--- | :--- |
//! | `view.visit(&mut v)` / `visit_mut(&mut v)` | [`ViewRefVisitor`](crate::visit::ViewRefVisitor) / [`ViewMutVisitor`](crate::visit::ViewMutVisitor) を実装した共通トレイト経由で全要素へ一括適用 |
//! | `view.try_visit(&mut v)` / `try_visit_mut(&mut v)` | [`TryViewRefVisitor`](crate::visit::TryViewRefVisitor) / [`TryViewMutVisitor`](crate::visit::TryViewMutVisitor) を使い `ControlFlow::Break` で早期中断可能な一括適用 |
//!
//! ---
//!
//! ## 主要トレイト一覧
//! - [`RefTarget`] / [`MutTarget`]: `ViewRef` / `ViewMut` のターゲットとなる単体カラム・タプル用トレイト
//! - [`ViewStore`] / [`ViewStoreExt`](crate::store::ViewStoreExt): Store 構造体のスロット定義と `run` / `borrow` 提供
//! - [`ViewGroupExt`](crate::pair_split::ViewGroupExt): 複数ビューのタプル（`(&mut m, r)`, `(r1, r2, &mut m)` 等 2〜4個・順不同）に対する `split_view` / `run` 提供
//! - [`ViewRefVisitor`](crate::visit::ViewRefVisitor) / [`ViewMutVisitor`](crate::visit::ViewMutVisitor) / [`TryViewRefVisitor`](crate::visit::TryViewRefVisitor) / [`TryViewMutVisitor`](crate::visit::TryViewMutVisitor): 異種型タプルへの一括ディスパッチ用ビジター。要 `visitor` フラグ（`features = ["visitor"] }`）。
//!
//! ---
//!
//! ## 主要マクロ一覧
//!
//! ### 1. カラム定義・ターゲット化
//! - [`view_cols!`]: NewType 定義 ＋ `Deref` / `DerefMut` / `From` ＋ コアトレイトを一括生成
//! - [`impl_view_target!`] / [`#[derive(ViewCol)]`](crate::ViewCol): 既存型・手書き NewType に最小限のコアトレイトのみ実装
//!
//! ### 2. Store 構築
//! - [`#[derive(ViewStore)]`](crate::ViewStore): 既存 Store 構造体に貼り、`ViewStore`・`BorrowStoreCol`・`ViewCol` 一式を生成
//!   - `#[view(sub)]`: ネストしたサブ Store として階層貫通を有効化
//!   - `#[view(opaque)]`: 個別借用対象外（Store 丸ごと借用時のみアクセス。スロット消費 0、最小合計 1 保証）
//! - [`impl_view_store!`] / [`view_store!`]: 宣言マクロ版の Store 構築（`in mod cols` による NewType 一貫生成対応）
//!
//! ### 3. 関数内展開
//! - [`#[view_fn]`](crate::view_fn): 引数シグネチャ（`ViewMut` / `ViewRef`）は保ったまま、関数先頭にローカル構造体を展開
//!   - タプル引数: `target.field_name` で通常のフィールド分割借用が可能（`as_view` / `narrow` / `split_view` / `run` / `with_ref` / `visit` も実装）
//!   - 単体引数: 自動的に `unpack()` され直接アクセス可能
//!   - `#[view_fn(alias(mod_a::Dirty = a_dirty, ...))]`: 同名型衝突時の別名指定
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
//!     mut target: ViewMut<'_, (Positions, Velocities)>,
//!     deps: ViewRef<'_, (Entities, DebugInfo)>,
//! ) {
//!     if deps.entities.is_empty() && deps.debug_info.frame == 0 {
//!         target.positions.push(1.0);
//!         target.velocities.push(1.0);
//!     }
//! }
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
//! ## Feature Flags
//! - `macros`（デフォルト有効）: `ViewCol`, `ViewStore`, `view_fn` の proc-macro を有効化
//! - `view-10` 〜 `view-100`（デフォルト `view-30`）: タプルの最大要素数を 10 個刻みで段階的に有効化
//! - `from_deref` / `from_deref_mut`: `ViewRef` / `ViewMut` への `DerefMut` / `Deref` の実装を有効化
//! - `visitor`: Visitor 系トレイトを有効化
//!
//! ---
//!
//! ## 全体像
//!
//! #### 1. 基本ビューと型変換:
//! `ViewRef` / `ViewMut` と `RefTarget` / `MutTarget`
//!
//! 中身を生ポインタタプルに分離し、`PhantomData` で変性と寿命を偽装。`reborrow`、単体時限定 `Deref`、`DumpFields` による `Debug` 表示を提供
//!
//! #### 2. 抽出:
//! `HasColRef` / `HasColMut`・`ExtractRef` / `ExtractMut` と `Idx<N>`
//!
//! `_` 推論でタプル内位置を探し、`FieldIdxList` -> `AssertUnique` の `const fn` で可変の重複取得をコンパイル時禁止
//!
//! #### 3. 分割、実行:
//! `ViewSplitOutput` / `ViewTask` (Ref版は `ViewRef*`)・`TagMut` / `TagRef` と `AssertSplitValid`
//!
//! `&[(&[usize], bool)]` で Rust の共有/排他ルールを再現しつつ、2のN乗事前生成と `for<'a> FnMut` で型推論を自動解決
//!
//! #### 4. 複数ビューの結合:
//! `MutPair` / `MutRefPair` / `RefMutPair` / `RefPair` の4種と `PairLeft` / `PairRight`
//!
//! `2n` / `2n+1` の全単射で別ソースの位置番号衝突を回避し、`ViewGroupExt` の順不同タプルや `with_ref` / `with_mut` で安全に束ねる
//!
//! #### 5. 一括走査:
//! `View*Visitor` / `TryView*Visitor` と `Visit*Ptrs`
//!
//! Orphan Rule / Coherence 回避のため生ポインタ `*const T` / `*mut T` とタプル側に実装し、異種タプルや入れ子ペアを `ControlFlow` の早期中断付きで再帰走査
//!
//! #### 6. Store & 区間交差判定:
//! `ViewStore` / `BorrowStoreCol`（`Leaf`・`Step`）・`FetchRef` / `FetchMut`・`Task` / `BorrowOutput` と `AssertNoConflict`
//!
//! `RangeNode::Span` と `Group` の区間交差判定で任意階層Storeの親子衝突を防ぎ、親ポインタ1回変換 + `addr_of_mut!` で健全性を維持
//!
//! #### 7. ユーザー向けマクロ:
//! `view_cols!` / `impl_view_target!` / `impl_view_store!` / `view_store!`
//!
//! NewType 生成・構造体定義・`BIT_OFFSET` 計算・全コアトレイト実装を一括生成
//!
//! ##### proc-macro 版
//!
//! `#[derive(ViewCol)]` / `#[derive(ViewStore)]` / `[view_fn]`
//!
//! ---
//!
//! ユーザーの手元でどういう順番で呼び出されるのか
//!
//! ## 1: 型とStoreを定義する
//!
//! ```ignore
//! // A: NewType生成、構造体定義、トレイト実装を一括でやる場合
//! view_store! {
//!     #[derive(Default)]
//!     pub struct WorldStore in mod cols {
//!         pub pos: new Positions(Vec<f32>),     // NewType cols::Positions を自動生成
//!         pub vel: new Velocities(Vec<f32>),    // NewType cols::Velocities を自動生成
//!         pub physics: sub PhysicsStore,        // 入れ子のサブStore
//!         pub cache: opaque HashMap<u64, u64>,  // 個別借用に出さない内部データ
//!     }
//! }
//!
//! // B: 既存の型や構造体にあと付けで実装する場合
//! view_cols! { pub Healths(Vec<i32>); }          // 単体カラム定義
//! impl_view_target!(MyCustomCol);                // 既存型にコアトレイト付与
//! impl_view_store!(MyStore { ... });             // 既存StoreにView実装付与
//! ```
//!
//! `RefTarget` / `MutTarget` / `BorrowStoreCol` (`SLOT_COUNT` と `BIT_OFFSET` を `addr_of_mut!` で計算) / `FetchRef` / `FetchMut` が実装される。
//!
//! ### proc-macro 版
//!
//! ```ignore
//! // カラム型 (NewType等、ジェネリクスなし) にコアトレイトを付与
//! #[derive(ViewCol, Default)]
//! pub struct Positions(pub Vec<f32>);
//!
//! #[derive(ViewCol, Default)]
//! pub struct Velocities(pub Vec<f32>);
//!
//! // Store構造体 (名前付きフィールド、ジェネリクスなし) に `ViewStore` 等を一括実装
//! #[derive(ViewStore, Default)]
//! pub struct WorldStore {
//!     pub pos: Positions,              // 通常カラム（`#[view(col)]` の明示も可）
//!     pub vel: Velocities,
//!     #[view(sub)]
//!     pub physics: PhysicsStore,       // 入れ子のサブ Store
//!     #[view(opaque)]
//!     pub cache: HashMap<u64, u64>,    // 個別借用に出さない内部データ
//! }
//! ```
//!
//! `#[derive(ViewStore)]` は `ViewStore` / `BorrowStoreCol` (`SLOT_COUNT` と `BIT_OFFSET` を `addr_of_mut!` で計算) に加え、Store 自身を丸ごと借用可能にする `RefTarget` 〜 `FetchMut` も同時に実装する。
//!
//! また、同一 Store 内での通常カラム型の重複はマクロ展開時に検知され、`ViewCol` 化や `#[view(opaque)]` の案内付きでエラーになる。
//!
//! ### `#[view_fn]` でビュー引数を構造体風に扱う
//!
//! ```ignore
//! #[view_fn]
//! // #[view_fn(alias(mod_a::Data = data_a))] // フィールド名が衝突する場合や非パス型用
//! fn update_physics(view: ViewMut<(Positions, Velocities)>, dt: f32) {
//!     // 2要素以上のタプルは型名のスネークケースでフィールドアクセス可能 (分割借用も有効)
//!     for i in 0..view.positions.0.len() {
//!         view.positions.0[i] += view.velocities.0[i] * dt;
//!     }
//!
//!     // `narrow` / `split_view` / `run` / `visit` / `as_view` / `into_view` 等もそのまま呼べる
//!     view.run(|v: ViewRef<Velocities>| {
//!         let _ = v.unpack();
//!     });
//! }
//!
//! // 単体・1要素タプルは直接 `&mut T` / `&T` へ `unpack()` される
//! #[view_fn]
//! fn clear_positions(pos: ViewMut<Positions>) {
//!     pos.0.clear();
//! }
//! ```
//!
//! 関数シグネチャ自体は変更しないため、`store.run(update_physics)` 等へそのまま渡せる。
//!
//! ## 2: Store (または参照) からビューを取り出す
//!
//! `let mut world = WorldStore::default();` を作ったら、処理したいデータだけを切り出す。
//!
//! ### 1: Store から直接取り出す (`ViewStoreExt`)
//!
//! ```ignore
//! // A: クロージャや関数をそのまま渡して実行
//! world.run(|mut pos: ViewMut<Positions>, vel: ViewRef<Velocities>| {
//!     // 処理
//! });
//!
//! // B: 複数のビューを変数として取り出す
//! let (mut pos, vel): (ViewMut<Positions>, ViewRef<Velocities>) = world.borrow();
//! ```
//!
//! コンパイル時に `Task` / `BorrowOutput` が `BorrowAccessSpec` を作り、`AssertNoConflict` が `RangeNode` の区間交差判定で親サブStoreと子カラムの同時借用などの衝突をチェックする。
//!
//! ### 2: 手持ちの普通の参照から作る (Storeを使わない単体利用)
//!
//! ```ignore
//! let v_ref = ViewRef::new((&pos, &vel));       // または (&pos, &vel).into()
//! let mut v_mut = ViewMut::new((&mut pos, &mut vel)); // または (&mut pos, &mut vel).into()
//! ```
//!
//! 中身は寿命を持たない生ポインタタプル `ptrs` に変換し、寿命は `PhantomData` に預ける。
//!
//! ## 3: ビューの中身を直接触る、借り直す
//!
//! ```ignore
//! // 本物の参照 (または参照タプル) に戻して取り出す
//! let (pos_ref, vel_ref) = v_ref.unpack();   // ViewRef は Copy なので消えない
//! let (pos_mut, vel_mut) = v_mut.unpack();   // ViewMut は所有権ごと消費される
//!
//! // 単体カラムビューなら直接参照のように使える (feature = "from_deref" 等が有効時)
//! let len = pos_view.len(); // ViewRef<Positions> -> Positions -> Vec<f32> へ自動Deref
//!
//! // ViewMut を消費せずにループ内などで一時的に使い回す
//! for _ in 0..10 {
//!     let tmp_mut = v_mut.reborrow();        // 短い寿命で可変再借用
//!     let tmp_ref = v_mut.as_view_ref();     // 短い寿命で読み取り専用借用
//! }
//!
//! // 中身を構造体風にログ出力 (DumpFields)
//! println!("{:?}", v_ref);
//! ```
//!
//! ## 4: 必要な一部だけを抜き出す (narrow)
//!
//! 大きなビュー (例: `ViewMut<(Positions, Velocities, Healths)>`）を、子関数に渡すために小さく切り出す。
//!
//! ```ignore
//! // ViewRef から (Copy なので元の寿命 'a のまま)
//! let sub_ref = v_ref.narrow::<(Velocities, Positions), _>();
//!
//! // ViewMut から一時的に借りる (親は生き残る)
//! let mut sub_mut = v_mut.narrow::<(Healths, Positions), _>();
//! let sub_ro = v_mut.narrow_ref::<Velocities, _>(); // 読み取り専用
//!
//! // ViewMut を消費して元の長い寿命 'a を維持したまま抜き出す
//! let owned_sub = v_mut.into_narrow::<(Healths, Positions), _>();
//! ```
//!
//! 2つ目の `_` に位置 `Idx<N>` が自動推論され、`ViewMut` 系では `AssertUnique` が同じ要素の二重取り出しをコンパイルエラーにする。
//!
//! ## 5: 1つのビューを可変と不変複数に分割、実行する (`split_view` / `run`)
//!
//! 1つの大きな `ViewMut` の中身を、ここは可変、ここは読み取り専用と混ぜて同時に複数取り出したいときに使う。
//!
//! ```ignore
//! // 変数として分割して受け取る (一時借り / 消費版は into_split_view)
//! let (mut pos, vel, hp_ro): (ViewMut<Positions>, ViewRef<Velocities>, ViewRef<Healths>)
//!     = big_view_mut.split_view();
//!
//! // クロージャや子関数を直接流して実行する (ViewRef にも同じ .split_view() / .run() あり)
//! big_view_mut.run(|mut pos: ViewMut<Positions>, vel: ViewRef<Velocities>| {
//!     ...
//! });
//! ```
//!
//! `TagMut` / `TagRef` (`Marker`) と `Indices` が推論され、`AssertSplitValid` が不変同士の重複はOK、可変が絡む重複はコンパイルエラーと判定する。
//!
//! ## 6: 別々のビューを合体させてまとめて処理する (`ViewGroupExt` / `with_*`)
//!
//! 異なる Store や場所から借りてきた複数のビューを合体させて、5のように分割、実行する。
//!
//! ```ignore
//! // A: タプルに束ねてそのまま実行/分割 (2〜4個、MutとRefの順不同)
//! (&mut view_mut_1, view_ref_2, &mut view_mut_3).run(
//!     |mut p: ViewMut<Positions>, c: ViewRef<Config>, mut h: ViewMut<Healths>| {
//!         ...
//!     }
//! );
//!
//! // B: 元のビューを消費して値チェーンで合成し、あとで使う
//! let merged = view_mut_1.with_ref(view_ref_2).with_mut(view_mut_3);
//! let (p, c, h) = merged.into_split_view();
//! ```
//!
//! `MutPair` / `MutRefPair` / `RefMutPair` / `RefPair` で木構造を作り、`PairLeft (2n)` / `PairRight (2n+1)` の全単射によって、別ソースの要素同士が衝突せずに同じ重複チェックを通過する。
//!
//! ## 7: 型の違う全要素に同じ処理を一括適用する (`visit`)
//!
//! ビューに入っている型の異なる全カラムに対して、共通のトレイト経由でバッチ処理 (一括クリア、サイズ集計など) を回す。
//!
//! ```ignore
//! // ViewRefVisitor / ViewMutVisitor / TryView*Visitor を実装した Visitor を渡す
//! v_ref.visit(&mut my_visitor);          // 全要素を読み取り走査
//! v_mut.visit(&mut my_visitor);          // ViewMut からも読み取り走査できる
//! v_mut.visit_mut(&mut my_mut_visitor);  // 全要素を可変走査
//!
//! // ControlFlow::Break で途中中断できる版
//! let flow = v_mut.try_visit_mut(&mut my_try_visitor);
//! ```
//!
//! Orphan Rule 回避のため、元の型ではなく内部の生ポインタ `*const T` / `*mut T` とそのタプルに対する `VisitRefPtrs` / `VisitMutPtrs` として再帰実行される。
//!
//! ---
//!
//! ## コンパイル時チェック
//!
//! ### 対比表
//!
//! | 役割 | Store から取り出す (`store.rs`) | View から絞り込む (`mixed_view.rs`) | View を分割・実行する (`split.rs`) |
//! | :--- | :--- | :--- | :--- |
//! | 申請書（アクセス一覧の型） | `BorrowAccessSpec<Store>` | `ViewNarrowAccess<Indices>` | `SplitAccessSpec` |
//! | 起動装置（`const OK: ()`） | `AssertNoConflict<Store, Spec>` | `AssertViewNarrow<Sub, Indices>` | `AssertSplitValid<Spec>` |
//! | 中身が使う検証データ | `AccessNode`（Store の区間 `RangeNode`） | `PathAccessNode`（View のパス `PathTree`） | `PathAccessNode`（View のパス `PathTree`） |
//! | 全部 `Mut` の単発メソッド用 | `BorrowMutSpec<M, Path>`<br>（`store.borrow_mut()` 用） | `AssertViewNarrowValid<Indices>`<br>（`view.narrow_mut()` 用） | （なし） |
//!
//! - Store から抜くとき: `BorrowAccessSpec`（or `BorrowMutSpec`） -> `AssertNoConflict::OK`
//! - View から `narrow`（`Mut`/`Ref` 混在可）するとき: `ViewNarrowAccess` -> `AssertViewNarrow::OK`
//! - View から `narrow_mut`（全部 `Mut`）するとき: `ViewPathList` -> `AssertViewNarrowValid::OK`
//! - View から `split_view` / `run` するとき: `SplitAccessSpec` -> `AssertSplitValid::OK`
//!
//! ### それぞれの役割
//!
//! #### `BorrowAccessSpec` ≒ `ViewNarrowAccess`（申請書トレイト）
//!
//! どちらも、これから誰を `Mut`（`true`）で、誰を `Ref`（`false`）で借りるのか、という定数配列をコンパイラに渡すための窓口トレイト。
//!
//! - `BorrowAccessSpec`: `const ENTRIES: &'static [AccessNode]` を持つ（`Task` や `BorrowOutput` が `type Spec` としてこれを実装した型を返す）。
//! - `ViewNarrowAccess`: `const ACCESS: &'static [PathAccessNode]` を持つ（`Sub` 自身が `Mut<...>` / `Ref<...>` なので直接実装される）。
//!
//! #### `AssertNoConflict` ≒ `AssertViewNarrow`（チェックの起動装置）
//!
//! どちらも `PhantomData` を持った空構造体で、`pub const OK: () = ...` の中で `const fn` の衝突チェックを走らせる同じ仕組み。
//!
//! - `AssertNoConflict`: `assert_no_access_conflicts(Spec::ENTRIES)` を評価する。
//! - `AssertViewNarrow`: `assert_no_path_access_conflicts(Sub::ACCESS)` を評価する。
//!
//! #### `BorrowMutSpec` と `AssertViewNarrowValid` は少しアプローチが違う
//!
//! この2つはどちらも返り値が `ViewMut` オンリーの単発メソッド用という点で目的は同じだけど、借用チェッカーへの流し方が異なる。
//!
//! - `BorrowMutSpec<M, Path>`（`store.borrow_mut()` 用）= アダプター方式
//!   - `borrow_mut` は `FetchMut` を直接呼ぶが、`FetchMut` 自体は `M::RANGES`（`true`/`false` ラベルのない範囲の配列）しか持っていない。
//!   - そこで `BorrowMutSpec` という仮の申請書で `AccessNode::Group(M::RANGES, true)` と `true`（Mut）のラベルを貼り、汎用チェッカーである `AssertNoConflict` のパイプラインに合流させている。
//! - `AssertViewNarrowValid<Indices>`（`view.narrow_mut()` 用）= ショートカット方式
//!   - 一方 `narrow_mut` は、`PathAccessNode::Group(Indices::TREES, true)` のような仮の申請書を作って `AssertViewNarrow` に合流させるのではなく、専用の起動装置 `AssertViewNarrowValid` を使って直接 `assert_path_list_internal_disjoint(Indices::TREES)` を叩いている。
//!
//! `BorrowMutSpec` も内部的には `assert_access_node_internal` を通って `assert_group_internal_disjoint(M::RANGES)` 1回だけを呼ぶため、やっていることは `AssertViewNarrowValid` と同じ。
//!
//! 開発の経緯で、最初は `store.rs` では Store のチェックは全部 `AssertNoConflict` 1本に集約するという方針でアダプター型（`BorrowMutSpec`）を作り、後から追加された `mixed_view.rs` では `narrow_mut` は全部可変確定なのだから、直接 `disjoint` 呼べば型が1個減るためショートカットした。
//!
//! ---
//!
//! ## 事前生成:
//! [generated モジュール](crate::generated)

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
/// `view-N` feature フラグで N 連タプルまでの実装を有効化。
///
/// ## `view_target_*.rs`
///
/// - タプルへの [`RefTarget`], [`MutTarget`] の実装。
/// - [`RefTarget`], [`MutTarget`] は入れ子可。
/// - [`ViewRef::new`], [`ViewMut::new`] は逆推論が失敗しやすいため `From` を実装する。ただし、`From` は入れ子は許可せず、フラットなタプルから作る専用ルートとする。
/// - `unsafe { Self::from_ptrs(...) }`
///   - トレイト境界で `ConstPtrs = *const P0` とは縛っているものの、`P0::Refs<'a> が &'a P0` であることまではトレイト境界で縛っていない。もし `new` を呼ぶと型が一致するか保証できないと怒られる。
///   - [`ViewMut`] の方で `From<(&'a mut P0, &'a mut P1)>` を受け取るとき、`refs.0` と `refs.1` が同じ変数への可変参照ではないことは、関数に渡される時点で借用チェッカーがすでに保証済みなので、この unsafe は安全が保証されている。
///
/// ---
///
/// ## `narrow_*.rs`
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
///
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
/// 4: ポインタを取り出して合体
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
///
/// `From::get_ref_ptrs(ptrs)`:
///
/// 将来、`From` が別のトレイトで同名のメソッドを持っていても衝突しないようにするため、完全修飾構文で `<From as HasColRef<S0, I0>>::get_ref_ptrs(ptrs)` と書く。
///
/// 入れ子タプルが入っていても安全が保たれる理由:
///
/// `HasColMut<P0, Idx<0>>` は、親タプルの1階層目の要素だけを見ている (`P0` の内側までは潜らない) 。
///
/// `((A, B), C)` のような入れ子から `A` 単体を抜き出すことはできず、抜き出せるのはトップレベルの `(A, B)` 塊か `C` だけ。
///
/// これにより、外側の `(A, B)` と内側の `A` を同時に抜き出してしまい、 `usize` の位置比較をすり抜けるといった抜け道も構造上防がれている。
///
/// ---
///
/// `view_split.rs`
///
/// 1要素は2パターン、、2要素は4パターン、3要素は8パターン... と、すべての組み合わせを総当たりで事前生成。
///
/// もし間に共通のジェネリックトレイトを挟むと、利用者が `view.run(|pos: ViewMut<Pos>, vel: ViewRef<Vel>| { ... })` と書いたとき、コンパイラが `pos` や `vel` から `T0` や `T1` を逆算出来ない可能性がある (型注釈が必要になる)。
///
/// `SplitAccessSpec` はコンパイル時定数 (`const ENTRIES: &'static [...]`)。
/// 事前生成してしまえば、1つ1つに直接 `&[(I0::POSITIONS, true), (I1::POSITIONS, false)]` とリテラル配列をベタ書きできるので楽。
///
/// どのブロックも必ず次の3つが1セットになっている (`(Mut, Ref)` のパターンの場合) 。
///
/// 1: `SplitAccessSpec`
///
/// ```ignore
/// const ENTRIES: &'static [(&'static [usize], bool)] = &[
///     (<I0 as FieldIdxList>::POSITIONS, true),  // TagMut なので true
///     (<I1 as FieldIdxList>::POSITIONS, false), // TagRef なので false
/// ];
/// ```
/// `TagMut` なら `true`、`TagRef` なら `false` を並べた配列を作る。
///
/// 2: `ViewTask` (run 用)
///
/// `ptrs` から 0番目を `ViewMut` として、1番目を `ViewRef` として切り出し、渡されたクロージャ `self(arg0, arg1)` を呼ぶ。
///
/// 3: `ViewSplitOutput` (split_view 用)
///
/// 同じように `ptrs` から切り出した `(ViewMut, ViewRef)` をタプルに詰めて返す。
///
/// **Note**:
///
/// 1要素版だけは `for (ViewMut<'a, T0>,)` (1要素タプル) ではなく `for ViewMut<'a, T0>` (素のビュー単体) に対して実装しているので、`let pos: ViewMut<Pos> = view_mut.split_view();` のようにタプルなしでも受け取れる。
///
/// `ViewTask` の `where` について:
///
/// ```ignore
/// F: for<'a> FnMut(ViewMut<'a, T0>, ViewRef<'a, T1>) -> Out
/// ```
///
/// 渡される関数 `F` は、どんなに短いライフタイム `'a` の `ViewMut<'a, T0>` と `ViewRef<'a, T1>` を渡されても動く関数でなければならない。
///
/// - クロージャの中で受け取った `ViewMut<'a, T0>` を、クロージャの外の変数にこっそり保存して持ち逃げしようとすると、`'a` は一瞬しか生きない可能性があるから外に出せないとコンパイラが止めてくれる。
/// - `fn update(pos: ViewMut<Pos>, vel: ViewRef<Vel>)` のようにライフタイムを一切書かずに定義した関数でも、そのまま `view_mut.run(update)` に渡せる。
///
/// `TagMut<T0>` の中に T0 が入っている理由:
///
/// `SplitAccessSpec` の中では `T0` や `T1` を使っていない（使っているのは `I0` と `I1` だけ）。
///
/// `TagMut<T0>` に `T0` が入っているのは必須。
///
/// `ViewTask<From, (TagMut<T0>,), (I0,), Out>` の `impl` 宣言において、`T0` がトレイトの引数リストの中に登場していないと、使われていない型パラメータ `T0` があるとしてコンパイルエラーになる。
///
/// `Marker` の中に `(TagMut<T0>, TagRef<T1>)` として `T0`, `T1` を入れることでこの制約をクリアしている。
///
/// ---
///
/// `view_ref_split.rs`
///
/// 読み取り専用（不変参照）同士は、同じデータを何度借りても100%安全。
///
/// `ViewRef` から切り出すものはすべて `ViewRef` なので、重複チェック (`FieldIdxList` や `assert_no_split_conflicts`) をする必要がない。
///
/// そのため、`(ViewRef<Pos>, ViewRef<Pos>)` のように同じ型を2回受け取ってもコンパイルが通る。
///
/// また `TagMut` と混ぜる必要がないので、要素数Nに対して2のN乗通り展開しなくて済み、1個, 2個, 3個, 4個... と1パターンずつしかない。
///
/// **Note**:
///
/// `TagRef<T0>` は `ViewMut` 版と同じ理由。
///
/// 実は `ViewRef` は `Copy` なので、`narrow` を2回呼ぶだけでも同じことができる。わざわざ `ViewRef` に同じ `split_view` と `run` を用意しているのは、`ViewMut` と操作感を揃えるため。
///
/// `view_mut.run(my_readonly_fn)` と書いていた処理の元データを `ViewRef` に変えても、呼び出し側の `view_ref.run(my_readonly_fn)` を書き直さずにそのまま動かせるようになる。
///
/// ---
///
/// `view_groups.rs`
///
/// 実際の呼び出し方
///
/// ```ignore
/// // ViewMut には &mut を付ける（消費しないので終わった後も使い回せる）
/// // ViewRef は Copy なのでそのまま渡せる
/// (&mut view_mut_a, view_ref_b).run(|mut a, b| {
///     ...
/// });
///
/// // 終わったあとも view_mut_a と view_ref_b はまだ生きているので続けて使える
/// let (x, y): (ViewMut<Pos>, ViewRef<Vel>) = (&mut view_mut_a, view_ref_b).split_view();
/// ```
///
/// **Note**:
///
/// もし `ViewMut` まで値渡しにしてしまうと、1回 `.run()` を呼んだだけで `view_mut_a` が消滅してしまう。
///
/// かといって `ViewRef` にまで毎回 `&` を付けさせるのも面倒。
///
/// だから `ViewMut` は借用で `ViewRef` はコピーで受け取れるようにして書きやすくしている。
///
/// また、間違って `(&mut view_mut_a, &mut view_mut_a)` と同じ変数を2回タプルに入れようとしても、借用チェッカーが即座に止めてくれる。
///
/// `'out`, `'l0`, `'l1` について:
///
/// - `'l0`: 1番目のビュー（`v0`）がもともと持っている寿命
/// - `'l1`: 2番目のビュー（`v1`）がもともと持っている寿命
///   - 別々のストアから借りてきた場合、寿命が違う可能性があるので `'l0` と `'l1` に分けている。
/// - `'out`: `.split_view()` で新しく切り出されて返ってくるビューの寿命
///
/// | パターン | タプルの型 | `where` 句の寿命制約 | 理由 |
/// | :--- | :--- | :--- | :--- |
/// | `(Mut, Mut)` | `(&'out mut ViewMut<'l0, T0>, &'out mut ViewMut<'l1, T1>)` | なし | `&'out mut ViewMut<'l0, ...>` と書いた時点で、Rustが自動で `'l0: 'out`（元の方が長生き）を保証してくれるから |
/// | `(Mut, Ref)` | `(&'out mut ViewMut<'l0, T0>, ViewRef<'l1, T1>)` | `'l1: 'out` | `ViewRef` は `&'out` が付いてないので、明示的に`'l1` は `'out` より長生きと書かないと、返り値が寿命切れの参照になる危険がある |
/// | `(Ref, Mut)` | `(ViewRef<'l0, T0>, &'out mut ViewMut<'l1, T1>)` | `'l0: 'out` | 同上（左側が `ViewRef` なので `'l0: 'out` が必要） |
/// | `(Ref, Ref)` | `(ViewRef<'l0, T0>, ViewRef<'l1, T1>)` | `'l0: 'out, 'l1: 'out` | 両方 `ViewRef` なので、切り出した結果 `'out` は `'l0` と `'l1` の短い方までに制限される |
///
/// もし `&mut` で一時借りするのではなく、元の `ViewMut` を消費して元の寿命のまま合体させたいときは、
/// `view_mut_a.with_ref(view_ref_b).into_split_view()` を使う。
///
/// ---
///
/// `task.rs`
///
/// `view_split.rs` と同じ構造。
///
/// | 役割 | `ViewMut::split_view` / `run` 版 | `ViewStore::borrow` / `run` 版（`ViewStore`） |
/// | :--- | :--- | :--- |
/// | 取り出す道具 | `ExtractMut` / `ExtractRef` | `FetchMut` / `FetchRef` |
/// | 場所の型 | `I0`（`Idx<N>` など） | `P0`（`Leaf` / `Step<FIELD_IDX, Tail>`） |
/// | 申請書 | `SplitAccessSpec`（`usize`配列） | `BorrowAccessSpec<Store>`（`RangeNode`配列） |
///
/// **Note**:
///
/// ```ignore
/// let ptr = ::core::ptr::from_mut(store);
/// self(
///     unsafe { ViewMut::from_ptrs(<T0 as FetchMut<Store, P0>>::fetch_mut_ptrs(ptr)) },
///     unsafe { ViewRef::from_ptrs(<T1 as FetchRef<Store, P1>>::fetch_ref_ptrs(ptr)) }
/// )
/// ```
///
/// もし引数の位置で毎回 `from_mut(store)` を2回呼んでしまうと、2回目の `from_mut(store)` のタイミングで `store: &mut Store` がもう一度使われたとみなされ、1回目に作ったポインタのアクセス権が取り消されて未定義動作になる。
///
/// ---
///
/// `fetch_*.rs`
///
/// `RangeNode::Group` がどう繋がっているか:
///
/// 以下のように、`FetchMut` / `FetchRef` のタプル版では、各要素が持っている `RANGES` をそのまま `RangeNode::Group(...)` で包んで並べるだけにしている。
///
/// ```ignore
/// const RANGES: &'static [RangeNode] = &[
///     RangeNode::Group(T0::RANGES),
///     RangeNode::Group(T1::RANGES),
/// ];
/// ```
///
/// - もし `T0` が単体カラム `Pos` なら `Group(&[Span(0, 1)])`
/// - もし `T0` がさらにタプル `(Pos, Vel)` なら `Group(&[Group(&[Span(0, 1)]), Group(&[Span(1, 1)])])`
///
/// `Group` で包んで木構造にしてそのまま渡すことで、深くネストしたタプル `ViewMut<((Pos, Vel), Hp)>` でも `store.borrow()` / `store.run()` できるようしている。
///
/// ---
///
/// `visit_*.rs` ("visitor" フラグ有効時)
///
/// 入れ子のタプル (`MutPair` やネストビュー) も自動で潜る。
///
/// ```ignore
/// impl<P0: VisitRefPtrs<V>, P1: VisitRefPtrs<V>, V: ?Sized> VisitRefPtrs<V> for (P0, P1)
/// ```
///
/// `P0: *const ...` ではなく `P0: VisitRefPtrs<V>` (再帰的) になっているため、以下のどれに対しても深さ優先 (左から順番) ですべての末端ポインタを自動走査する。
/// - フラットなタプル `(*const A, *const B)`
/// - 入れ子のタプル `((*const A, *const B), *const C)`
/// - 空タプルを含む `(*const A, ())`
///
/// `try_visit_*` の方では、`P0` で `Break(b)` が返ってきた瞬間に `P1` 以降を一切実行せずに即 `return` している。
///
/// `?` 演算子と同じ動作だが、自動生成コードのためトレイト解決を省いて明示的に `if let` で展開している。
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
///` ViewRef<'a, (A, B, C)>` ＝ 実質 `(&'a A, &'a B, &'a C)` のこと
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
