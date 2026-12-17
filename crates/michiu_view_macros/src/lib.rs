use proc_macro::TokenStream;

mod dod_col;
mod dod_fn;
mod dod_store;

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
#[proc_macro_derive(DodCol)]
pub fn derive_dod_col(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    dod_col::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// 指定された構造体に対して `michiu_view` クレートのコアトレイトを生成する。
///
/// # Examples
///
/// ```ignore
/// #[derive(DodStore)]
/// struct WorldStore {
///     #[dod(sub)]
///     physics: PhysicsStore, // 他の DodStore
///     #[dod(opaque)]
///     cache: HashMap<u64, u64>, // DodCol を実装しない
///     hp: Healths, // 属性なし（または #[dod(col)]）で通常カラム
/// }
/// ```
#[proc_macro_derive(DodStore, attributes(dod))]
pub fn derive_dod_store(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    dod_store::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

/// `ViewMut<(Positions, Velocities)>` のようなタプルビューを受け取る関数の中で、
/// 中身を名前付きフィールドの構造体として関数先頭に差し込んでシャドーイングする。
/// 
/// フィールド名は元の型名のスネークケース、あるいは `alias` で指定した名前が使用される。
/// 
/// ```ignore
/// #[dod_fn(alias(Positions = pos))]
/// ```
/// 
/// `__DodView_view` に対しても `narrow`, `narrow_ref`, `split_view`, `run`, `with_ref`, `with_mut`, `visit`, `try_visit`, `visit_mut`, `try_visit_mut`, `as_view`, `into_view` を自動実装している。
/// 
/// # Examples
/// 
/// ```ignore
/// #[dod_fn]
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
/// 1. 関数ローカルな構造体 `struct __DodView_view<'__dod> { positions: &'__dod mut Positions, velocities: &'__dod mut Velocities }` を定義。
/// 2. `let (__dod_view_0, __dod_view_1) = view.unpack();` で一度分解する。
/// 3. `let mut view = __DodView_view { positions: __dod_view_0, velocities: __dod_view_1 };` で元の引数名 `view` を上書きする。
#[proc_macro_attribute]
pub fn dod_fn(attr: TokenStream, item: TokenStream) -> TokenStream {
    let item_fn = syn::parse_macro_input!(item as syn::ItemFn);
    dod_fn::expand(attr.into(), item_fn)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
