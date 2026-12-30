#![allow(clippy::doc_markdown)]

//! `michiu_view` クレート向けの proc-macro 群を提供するクレート。
//!
//! 通常は `michiu_view` 側の `macros` feature（デフォルト有効）を通じて再エクスポートされるため、
//! ユーザーコードからは `michiu_view::{ViewCol, ViewStore, view_fn, view_borrow, view_split, view_struct}` として利用する。
//!
//! ## 提供マクロ一覧
//!
//! ### Derive マクロ
//! | マクロ | 概要 |
//! | :--- | :--- |
//! | [`#[derive(ViewCol)]`](derive_view_col) | 単体カラム型に `RefTarget` / `MutTarget` / `Fetch*` / `Extract*` 一式を実装（ジェネリクス非対応） |
//! | [`#[derive(ViewStore)]`](derive_view_store) | 階層的 Store 構造体に `ViewStore` / `BorrowStoreCol` および Store 丸ごと借用用トレイト一式を実装 |
//!
//! ### 属性・関数マクロ（ローカル構造体展開）
//! | マクロ | 概要 |
//! | :--- | :--- |
//! | [`#[view_fn]`](view_fn) | 関数シグネチャを維持したまま、`ViewMut` / `ViewRef` / `View` 引数を名前付きフィールドのローカル構造体（単体は直接参照）へ展開 |
//! | [`view_borrow!`](view_borrow) | Store から 1〜複数ビューを借用しつつ、即座にローカル構造体（単体は直接参照）へ展開 |
//! | [`view_split!`](view_split) | 既存のビューまたは `ViewGroupExt` タプルを分割しつつ、即座にローカル構造体（単体は直接参照）へ展開 |
//! | [`view_struct!`](view_struct) | すでにスコープ内にあるビュー変数をローカル構造体（単体は直接参照）へシャドーイング展開 |
//!
//! ## ローカル展開マクロ共通仕様（`view_borrow!` / `view_split!` / `view_struct!`）
//!
//! - **バインディング構文**: `[mut] 変数名: (mut | ref | view) 型`（`{ ... }` で複数指定可）
//!   - 2要素以上のタプル、および `Mut<(A, B)>` 等のネストタプルは、型名のスネークケース（または `as alias`）をフィールド名とするローカル構造体へ展開され、通常のフィールド分割借用や `.narrow()` / `.split_view()` / `.run()` / `.visit()` 等が使える。
//!   - 単体型および 1要素タプル `(T,)` はローカル構造体で包まず、直接 `&T` / `&mut T` へ `unpack()` される。
//!   - `view (...)` 内の要素は裸の `Mut<...>` または `Ref<...>` でラップして指定する（パス修飾なしの `Mut`/`Ref`）。
//! - **Clippy**: 関数内にローカル構造体と `impl` を展開するため、`clippy::pedantic` 等を有効にしている場合は呼び出し元関数に `#[allow(clippy::items_after_statements)]` が必要になる場合がある（生成ブロック内には自動付与済み）。

use proc_macro::TokenStream;

mod local_view;
mod view_col;
mod view_fn;
mod view_macros;
mod view_store;

