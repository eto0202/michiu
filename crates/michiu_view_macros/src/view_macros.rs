use crate::local_view::{
    FlattenNode, ViewKind, gen_unpack_binding_stmt, register_unique_field, resolve_field_ident,
};
use proc_macro2::TokenStream;
use quote::{format_ident, quote};
use std::collections::{HashMap, HashSet};
use syn::{
    Error, Expr, Ident, Result, Token, Type, braced, parenthesized,
    parse::{Parse, ParseStream, Parser},
};

struct BindingItem {
    var_ident: Ident,
    kind: ViewKind,
    clean_target_ty: Type,
    tree: FlattenNode,
}

impl Parse for BindingItem {
    fn parse(input: ParseStream<'_>) -> Result<Self> {
        // 先頭の `mut`（書いても書かなくてもOK）を許容
        if input.peek(Token![mut]) {
            input.parse::<Token![mut]>()?;
        }
        let var_ident: Ident = input.parse()?;
        input.parse::<Token![:]>()?;

        let kind = if input.peek(Token![mut]) {
            input.parse::<Token![mut]>()?;
            ViewKind::Mut
        } else if input.peek(Token![ref]) {
            input.parse::<Token![ref]>()?;
            ViewKind::Ref
        } else {
            let kw: Ident = input.parse()?;
            if kw == "view" {
                ViewKind::View
            } else {
                return Err(Error::new_spanned(
                    kw,
                    "expected `mut`, `ref`, or `view` after `:`",
                ));
            }
        };

        let mut counter = 0usize;
        let mut used_names = HashSet::new();
        let (clean_target_ty, tree) = match kind {
            ViewKind::Mut => {
                parse_item_plain(input, true, &var_ident, &mut counter, &mut used_names)?
            }
            ViewKind::Ref => {
                parse_item_plain(input, false, &var_ident, &mut counter, &mut used_names)?
            }
            ViewKind::View => parse_item_view(input, &var_ident, &mut counter, &mut used_names)?,
        };

        Ok(Self {
            var_ident,
            kind,
            clean_target_ty,
            tree,
        })
    }
}

