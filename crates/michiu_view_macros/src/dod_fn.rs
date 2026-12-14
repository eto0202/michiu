use proc_macro2::{Span, TokenStream, TokenTree};
use quote::{format_ident, quote};
use std::collections::{HashMap, HashSet};
use syn::{
    Block, Error, FnArg, GenericArgument, GenericParam, Ident, ItemFn, Pat, PathArguments, Result,
    Token, Type, parse::Parser,
};

#[derive(Clone, Copy)]
enum ViewKind {
    Mut,
    Ref,
}

pub fn expand(attr: TokenStream, mut item_fn: ItemFn) -> Result<TokenStream> {
    let aliases = parse_aliases(attr)?;
    let outer_generics = collect_outer_generic_names(&item_fn.sig.generics);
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
                "`#[dod_fn]` requires a simple identifier pattern (e.g. `target: ViewMut<...>`) for View arguments.",
            ));
        };

        // シャドーイングで unpack() 消費するため、引数パターンの `mut` による unused_mut 警告を防ぐ
        pat_ident.mutability = None;
        let arg_ident = &pat_ident.ident;

        match inner_ty {
            Type::Tuple(tuple) if tuple.elems.is_empty() => {
                // () 空タプル
                prelude_tokens.push(quote! {
                    let _ = #arg_ident;
                });
            }
            Type::Tuple(tuple) if tuple.elems.len() == 1 => {
                // 1要素タプル (T,) は直接単体参照に展開
                prelude_tokens.push(quote! {
                    let (#arg_ident,) = #arg_ident.unpack();
                });
            }
            Type::Tuple(tuple) => {
                // 2要素以上のタプルはローカル構造体を生成してフィールドアクセス可能にする
                let struct_ident = format_ident!("__DodView_{arg_ident}");
                let mut used_names: HashSet<String> = HashSet::new();
                let mut ty_params: Vec<Ident> = Vec::new();
                let mut field_defs: Vec<TokenStream> = Vec::new();
                let mut unpack_vars: Vec<Ident> = Vec::new();
                let mut field_inits: Vec<TokenStream> = Vec::new();

                for (idx, elem_ty) in tuple.elems.iter().enumerate() {
                    let field_ident = resolve_field_ident(elem_ty, &aliases)?;
                    let name_str = field_ident.to_string();

                    if !used_names.insert(name_str.clone()) {
                        return Err(Error::new_spanned(
                            elem_ty,
                            format!(
                                "duplicate field name `{name_str}` in `#[dod_fn]` view `{arg_ident}`; specify a custom name via `#[dod_fn(alias({} = custom_name))]`",
                                quote!(#elem_ty)
                            ),
                        ));
                    }

                    // 外側のジェネリック型や Self を含む場合のみローカル構造体の型パラメータへ逃がす
                    // 通常の具体型はそのまま書いて IDE のホバー型表示・ジャンプを維持する
                    let elem_tokens = quote!(#elem_ty);
                    let field_base_ty = if uses_any_ident(&elem_tokens, &outer_generics) {
                        let ty_param = format_ident!("__DodT{idx}");
                        ty_params.push(ty_param.clone());
                        quote!(#ty_param)
                    } else {
                        elem_tokens
                    };

                    let field_ty = match kind {
                        ViewKind::Mut => quote!(&'__dod mut #field_base_ty),
                        ViewKind::Ref => quote!(&'__dod #field_base_ty),
                    };

                    let unpack_var = format_ident!("__dod_{arg_ident}_{idx}");
                    field_defs.push(quote!(#field_ident: #field_ty));
                    field_inits.push(quote!(#field_ident: #unpack_var));
                    unpack_vars.push(unpack_var);
                }

                let struct_generics = if ty_params.is_empty() {
                    quote!(<'__dod>)
                } else {
                    quote!(<'__dod, #(#ty_params),*>)
                };

                prelude_tokens.push(quote! {
                    #[allow(non_camel_case_types, dead_code)]
                    struct #struct_ident #struct_generics {
                        #(#field_defs,)*
                    }
                    let (#(#unpack_vars,)*) = #arg_ident.unpack();
                    let #arg_ident = #struct_ident {
                        #(#field_inits,)*
                    };
                });
            }
            _ => {
                // 単体カラムや単体Storeはネストせずそのまま unpack() で直接参照にする
                prelude_tokens.push(quote! {
                    let #arg_ident = #arg_ident.unpack();
                });
            }
        }
    }

    if !prelude_tokens.is_empty() {
        let prelude_block: Block = syn::parse2(quote!({ #(#prelude_tokens)* }))?;
        let mut new_stmts = prelude_block.stmts;
        new_stmts.append(&mut item_fn.block.stmts);
        item_fn.block.stmts = new_stmts;
    }

    Ok(quote!(#item_fn))
}

fn collect_outer_generic_names(generics: &syn::Generics) -> HashSet<String> {
    let mut set = HashSet::new();
    set.insert("Self".to_string());
    for param in &generics.params {
        match param {
            GenericParam::Type(t) => {
                set.insert(t.ident.to_string());
            }
            GenericParam::Const(c) => {
                set.insert(c.ident.to_string());
            }
            GenericParam::Lifetime(l) => {
                set.insert(l.lifetime.ident.to_string());
            }
        }
    }
    set
}

fn uses_any_ident(tokens: &TokenStream, names: &HashSet<String>) -> bool {
    for tt in tokens.clone() {
        match tt {
            TokenTree::Ident(ident) => {
                if names.contains(&ident.to_string()) {
                    return true;
                }
            }
            TokenTree::Punct(p) if p.as_char() == '\'' => {
                // ライフタイムが絡む場合の簡易ガード
                // 次のIdentがライフタイム名の可能性があるため
                return true;
            }
            TokenTree::Group(group) if uses_any_ident(&group.stream(), names) => {
                return true;
            }
            _ => {}
        }
    }
    false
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
            Err(meta.error("unknown attribute in `#[dod_fn]`; expected `alias(...)`"))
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
    } else {
        return None;
    };

    let PathArguments::AngleBracketed(args) = &last_seg.arguments else {
        return None;
    };

    // 最後の型引数（ViewMut<'_, T> の T）を取得
    let inner_ty = args.args.iter().rev().find_map(|arg| match arg {
        GenericArgument::Type(t) => Some(t),
        _ => None,
    })?;

    Some((kind, inner_ty))
}

fn resolve_field_ident(ty: &Type, aliases: &HashMap<String, Ident>) -> Result<Ident> {
    if let Some(alias) = aliases.get(&normalize_type(ty)) {
        return Ok(alias.clone());
    }

    let Type::Path(type_path) = ty else {
        return Err(Error::new_spanned(
            ty,
            "cannot infer field name from non-path type; specify an alias via `#[dod_fn(alias(...))]`",
        ));
    };

    let Some(last_seg) = type_path.path.segments.last() else {
        return Err(Error::new_spanned(ty, "empty type path in view tuple"));
    };

    let raw_name = last_seg.ident.to_string();
    let snake = to_snake_case(&raw_name);
    Ok(make_safe_ident(&snake, last_seg.ident.span()))
}

fn normalize_type(ty: &Type) -> String {
    quote!(#ty).to_string().split_whitespace().collect()
}

fn to_snake_case(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len() + 4);

    for (i, &c) in chars.iter().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                let prev = chars[i - 1];
                let next_is_lower = chars.get(i + 1).is_some_and(|n| n.is_lowercase());
                if prev.is_lowercase()
                    || prev.is_ascii_digit()
                    || (prev.is_uppercase() && next_is_lower)
                {
                    out.push('_');
                }
            }
            for lc in c.to_lowercase() {
                out.push(lc);
            }
        } else {
            out.push(c);
        }
    }
    out
}

fn make_safe_ident(name: &str, span: Span) -> Ident {
    const KEYWORDS: &[&str] = &[
        "as", "break", "const", "continue", "else", "enum", "extern", "false", "fn", "for", "if",
        "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
        "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "async",
        "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv",
        "typeof", "unsized", "virtual", "yield", "try", "gen",
    ];

    if matches!(name, "self" | "super" | "crate" | "Self") {
        Ident::new(&format!("{name}_"), span)
    } else if KEYWORDS.contains(&name) {
        Ident::new_raw(name, span)
    } else {
        Ident::new(name, span)
    }
}
