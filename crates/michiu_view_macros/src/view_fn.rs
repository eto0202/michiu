use crate::local_view::{
    ViewKind, build_flatten_tree_from_type, gen_unpack_binding_stmt, normalize_type,
};
use proc_macro2::TokenStream;
use quote::quote;
use std::collections::HashMap;
use syn::{
    Block, Error, FnArg, GenericArgument, Ident, ItemFn, Pat, PathArguments, Result, Token, Type,
    parse::Parser,
};

// ユーザーが fn update(mut view: ViewMut<(Positions, Velocities)>) と書いたとき、
// そのままシグネチャに mut を残すと、先頭で即 .unpack() されてシャドーイングされるため、
// コンパイラが unused_mut 警告を出してしまう。
// 
// そこで引数側の mut を外し、シャドーイング側（local_view.rs）で #[allow(unused_mut)] let mut view = ... に付け替えることで警告を抑止する。
pub fn expand(attr: TokenStream, mut item_fn: ItemFn) -> Result<TokenStream> {
    let aliases = parse_aliases(attr)?;
    let root = crate::private_root();
    let mut prelude_tokens: Vec<TokenStream> = Vec::new();

    for input in &mut item_fn.sig.inputs {
        let FnArg::Typed(pat_type) = input else {
            continue;
        };

        let Some((kind, inner_ty)) = extract_view_target(&pat_type.ty) else {
            continue;
        };

        let Pat::Ident(pat_ident) = pat_type.pat.as_mut() else {
            return Err(Error::new_spanned(
                &pat_type.pat,
                "`#[view_fn]` requires a simple identifier pattern for View arguments.",
            ));
        };

        pat_ident.mutability = None;
        let arg_ident = &pat_ident.ident;

        let tree = build_flatten_tree_from_type(kind, inner_ty, arg_ident, &aliases)?;
        let stmt =
            gen_unpack_binding_stmt(kind, arg_ident, &quote!(#arg_ident), inner_ty, &tree, &root);
        prelude_tokens.push(stmt);
    }

    if !prelude_tokens.is_empty() {
        let prelude_block: Block = syn::parse2(quote!({ #(#prelude_tokens)* }))?;
        let mut new_stmts = prelude_block.stmts;
        new_stmts.append(&mut item_fn.block.stmts);
        item_fn.block.stmts = new_stmts;
    }

    Ok(quote!(#item_fn))
}

fn parse_aliases(attr: TokenStream) -> Result<HashMap<String, Ident>> {
    let mut aliases = HashMap::new();
    if attr.is_empty() {
        return Ok(aliases);
    }

    let parser = syn::meta::parser(|meta| {
        if meta.path.is_ident("alias") {
            let content;
            syn::parenthesized!(content in meta.input);
            while !content.is_empty() {
                let ty: Type = content.parse()?;
                content.parse::<Token![=]>()?;
                let alias_ident: Ident = content.parse()?;
                aliases.insert(normalize_type(&ty), alias_ident);
                if content.peek(Token![,]) {
                    content.parse::<Token![,]>()?;
                }
            }
            Ok(())
        } else {
            Err(meta.error("unknown attribute in `#[view_fn]`; expected `alias(...)`"))
        }
    });

    parser.parse2(attr)?;
    Ok(aliases)
}

fn extract_view_target(ty: &Type) -> Option<(ViewKind, &Type)> {
    let Type::Path(type_path) = ty else {
        return None;
    };
    let last_seg = type_path.path.segments.last()?;

    let kind = if last_seg.ident == "ViewMut" {
        ViewKind::Mut
    } else if last_seg.ident == "ViewRef" {
        ViewKind::Ref
    } else if last_seg.ident == "View" {
        ViewKind::View
    } else {
        return None;
    };

    let PathArguments::AngleBracketed(args) = &last_seg.arguments else {
        return None;
    };

    let inner_ty = args.args.iter().rev().find_map(|arg| match arg {
        GenericArgument::Type(t) => Some(t),
        _ => None,
    })?;

    Some((kind, inner_ty))
}
