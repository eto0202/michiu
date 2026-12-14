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

#[proc_macro_derive(DodCol)]
pub fn derive_dod_col(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    dod_col::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[proc_macro_derive(DodStore, attributes(dod))]
pub fn derive_dod_store(input: TokenStream) -> TokenStream {
    let input = syn::parse_macro_input!(input as syn::DeriveInput);
    dod_store::expand(&input)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}

#[proc_macro_attribute]
pub fn dod_fn(attr: TokenStream, item: TokenStream) -> TokenStream {
    let item_fn = syn::parse_macro_input!(item as syn::ItemFn);
    dod_fn::expand(attr.into(), item_fn)
        .unwrap_or_else(syn::Error::into_compile_error)
        .into()
}
