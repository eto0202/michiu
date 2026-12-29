use proc_macro::TokenStream;

mod local_view;
mod view_col;
mod view_fn;
mod view_macros;
mod view_store;

/// 呼び出し元クレートの状況に応じて `michiu_view::__private` へのパスを解決する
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

/// 指定された型に対して `michiu_view` クレートのコアトレイトを生成する。
///
/// ジェネリクス禁止。
#[proc_macro_derive(ViewCol)]
pub fn derive_view_col(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    view_col::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// 指定された構造体に対して `michiu_view` クレートのコアトレイトを生成する。
///
/// # Examples
///
/// ```ignore
/// #[derive(ViewStore)]
/// struct WorldStore {
///     #[view(sub)]
///     physics: PhysicsStore, // 他の ViewStore
///     #[view(opaque)]
///     cache: HashMap<u64, u64>, // ViewCol を実装しない
///     hp: Healths, // 属性なし（または #[view(col)]）で通常カラム
/// }
/// ```
#[proc_macro_derive(ViewStore, attributes(view))]
pub fn derive_view_store(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    view_store::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// `ViewMut<(Positions, Velocities)>` のようなタプルビューを受け取る関数の中で、
/// 中身を名前付きフィールドの構造体として関数先頭に差し込んでシャドーイングする。
///
/// フィールド名は元の型名のスネークケース、あるいは `alias` で指定した名前が使用される。
///
/// ```ignore
/// #[view_fn(alias(Positions = pos))]
/// ```
///
/// `__View_view` に対しても `narrow`, `narrow_ref`, `split_view`, `run`, `with_ref`, `with_mut`, `visit`, `try_visit`, `visit_mut`, `try_visit_mut`, `as_view`, `into_view` を自動実装している。
///
/// # Examples
///
/// ```ignore
/// #[view_fn]
/// fn update_physics(view: ViewMut<(Positions, Velocities)>, dt: f32) {
///     // 型名をスネークケースにしたフィールド名で直接アクセス
///     // 通常のRust構造体のため、`positions` と `velocities` を同時に別々へ貸すことが出来る。
///     for i in 0..view.positions.len() {
///         view.positions[i] += view.velocities[i] * dt;
///     }
///
///     // view.narrow() や view.split_view() や view.visit() も使用可能。
///     view.run(|v: ViewRef<Velocities>| { ... });
/// }
/// ```
///
/// 差し込まれるコード:
///
/// 1. 関数ローカルな構造体 `struct __View_view<'__view> { positions: &'__view mut Positions, velocities: &'__view mut Velocities }` を定義。
/// 2. `let (__view_view_0, __view_view_1) = view.unpack();` で一度分解する。
/// 3. `let mut view = __View_view { positions: __view_view_0, velocities: __view_view_1 };` で元の引数名 `view` を上書きする。
#[proc_macro_attribute]
pub fn view_fn(attr: TokenStream, item: TokenStream) -> TokenStream {
    let item_fn = syn::parse_macro_input!(item as syn::ItemFn);
    view_fn::expand(attr.into(), item_fn)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[proc_macro]
pub fn view_borrow(input: TokenStream) -> TokenStream {
    view_macros::expand_borrow(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[proc_macro]
pub fn view_split(input: TokenStream) -> TokenStream {
    view_macros::expand_split(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[proc_macro]
pub fn view_struct(input: TokenStream) -> TokenStream {
    view_macros::expand_struct(input.into())
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