fn parse_item_plain(
    input: ParseStream<'_>,
    is_mut: bool,
    arg_ident: &Ident,
    counter: &mut usize,
    used_names: &mut HashSet<String>,
) -> Result<(Type, FlattenNode)> {
    if input.peek(syn::token::Paren) {
        let content;
        parenthesized!(content in input);
        let mut clean_elems: Vec<Type> = Vec::new();
        let mut nodes: Vec<FlattenNode> = Vec::new();

        while !content.is_empty() {
            let (ty, node) = parse_item_plain(&content, is_mut, arg_ident, counter, used_names)?;
            clean_elems.push(ty);
            nodes.push(node);
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            } else {
                break;
            }
        }

        let clean_tuple: Type = if clean_elems.len() == 1 {
            let only = &clean_elems[0];
            syn::parse2(quote!((#only,)))?
        } else {
            syn::parse2(quote!((#(#clean_elems),*)))?
        };
        return Ok((clean_tuple, FlattenNode::Tuple(nodes)));
    }

    let ty: Type = input.parse()?;
    let alias = if input.peek(Token![as]) {
        input.parse::<Token![as]>()?;
        Some(input.parse::<Ident>()?)
    } else {
        None
    };

    let field_ident = match alias {
        Some(id) => id,
        None => resolve_field_ident(&ty, &HashMap::new())?,
    };
    register_unique_field(&field_ident, &ty, arg_ident, used_names)?;

    let var_ident = format_ident!("__dod_{arg_ident}_{counter}");
    *counter += 1;

    Ok((
        ty.clone(),
        FlattenNode::Leaf {
            is_mut,
            field_ident,
            ty,
            var_ident,
        },
    ))
}

fn parse_item_view(
    input: ParseStream<'_>,
    arg_ident: &Ident,
    counter: &mut usize,
    used_names: &mut HashSet<String>,
) -> Result<(Type, FlattenNode)> {
    if input.peek(syn::token::Paren) {
        let content;
        parenthesized!(content in input);
        let mut clean_elems: Vec<Type> = Vec::new();
        let mut nodes: Vec<FlattenNode> = Vec::new();

        while !content.is_empty() {
            let (ty, node) = parse_item_view(&content, arg_ident, counter, used_names)?;
            clean_elems.push(ty);
            nodes.push(node);
            if content.peek(Token![,]) {
                content.parse::<Token![,]>()?;
            } else {
                break;
            }
        }

        let clean_tuple: Type = if clean_elems.len() == 1 {
            let only = &clean_elems[0];
            syn::parse2(quote!((#only,)))?
        } else {
            syn::parse2(quote!((#(#clean_elems),*)))?
        };
        return Ok((clean_tuple, FlattenNode::Tuple(nodes)));
    }

    let wrapper_ident: Ident = input.parse()?;
    let is_mut = if wrapper_ident == "Mut" {
        true
    } else if wrapper_ident == "Ref" {
        false
    } else {
        return Err(Error::new_spanned(
            wrapper_ident,
            "inside `view (...)`, expected `Mut<...>` or `Ref<...>`",
        ));
    };

    input.parse::<Token![<]>()?;
    let (inner_clean_ty, node) = parse_item_plain(input, is_mut, arg_ident, counter, used_names)?;
    // 単体の外側に `Mut<Foo> as foo` と書いた場合も許容するならここで確認可能
    input.parse::<Token![>]>()?;

    let wrapped_ty: Type = syn::parse2(quote!(#wrapper_ident<#inner_clean_ty>))?;
    Ok((wrapped_ty, node))
}

fn parse_binding_list(input: ParseStream<'_>) -> Result<Vec<BindingItem>> {
    let mut items = Vec::new();
    while !input.is_empty() {
        items.push(input.parse::<BindingItem>()?);
        if input.peek(Token![,]) {
            input.parse::<Token![,]>()?;
        } else {
            break;
        }
    }
    if items.is_empty() {
        return Err(Error::new(input.span(), "expected at least one binding"));
    }
    Ok(items)
}

fn parse_source_and_items(input: TokenStream) -> Result<(Expr, Vec<BindingItem>)> {
    let parser = |stream: ParseStream<'_>| -> Result<(Expr, Vec<BindingItem>)> {
        let src: Expr = stream.parse()?;
        stream.parse::<Token![=>]>()?;
        let items = if stream.peek(syn::token::Brace) {
            let content;
            braced!(content in stream);
            parse_binding_list(&content)?
        } else {
            vec![stream.parse::<BindingItem>()?]
        };
        Ok((src, items))
    };
    parser.parse2(input)
}

fn view_ty_tokens(item: &BindingItem, root: &TokenStream) -> TokenStream {
    let inner = &item.clean_target_ty;
    match item.kind {
        ViewKind::Mut => quote!(#root::ViewMut<'_, #inner>),
        ViewKind::Ref => quote!(#root::ViewRef<'_, #inner>),
        ViewKind::View => quote!(#root::View<'_, #inner>),
    }
}

pub fn expand_borrow(input: TokenStream) -> Result<TokenStream> {
    let (src, items) = parse_source_and_items(input)?;
    let root = crate::private_root();

    let raw_vars: Vec<_> = (0..items.len())
        .map(|i| format_ident!("__dod_borrow_raw_{i}"))
        .collect();
    let view_tys: Vec<_> = items.iter().map(|it| view_ty_tokens(it, &root)).collect();

    let borrow_stmt = if items.len() == 1 {
        let raw = &raw_vars[0];
        let vty = &view_tys[0];
        if items[0].kind == ViewKind::Ref {
            // 単体 Ref なら &Context のまま borrow_ref() を使える
            let inner = &items[0].clean_target_ty;
            quote! {
                let #raw: #vty = (#src).borrow_ref::<#inner, _>();
            }
        } else {
            quote! {
                let #raw: #vty = (#src).borrow();
            }
        }
    } else {
        quote! {
            let (#(#raw_vars),*): (#(#view_tys),*) = (#src).borrow();
        }
    };

    let unpack_stmts = items.iter().zip(&raw_vars).map(|(item, raw)| {
        gen_unpack_binding_stmt(
            item.kind,
            &item.var_ident,
            &quote!(#raw),
            &item.clean_target_ty,
            &item.tree,
            &root,
        )
    });

    Ok(quote! {
        #borrow_stmt
        #(#unpack_stmts)*
    })
}

pub fn expand_split(input: TokenStream) -> Result<TokenStream> {
    let (src, items) = parse_source_and_items(input)?;
    let root = crate::private_root();

    let raw_vars: Vec<_> = (0..items.len())
        .map(|i| format_ident!("__dod_split_raw_{i}"))
        .collect();
    let view_tys: Vec<_> = items.iter().map(|it| view_ty_tokens(it, &root)).collect();

    let split_stmt = if items.len() == 1 {
        let raw = &raw_vars[0];
        let vty = &view_tys[0];
        quote! {
            let #raw: #vty = (#src).split_view();
        }
    } else {
        quote! {
            let (#(#raw_vars),*): (#(#view_tys),*) = (#src).split_view();
        }
    };

    let unpack_stmts = items.iter().zip(&raw_vars).map(|(item, raw)| {
        gen_unpack_binding_stmt(
            item.kind,
            &item.var_ident,
            &quote!(#raw),
            &item.clean_target_ty,
            &item.tree,
            &root,
        )
    });

    Ok(quote! {
        #split_stmt
        #(#unpack_stmts)*
    })
}

pub fn expand_struct(input: TokenStream) -> Result<TokenStream> {
    let items = parse_binding_list.parse2(input)?;
    let root = crate::private_root();

    let unpack_stmts = items.iter().map(|item| {
        let var = &item.var_ident;
        gen_unpack_binding_stmt(
            item.kind,
            var,
            &quote!(#var),
            &item.clean_target_ty,
            &item.tree,
            &root,
        )
    });

    Ok(quote! {
        #(#unpack_stmts)*
    })
}
