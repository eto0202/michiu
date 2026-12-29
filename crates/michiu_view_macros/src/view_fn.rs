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

// - `ViewMut<()>`:
// `let _ = arg;` で未使用警告を消すだけ。
//
// - `ViewMut<Positions>` や `ViewMut<(Positions,)>`:
// 構造体を作る意味がないため、`let arg = arg.unpack();` して素の  `&mut Positions` (または `&Positions`) にする。
//
// - `ViewMut<(A, B)>` でフィールド名が被った場合 (別モジュールの `mod_a::Data` と `mod_b::Data` が両方 `data` になる等):
//  エラーを出して `#[view_fn(alias(mod_a::Data = data_a))]` で別名を付けるよう案内する。
#[expect(clippy::too_many_lines)]
pub fn expand(attr: TokenStream, mut item_fn: ItemFn) -> Result<TokenStream> {
    let aliases = parse_aliases(attr)?;
    let root = crate::private_root();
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
                "`#[view_fn]` requires a simple identifier pattern (e.g. `target: ViewMut<...>`) for View arguments.",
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
                let struct_ident = format_ident!("__View_{arg_ident}");
                let mut used_names: HashSet<String> = HashSet::new();
                let mut ty_params: Vec<Ident> = Vec::new();
                let mut field_base_tys: Vec<TokenStream> = Vec::new();
                let mut field_idents: Vec<Ident> = Vec::new();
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
                                "duplicate field name `{name_str}` in `#[view_fn]` view `{arg_ident}`; specify a custom name via `#[view_fn(alias({} = custom_name))]`",
                                quote!(#elem_ty)
                            ),
                        ));
                    }

                    // 外側のジェネリック型や Self を含む場合のみローカル構造体の型パラメータへ逃がす
                    // 通常の具体型はそのまま書いて IDE のホバー型表示・ジャンプを維持する
                    let elem_tokens = quote!(#elem_ty);
                    let field_base_ty = if uses_any_ident(&elem_tokens, &outer_generics) {
                        let ty_param = format_ident!("__ViewT{idx}");
                        ty_params.push(ty_param.clone());
                        quote!(#ty_param)
                    } else {
                        elem_tokens
                    };
                    field_base_tys.push(field_base_ty.clone());

                    let field_ty = match kind {
                        ViewKind::Mut => quote!(&'__view mut #field_base_ty),
                        ViewKind::Ref => quote!(&'__view #field_base_ty),
                    };

                    let unpack_var = format_ident!("__view_{arg_ident}_{idx}");
                    field_defs.push(quote!(#field_ident: #field_ty));
                    field_inits.push(quote!(#field_ident: #unpack_var));
                    field_idents.push(field_ident);
                    unpack_vars.push(unpack_var);
                }

                let methods = gen_local_view_methods(
                    kind,
                    &struct_ident,
                    &ty_params,
                    &field_base_tys,
                    &field_idents,
                    &root,
                );

                let binding = match kind {
                    ViewKind::Mut => quote! {
                        #[allow(unused_mut)]
                        let mut #arg_ident = #struct_ident {
                            #(#field_inits,)*
                        };
                    },
                    ViewKind::Ref => quote! {
                        let #arg_ident = #struct_ident {
                            #(#field_inits,)*
                        };
                    },
                };

                let derive_copy = match kind {
                    ViewKind::Mut => quote!(),
                    ViewKind::Ref => quote!(#[derive(Clone, Copy)]),
                };

                let struct_generics = if ty_params.is_empty() {
                    quote!(<'__view>)
                } else {
                    quote!(<'__view, #(#ty_params),*>)
                };

                prelude_tokens.push(quote! {
                    #[allow(non_camel_case_types, dead_code)]
                    #derive_copy
                    struct #struct_ident #struct_generics {
                        #(#field_defs,)*
                    }
                    #methods
                    let (#(#unpack_vars,)*) = #arg_ident.unpack();
                    #binding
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

// `core::ptr::from_mut` でポインタを取り直して `ViewMut::from_ptrs` に流し込むため安全
#[expect(clippy::too_many_lines)]
fn gen_local_view_methods(
    kind: ViewKind,
    struct_ident: &Ident,
    ty_params: &[Ident],
    field_base_tys: &[TokenStream],
    field_idents: &[Ident],
    root: &TokenStream,
) -> TokenStream {
    let tuple_ty = quote!((#(#field_base_tys,)*));

    let impl_generics = if ty_params.is_empty() {
        quote!(<'__view>)
    } else {
        quote!(<'__view, #(#ty_params),*>)
    };

    let struct_ty_args = if ty_params.is_empty() {
        quote!(<'__view>)
    } else {
        quote!(<'__view, #(#ty_params),*>)
    };

    match kind {
        ViewKind::Mut => {
            let mut_bounds_vec: Vec<_> = ty_params
                .iter()
                .map(|t| quote!(#t: #root::MutTarget<MutPtrs = *mut #t>))
                .collect();
            let ref_bounds_vec: Vec<_> = ty_params
                .iter()
                .map(|t| quote!(#t: #root::RefTarget<ConstPtrs = *const #t>))
                .collect();

            let mut_ptrs_vec: Vec<_> = field_base_tys
                .iter()
                .zip(field_idents)
                .map(|(t, f)| quote!(::core::ptr::from_mut::<#t>(self.#f)))
                .collect();
            let const_ptrs_vec: Vec<_> = field_base_tys
                .iter()
                .zip(field_idents)
                .map(|(t, f)| quote!(::core::ptr::from_ref::<#t>(self.#f)))
                .collect();

            quote! {
                #[allow(dead_code)]
                impl #impl_generics #struct_ident #struct_ty_args {
                    #[inline(always)]
                    fn as_view(&mut self) -> #root::ViewMut<'_, #tuple_ty>
                    where
                        #(#mut_bounds_vec,)*
                    {
                        unsafe { #root::ViewMut::from_ptrs((#(#mut_ptrs_vec,)*)) }
                    }

                    #[inline(always)]
                    fn as_view_ref(&self) -> #root::ViewRef<'_, #tuple_ty>
                    where
                        #(#ref_bounds_vec,)*
                    {
                        unsafe { #root::ViewRef::from_ptrs((#(#const_ptrs_vec,)*)) }
                    }

                    #[inline(always)]
                    fn into_view(self) -> #root::ViewMut<'__view, #tuple_ty>
                    where
                        #(#mut_bounds_vec,)*
                    {
                        unsafe { #root::ViewMut::from_ptrs((#(::core::ptr::from_mut::<#field_base_tys>(self.#field_idents),)*)) }
                    }

                    #[inline(always)]
                    fn narrow<Sub, Indices>(&mut self) -> #root::ViewMut<'_, Sub>
                    where
                        #(#mut_bounds_vec,)*
                        Sub: #root::ExtractMut<#tuple_ty, Indices>,
                        Indices: #root::FieldIdxList,
                    {
                        let () = #root::AssertUnique::<Indices>::OK;
                        let ptrs = (#(#mut_ptrs_vec,)*);
                        unsafe { #root::ViewMut::from_ptrs(Sub::extract_mut_ptrs(ptrs)) }
                    }

                    #[inline(always)]
                    fn narrow_ref<Sub, Indices>(&self) -> #root::ViewRef<'_, Sub>
                    where
                        #(#ref_bounds_vec,)*
                        Sub: #root::ExtractRef<#tuple_ty, Indices>,
                    {
                        let ptrs = (#(#const_ptrs_vec,)*);
                        unsafe { #root::ViewRef::from_ptrs(Sub::extract_ref_ptrs(ptrs)) }
                    }

                    #[inline(always)]
                    fn split_view<'__out, Out, Marker, Indices>(&'__out mut self) -> Out
                    where
                        #(#mut_bounds_vec,)*
                        Out: #root::ViewSplitOutput<'__out, #tuple_ty, Marker, Indices>,
                    {
                        let () = #root::AssertSplitValid::<Out::Spec>::OK;
                        let ptrs = (#(#mut_ptrs_vec,)*);
                        unsafe { Out::split_output(ptrs) }
                    }

                    #[inline(always)]
                    fn run<F, Marker, Indices, Out>(&mut self, mut f: F) -> Out
                    where
                        #(#mut_bounds_vec,)*
                        F: #root::ViewTask<#tuple_ty, Marker, Indices, Out>,
                    {
                        let () = #root::AssertSplitValid::<F::Spec>::OK;
                        let ptrs = (#(#mut_ptrs_vec,)*);
                        unsafe { f.execute_view(ptrs) }
                    }

                    #[inline(always)]
                    fn with_ref<'__out, R: #root::RefTarget>(
                        &'__out mut self,
                        other: #root::ViewRef<'__out, R>,
                    ) -> #root::ViewMut<'__out, #root::MutRefPair<#tuple_ty, R>>
                    where
                        #(#mut_bounds_vec,)*
                    {
                        let ptrs = (#(#mut_ptrs_vec,)*);
                        unsafe { #root::ViewMut::from_ptrs((ptrs, other.as_ptrs())) }
                    }

                    #[inline(always)]
                    fn with_mut<'__out, M2: #root::MutTarget>(
                        &'__out mut self,
                        other: #root::ViewMut<'__out, M2>,
                    ) -> #root::ViewMut<'__out, #root::MutPair<#tuple_ty, M2>>
                    where
                        #(#mut_bounds_vec,)*
                    {
                        self.as_view().with_mut(other)
                    }

                    #root::__if_visitor! {
                        #[inline(always)]
                        fn visit<V>(&self, visitor: &mut V)
                        where
                            (#(*const #field_base_tys,)*): #root::VisitRefPtrs<V>,
                            V: ?Sized,
                        {
                            let ptrs = (#(#const_ptrs_vec,)*);
                            unsafe { <(#(*const #field_base_tys,)*) as #root::VisitRefPtrs<V>>::visit_ref_ptrs(ptrs, visitor) }
                        }

                        #[inline(always)]
                        fn try_visit<V, B>(&self, visitor: &mut V) -> ::core::ops::ControlFlow<B>
                        where
                            (#(*const #field_base_tys,)*): #root::TryVisitRefPtrs<V, B>,
                            V: ?Sized,
                        {
                            let ptrs = (#(#const_ptrs_vec,)*);
                            unsafe { <(#(*const #field_base_tys,)*) as #root::TryVisitRefPtrs<V, B>>::try_visit_ref_ptrs(ptrs, visitor) }
                        }

                        #[inline(always)]
                        fn visit_mut<V>(&mut self, visitor: &mut V)
                        where
                            (#(*mut #field_base_tys,)*): #root::VisitMutPtrs<V>,
                            V: ?Sized,
                        {
                            let ptrs = (#(#mut_ptrs_vec,)*);
                            unsafe { <(#(*mut #field_base_tys,)*) as #root::VisitMutPtrs<V>>::visit_mut_ptrs(ptrs, visitor) }
                        }

                        #[inline(always)]
                        fn try_visit_mut<V, B>(&mut self, visitor: &mut V) -> ::core::ops::ControlFlow<B>
                        where
                            (#(*mut #field_base_tys,)*): #root::TryVisitMutPtrs<V, B>,
                            V: ?Sized,
                        {
                            let ptrs = (#(#mut_ptrs_vec,)*);
                            unsafe { <(#(*mut #field_base_tys,)*) as #root::TryVisitMutPtrs<V, B>>::try_visit_mut_ptrs(ptrs, visitor) }
                        }
                    }
                }
            }
        }
        ViewKind::Ref => {
            let ref_bounds: Vec<_> = ty_params
                .iter()
                .map(|t| quote!(#t: #root::RefTarget<ConstPtrs = *const #t>))
                .collect();
            let const_ptrs: Vec<_> = field_base_tys
                .iter()
                .zip(field_idents)
                .map(|(t, f)| quote!(::core::ptr::from_ref::<#t>(self.#f)))
                .collect();

            quote! {
                #[allow(dead_code)]
                impl #impl_generics #struct_ident #struct_ty_args {
                    #[inline(always)]
                    fn as_view(&self) -> #root::ViewRef<'__view, #tuple_ty>
                    where
                        #(#ref_bounds,)*
                    {
                        unsafe { #root::ViewRef::from_ptrs((#(#const_ptrs,)*)) }
                    }

                    #[inline(always)]
                    fn narrow<Sub, Indices>(&self) -> #root::ViewRef<'__view, Sub>
                    where
                        #(#ref_bounds,)*
                        Sub: #root::ExtractRef<#tuple_ty, Indices>,
                    {
                        let ptrs = (#(#const_ptrs,)*);
                        unsafe { #root::ViewRef::from_ptrs(Sub::extract_ref_ptrs(ptrs)) }
                    }

                    #[inline(always)]
                    fn split_view<Out, Marker, Indices>(&self) -> Out
                    where
                        #(#ref_bounds,)*
                        Out: #root::ViewRefSplitOutput<'__view, #tuple_ty, Marker, Indices>,
                    {
                        let ptrs = (#(#const_ptrs,)*);
                        unsafe { Out::split_ref_output(ptrs) }
                    }

                    #[inline(always)]
                    fn run<F, Marker, Indices, Out>(&self, mut f: F) -> Out
                    where
                        #(#ref_bounds,)*
                        F: #root::ViewRefTask<#tuple_ty, Marker, Indices, Out>,
                    {
                        let ptrs = (#(#const_ptrs,)*);
                        unsafe { f.execute_ref_view(ptrs) }
                    }

                    #root::__if_visitor! {
                        #[inline(always)]
                        fn visit<V>(&self, visitor: &mut V)
                        where
                            (#(*const #field_base_tys,)*): #root::VisitRefPtrs<V>,
                            V: ?Sized,
                        {
                            let ptrs = (#(#const_ptrs,)*);
                            unsafe { <(#(*const #field_base_tys,)*) as #root::VisitRefPtrs<V>>::visit_ref_ptrs(ptrs, visitor) }
                        }

                        #[inline(always)]
                        fn try_visit<V, B>(&self, visitor: &mut V) -> ::core::ops::ControlFlow<B>
                        where
                            (#(*const #field_base_tys,)*): #root::TryVisitRefPtrs<V, B>,
                            V: ?Sized,
                        {
                            let ptrs = (#(#const_ptrs,)*);
                            unsafe { <(#(*const #field_base_tys,)*) as #root::TryVisitRefPtrs<V, B>>::try_visit_ref_ptrs(ptrs, visitor) }
                        }
                    }
                }
            }
        }
    }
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

// エディタの補完を機能させるため、外側のジェネリック型や `Self` やライフタイムが含まれているときだけ `__ViewT0` に逃がし、普通の型はそのまま書く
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
            "cannot infer field name from non-path type; specify an alias via `#[view_fn(alias(...))]`",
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

// Rustの予約語にぶつかったら `r#type` に変換
// `r#self` / `r#super` / `r#crate` / `r#Self` は仕様上 Raw Identifier にできないため、末尾に `_` を付ける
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