/// 呼び出し元クレートの状況に応じて `michiu_view::__private` へのパスを解決する。
///
/// 外部クレートが `michiu_view` をリネームして依存している場合にも追従し、
/// `michiu_view` クレート自身のテスト等からは `extern crate self as michiu_view;` 経由で解決する。
pub(crate) fn private_root() -> proc_macro2::TokenStream {
    match proc_macro_crate::crate_name("michiu_view") {
        Ok(proc_macro_crate::FoundCrate::Name(name)) => {
            let ident = quote::format_ident!("{name}");
            quote::quote!(::#ident::__private)
        }
        Ok(proc_macro_crate::FoundCrate::Itself) | Err(_) => {
            quote::quote!(::michiu_view::__private)
        }
    }
}

/// 指定された単体カラム型に対して `michiu_view` のコアトレイト一式（`RefTarget` 〜 `ExtractMutFromView`）を生成する。
///
/// ジェネリクス・ライフタイムパラメータを持つ型には非対応（`Vec<T>` 等をラップした具体型 NewType として定義すること）。
///
/// # Examples
///
/// ```ignore
/// #[derive(ViewCol, Default)]
/// pub struct Positions(pub Vec<f32>);
/// ```
#[proc_macro_derive(ViewCol)]
pub fn derive_view_col(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    view_col::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// 指定された名前付きフィールド構造体に対して `ViewStore` / `BorrowStoreCol` および Store 丸ごと借用用のコアトレイト一式を生成する。
///
/// ジェネリクス非対応。同一 Store 内の通常カラム型が重複している場合は展開時にコンパイルエラーとなる。
///
/// ## フィールド属性
/// - 属性なし / `#[view(col)]`: 個別借用可能な通常カラム（幅 1）
/// - `#[view(sub)]`: ネストされた別 `ViewStore` として階層貫通を有効化
/// - `#[view(opaque)]`: 個別借用の対象外（Store 丸ごと借用時のみアクセス可能。最小 `SLOT_COUNT = 1` は保証）
///
/// # Examples
///
/// ```ignore
/// #[derive(ViewStore)]
/// struct WorldStore {
///     #[view(sub)]
///     physics: PhysicsStore,       // 他の ViewStore
///     #[view(opaque)]
///     cache: HashMap<u64, u64>,    // ViewCol を実装しない内部データ
///     hp: Healths,                 // 属性なし（または #[view(col)]）で通常カラム
/// }
/// ```
#[proc_macro_derive(ViewStore, attributes(view))]
pub fn derive_view_store(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    view_store::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// `ViewMut` / `ViewRef` / `View` 引数を受け取る関数の先頭にローカル構造体展開を差し込み、元の引数名をシャドーイングして通常のフィールド分割借用を可能にする属性マクロ。
///
/// - 2要素以上のタプル（または `Mut<(A, B)>` 等のネストタプル）は、
///   ブロックローカルな構造体 `__LocalViewStruct<'__view>` へ展開される。
///   フィールド名は元の型名のスネークケース、または `alias(...)` で指定した別名が使われる。
/// - 単体引数および 1要素タプル `(T,)` は構造体化せず、直接 `&T` / `&mut T` へ `unpack()` される。
/// - 関数シグネチャ自体は一切書き換えないため、そのまま `store.run(fn)` 等へ渡せる。
///
/// ## 自動生成されるメソッド
/// - `ViewMut` / `View`（`Mut` を含む）: `as_view`, `into_view`, `narrow`, `narrow_ref`, `split_view`, `run`, `with_ref`, `with_mut`, `with_view`（`ViewMut` 時は `as_view_ref`、`View` 時は `narrow_mut` も含む）
/// - `ViewRef` / `View`（`Ref` のみ）: `as_view`, `narrow`, `split_view`, `run`（`View` 時は `narrow_ref` も含む）
/// - `visitor` feature 有効時: `visit`, `try_visit`（全要素が `Mut` のときのみ `visit_mut`, `try_visit_mut` も生成）
///
/// # Examples
///
/// ```ignore
/// #[view_fn]
/// // #[view_fn(alias(mod_a::Positions = a_pos))]
/// fn update_physics(mut view: ViewMut<(Positions, Velocities)>, dt: f32) {
///     // 型名をスネークケースにしたフィールド名で直接アクセス（通常の構造体分割借用が効く）
///     for i in 0..view.positions.len() {
///         view.positions[i] += view.velocities[i] * dt;
///     }
///
///     // narrow / split_view / run / visit 等もそのまま呼び出し可能
///     view.run(|v: ViewRef<Velocities>| {
///         let _ = v.unpack();
///     });
/// }
/// ```
#[proc_macro_attribute]
pub fn view_fn(attr: TokenStream, item: TokenStream) -> TokenStream {
    let item_fn = syn::parse_macro_input!(item as syn::ItemFn);
    view_fn::expand(attr.into(), item_fn)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// Store からビューを借用（`borrow()` / `borrow_ref()`）し、即座にローカル構造体（単体時は直接参照）へ展開するマクロ。
///
/// 1バインディングかつ `ref` 指定のときのみ `borrow_ref()` を呼ぶため、不変参照 `&Store` のまま利用できる。
/// それ以外（`mut` / `view` または複数バインディング）は `borrow()` を呼ぶため可変参照が必要。
/// フィールド名が衝突する場合は型名の後ろに `as alias` を指定できる。
///
/// # Examples
///
/// ```ignore
/// // 単体 ref（&cx のまま利用可能）
/// view_borrow!(cx => deps: ref (Entities, DebugInfo));
///
/// // 複数同時借用（mut / ref / view 混在・as エイリアス可）
/// view_borrow!(cx => {
///     mut target: mut (mod_a::Dirty as a_dirty, mod_b::Dirty as b_dirty),
///     mixed: view (Mut<Positions>, Ref<Velocities>),
/// });
/// ```
#[proc_macro]
pub fn view_borrow(input: TokenStream) -> TokenStream {
    view_macros::expand_borrow(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// 既存のビュー（または `ViewGroupExt` タプル）を `.split_view()` で分割し、即座にローカル構造体（単体時は直接参照）へ展開するマクロ。
///
/// # Examples
///
/// ```ignore
/// view_split!(parent_view => {
///     mut pos_vel: mut (Positions, Velocities),
///     hp_ro: ref Healths,
/// });
///
/// // ViewGroupExt タプルもそのまま渡せる
/// view_split!((&mut view_mut_1, view_ref_2) => {
///     target: mut (Positions, Healths),
///     deps: ref Config,
/// });
/// ```
#[proc_macro]
pub fn view_split(input: TokenStream) -> TokenStream {
    view_macros::expand_split(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// すでにスコープ内に存在する `ViewMut` / `ViewRef` / `View` 変数をシャドーイングし、ローカル構造体（単体時は直接参照）へ展開するマクロ（[`#[view_fn]`](view_fn) のローカル変数版）。
///
/// クロージャ内や関数途中のブロック内など、`#[view_fn]` を付けられない箇所でフィールド分割借用を行いたいときに使用する。
///
/// # Examples
///
/// ```ignore
/// world.run(|target: ViewMut<(Positions, Velocities)>, deps: ViewRef<(Entities, DebugInfo)>| {
///     view_struct!(
///         mut target: mut (Positions, Velocities),
///         deps: ref (Entities, DebugInfo),
///     );
///
///     if deps.entities.is_empty() {
///         for i in 0..target.positions.len() {
///             target.positions[i] += target.velocities[i];
///         }
///     }
/// });
/// ```
#[proc_macro]
pub fn view_struct(input: TokenStream) -> TokenStream {
    view_macros::expand_struct(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
