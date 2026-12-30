use proc_macro2::{Span, TokenStream};
use quote::{format_ident, quote};
use std::collections::{HashMap, HashSet};
use syn::{Error, GenericArgument, Ident, PathArguments, Result, Type};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ViewKind {
    Mut,
    Ref,
    View,
}

#[allow(clippy::large_enum_variant)]
pub enum FlattenNode {
    Leaf {
        is_mut: bool,
        field_ident: Ident,
        ty: Type,
        var_ident: Ident,
    },
    Tuple(Vec<FlattenNode>),
}

impl FlattenNode {
    #[allow(unused)]
    pub fn leaf_count(&self) -> usize {
        match self {
            Self::Leaf { .. } => 1,
            Self::Tuple(items) => items.iter().map(Self::leaf_count).sum(),
        }
    }

    pub fn has_mut(&self) -> bool {
        match self {
            Self::Leaf { is_mut, .. } => *is_mut,
            Self::Tuple(items) => items.iter().any(Self::has_mut),
        }
    }

    pub fn all_mut(&self) -> bool {
        match self {
            Self::Leaf { is_mut, .. } => *is_mut,
            Self::Tuple(items) => items.iter().all(Self::all_mut),
        }
    }

    fn collect_leaves<'a>(&'a self, out: &mut Vec<&'a FlattenNode>) {
        match self {
            Self::Leaf { .. } => out.push(self),
            Self::Tuple(items) => {
                for item in items {
                    item.collect_leaves(out);
                }
            }
        }
    }

    fn unpack_pattern(&self) -> TokenStream {
        match self {
            Self::Leaf { var_ident, .. } => quote!(#var_ident),
            Self::Tuple(items) => {
                let parts = items.iter().map(Self::unpack_pattern);
                if items.len() == 1 {
                    quote!((#(#parts,)*))
                } else {
                    quote!((#(#parts),*))
                }
            }
        }
    }

    fn ptrs_expr(&self) -> TokenStream {
        match self {
            Self::Leaf {
                is_mut,
                field_ident,
                ty,
                ..
            } => {
                if *is_mut {
                    quote!(::core::ptr::from_mut::<#ty>(self.#field_ident))
                } else {
                    quote!(::core::ptr::from_ref::<#ty>(self.#field_ident))
                }
            }
            Self::Tuple(items) => {
                let parts = items.iter().map(Self::ptrs_expr);
                if items.len() == 1 {
                    quote!((#(#parts,)*))
                } else {
                    quote!((#(#parts),*))
                }
            }
        }
    }

    fn const_ptrs_expr(&self) -> TokenStream {
        match self {
            Self::Leaf {
                field_ident, ty, ..
            } => quote!(::core::ptr::from_ref::<#ty>(self.#field_ident)),
            Self::Tuple(items) => {
                let parts = items.iter().map(Self::const_ptrs_expr);
                if items.len() == 1 {
                    quote!((#(#parts,)*))
                } else {
                    quote!((#(#parts),*))
                }
            }
        }
    }

    fn ptr_types(&self) -> TokenStream {
        match self {
            Self::Leaf { is_mut, ty, .. } => {
                if *is_mut {
                    quote!(*mut #ty)
                } else {
                    quote!(*const #ty)
                }
            }
            Self::Tuple(items) => {
                let parts = items.iter().map(Self::ptr_types);
                if items.len() == 1 {
                    quote!((#(#parts,)*))
                } else {
                    quote!((#(#parts),*))
                }
            }
        }
    }

    fn const_ptr_types(&self) -> TokenStream {
        match self {
            Self::Leaf { ty, .. } => quote!(*const #ty),
            Self::Tuple(items) => {
                let parts = items.iter().map(Self::const_ptr_types);
                if items.len() == 1 {
                    quote!((#(#parts,)*))
                } else {
                    quote!((#(#parts),*))
                }
            }
        }
    }

    fn all_ref_type(&self, root: &TokenStream) -> TokenStream {
        match self {
            Self::Leaf { ty, .. } => quote!(#root::Ref<#ty>),
            Self::Tuple(items) => {
                let parts = items.iter().map(|it| it.all_ref_type(root));
                if items.len() == 1 {
                    quote!((#(#parts,)*))
                } else {
                    quote!((#(#parts),*))
                }
            }
        }
    }
}

/// `Type`（`#[view_fn]` 引数の中身など）から `FlattenNode` を構築する。
pub fn build_flatten_tree_from_type(
    kind: ViewKind,
    ty: &Type,
    arg_ident: &Ident,
    aliases: &HashMap<String, Ident>,
) -> Result<FlattenNode> {
    let mut counter = 0usize;
    let mut used_names = HashSet::new();
    match kind {
        ViewKind::Mut => {
            parse_node_plain(ty, true, arg_ident, aliases, &mut counter, &mut used_names)
        }
        ViewKind::Ref => {
            parse_node_plain(ty, false, arg_ident, aliases, &mut counter, &mut used_names)
        }
        ViewKind::View => parse_node_view(ty, arg_ident, aliases, &mut counter, &mut used_names),
    }
}

fn parse_node_plain(
    ty: &Type,
    is_mut: bool,
    arg_ident: &Ident,
    aliases: &HashMap<String, Ident>,
    counter: &mut usize,
    used_names: &mut HashSet<String>,
) -> Result<FlattenNode> {
    if let Type::Tuple(tuple) = ty {
        let mut items = Vec::with_capacity(tuple.elems.len());
        for elem in &tuple.elems {
            items.push(parse_node_plain(
                elem, is_mut, arg_ident, aliases, counter, used_names,
            )?);
        }
        return Ok(FlattenNode::Tuple(items));
    }

    let field_ident = resolve_field_ident(ty, aliases)?;
    register_unique_field(&field_ident, ty, arg_ident, used_names)?;

    let var_ident = format_ident!("__view_{arg_ident}_{counter}");
    *counter += 1;

    Ok(FlattenNode::Leaf {
        is_mut,
        field_ident,
        ty: ty.clone(),
        var_ident,
    })
}

fn parse_node_view(
    ty: &Type,
    arg_ident: &Ident,
    aliases: &HashMap<String, Ident>,
    counter: &mut usize,
    used_names: &mut HashSet<String>,
) -> Result<FlattenNode> {
    if let Type::Tuple(tuple) = ty {
        let mut items = Vec::with_capacity(tuple.elems.len());
        for elem in &tuple.elems {
            items.push(parse_node_view(
                elem, arg_ident, aliases, counter, used_names,
            )?);
        }
        return Ok(FlattenNode::Tuple(items));
    }

    if let Some((is_mut, inner_ty)) = extract_mut_or_ref_wrapper(ty) {
        return parse_node_plain(inner_ty, is_mut, arg_ident, aliases, counter, used_names);
    }

    Err(Error::new_spanned(
        ty,
        "elements inside `View<'_, ...>` must be wrapped in `Mut<...>` or `Ref<...>`",
    ))
}

pub fn extract_mut_or_ref_wrapper(ty: &Type) -> Option<(bool, &Type)> {
    let Type::Path(tp) = ty else {
        return None;
    };
    let last = tp.path.segments.last()?;
    let is_mut = if last.ident == "Mut" {
        true
    } else if last.ident == "Ref" {
        false
    } else {
        return None;
    };

    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return None;
    };
    let inner = args.args.iter().find_map(|a| match a {
        GenericArgument::Type(t) => Some(t),
        _ => None,
    })?;
    Some((is_mut, inner))
}

pub fn register_unique_field(
    field_ident: &Ident,
    span_ty: &Type,
    arg_ident: &Ident,
    used_names: &mut HashSet<String>,
) -> Result<()> {
    let name_str = field_ident.to_string();
    if !used_names.insert(name_str.clone()) {
        return Err(Error::new_spanned(
            span_ty,
            format!(
                "duplicate field name `{name_str}` in view `{arg_ident}`; specify a custom name via alias"
            ),
        ));
    }
    Ok(())
}

// Leaf（単体）や (T,)（1要素タプル）のときは構造体でラップせず、let view = source.unpack(); として直接 &T / &mut T に展開。
//
// 中身がすべて不変参照のときは構造体自体に Copy を付け、as_view(&self) や narrow(&self) も消費なし・元の寿命 '__view のまま呼べるように分岐する。
//
// 一度 .unpack() してバラバラの参照フィールドにしてしまった後でも、__LocalViewStruct のメソッドはその場で各フィールドの参照（self.positions, self.velocities）から生ポインタタプルを再組み立てする。
//
// - view.positions と view.velocities を同時に触るとき
//   - 通常の Rust 構造体のフィールドとして保持しているため、コンパイラのフィールド単位の分割借用がそのまま可能。
//
// - view.run(...) や view.narrow(...) を呼ぶとき
//  - メソッドが &mut self（または &self）を取るため、
//    どこかのフィールドを借用している最中なら借用チェッカーが自動で止めてくれる。
//    何も借りていない状態なら構造体全体がロックされた上で、互いに素なフィールド群から安全にポインタを再生成してサブビューを作る。
/// 既にスコープに存在するビュー変数 `source_expr` を `target_ident` へ展開（シャドーイング）する文を生成する。
#[allow(clippy::unreachable)]
pub fn gen_unpack_binding_stmt(
    kind: ViewKind,
    target_ident: &Ident,
    source_expr: &TokenStream,
    orig_target_ty: &Type,
    tree: &FlattenNode,
    root: &TokenStream,
) -> TokenStream {
    match tree {
        FlattenNode::Tuple(items) if items.is_empty() => {
            quote! {
                let _ = #source_expr;
            }
        }
        FlattenNode::Leaf { .. } => {
            // 単体は構造体に包まずそのまま unpack() で直接参照にする
            quote! {
                let #target_ident = #source_expr.unpack();
            }
        }
        FlattenNode::Tuple(items)
            if items.len() == 1 && matches!(items[0], FlattenNode::Leaf { .. }) =>
        {
            // (T,) の1要素タプルも直接参照にする
            let pat = tree.unpack_pattern();
            quote! {
                let #pat = #source_expr.unpack();
                let #target_ident = #pat;
            }
        }
        FlattenNode::Tuple(_) => {
            // 2要素以上（あるいは Mut<(A, B)> のようなネストタプル）→ ローカル構造体へ展開
            let mut leaves = Vec::new();
            tree.collect_leaves(&mut leaves);

            let field_defs = leaves.iter().map(|node| match node {
                FlattenNode::Leaf {
                    is_mut,
                    field_ident,
                    ty,
                    ..
                } => {
                    if *is_mut {
                        quote!(pub #field_ident: &'__view mut #ty)
                    } else {
                        quote!(pub #field_ident: &'__view #ty)
                    }
                }
                FlattenNode::Tuple(_) => unreachable!(),
            });

            let field_inits = leaves.iter().map(|node| match node {
                FlattenNode::Leaf {
                    field_ident,
                    var_ident,
                    ..
                } => quote!(#field_ident: #var_ident),
                FlattenNode::Tuple(_) => unreachable!(),
            });

            let unpack_pat = tree.unpack_pattern();
            let ptrs_expr = tree.ptrs_expr();
            let const_ptrs_expr = tree.const_ptrs_expr();
            let ptr_types = tree.ptr_types();
            let const_ptr_types = tree.const_ptr_types();

            let has_mut = tree.has_mut();
            let all_mut = tree.all_mut();

            let all_ref_ty = tree.all_ref_type(root);

            let methods = gen_local_methods(
                kind,
                has_mut,
                all_mut,
                orig_target_ty,
                &all_ref_ty,
                &ptrs_expr,
                &const_ptrs_expr,
                &ptr_types,
                &const_ptr_types,
                root,
            );

            let derive_copy = if has_mut {
                quote!()
            } else {
                quote!(#[derive(Clone, Copy)])
            };

            let let_binding = if has_mut {
                quote!(#[allow(unused_mut)] let mut #target_ident)
            } else {
                quote!(let #target_ident)
            };

            quote! {
                #let_binding = {
                    #[allow(non_camel_case_types, dead_code, unreachable_pub, clippy::items_after_statements)]
                    #derive_copy
                    struct __LocalViewStruct<'__view> {
                        #(#field_defs,)*
                    }
                    #methods
                    let #unpack_pat = #source_expr.unpack();
                    __LocalViewStruct {
                        #(#field_inits,)*
                    }
                };
            }
        }
    }
}

#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
fn gen_local_methods(
    kind: ViewKind,
    has_mut: bool,
    all_mut: bool,
    orig_ty: &Type,
    all_ref_ty: &TokenStream,
    ptrs_expr: &TokenStream,
    const_ptrs_expr: &TokenStream,
    ptr_types: &TokenStream,
    const_ptr_types: &TokenStream,
    root: &TokenStream,
) -> TokenStream {
    let mut visitor_methods = quote! {
        #[inline(always)]
        pub fn visit<V>(&self, visitor: &mut V)
        where
            #const_ptr_types: #root::VisitRefPtrs<V>,
            V: ?Sized,
        {
            let ptrs = #const_ptrs_expr;
            unsafe { <#const_ptr_types as #root::VisitRefPtrs<V>>::visit_ref_ptrs(ptrs, visitor) }
        }

        #[inline(always)]
        pub fn try_visit<V, B>(&self, visitor: &mut V) -> ::core::ops::ControlFlow<B>
        where
            #const_ptr_types: #root::TryVisitRefPtrs<V, B>,
            V: ?Sized,
        {
            let ptrs = #const_ptrs_expr;
            unsafe { <#const_ptr_types as #root::TryVisitRefPtrs<V, B>>::try_visit_ref_ptrs(ptrs, visitor) }
        }
    };

    if all_mut {
        visitor_methods.extend(quote! {
            #[inline(always)]
            pub fn visit_mut<V>(&mut self, visitor: &mut V)
            where
                #ptr_types: #root::VisitMutPtrs<V>,
                V: ?Sized,
            {
                let ptrs = #ptrs_expr;
                unsafe { <#ptr_types as #root::VisitMutPtrs<V>>::visit_mut_ptrs(ptrs, visitor) }
            }

            #[inline(always)]
            pub fn try_visit_mut<V, B>(&mut self, visitor: &mut V) -> ::core::ops::ControlFlow<B>
            where
                #ptr_types: #root::TryVisitMutPtrs<V, B>,
                V: ?Sized,
            {
                let ptrs = #ptrs_expr;
                unsafe { <#ptr_types as #root::TryVisitMutPtrs<V, B>>::try_visit_mut_ptrs(ptrs, visitor) }
            }
        });
    }

    let visitor_methods = quote! {
        #root::__if_visitor! {
            #visitor_methods
        }
    };

    match kind {
        ViewKind::Mut => quote! {
            #[allow(dead_code, unreachable_pub, clippy::items_after_statements)]
            impl<'__view> __LocalViewStruct<'__view> {
                #[inline(always)]
                pub fn as_view(&mut self) -> #root::ViewMut<'_, #orig_ty> {
                    unsafe { #root::ViewMut::from_ptrs(#ptrs_expr) }
                }

                #[inline(always)]
                pub fn as_view_ref(&self) -> #root::ViewRef<'_, #orig_ty> {
                    unsafe { #root::ViewRef::from_ptrs(#const_ptrs_expr) }
                }

                #[inline(always)]
                pub fn into_view(self) -> #root::ViewMut<'__view, #orig_ty> {
                    unsafe { #root::ViewMut::from_ptrs(#ptrs_expr) }
                }

                #[inline(always)]
                pub fn narrow<Sub, Indices>(&mut self) -> #root::ViewMut<'_, Sub>
                where
                    Sub: #root::ExtractMut<#orig_ty, Indices>,
                    Indices: #root::FieldIdxList,
                {
                    let () = #root::AssertUnique::<Indices>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { #root::ViewMut::from_ptrs(Sub::extract_mut_ptrs(ptrs)) }
                }

                #[inline(always)]
                pub fn narrow_ref<Sub, Indices>(&self) -> #root::ViewRef<'_, Sub>
                where
                    Sub: #root::ExtractRef<#orig_ty, Indices>,
                {
                    let ptrs = #const_ptrs_expr;
                    unsafe { #root::ViewRef::from_ptrs(Sub::extract_ref_ptrs(ptrs)) }
                }

                #[inline(always)]
                pub fn split_view<'__out, Out, Indices>(&'__out mut self) -> Out
                where
                    Out: #root::ViewSplitOutput<'__out, #root::Mut<#orig_ty>, Indices>,
                {
                    let () = #root::AssertSplitValid::<Out::Spec>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { Out::split_output(ptrs) }
                }

                #[inline(always)]
                pub fn run<F, Marker, Indices, Out>(&mut self, mut f: F) -> Out
                where
                    F: #root::ViewTask<#root::Mut<#orig_ty>, Marker, Indices, Out>,
                {
                    let () = #root::AssertSplitValid::<F::Spec>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { f.execute_view(ptrs) }
                }

                #[inline(always)]
                pub fn with_ref<'__out, R: #root::RefTarget>(
                    &'__out mut self,
                    other: #root::ViewRef<'__out, R>,
                ) -> #root::View<'__out, #root::ViewPair<#root::Mut<#orig_ty>, #root::Ref<R>>> {
                    self.as_view().with_ref(other)
                }

                #[inline(always)]
                pub fn with_mut<'__out, M2: #root::MutTarget>(
                    &'__out mut self,
                    other: #root::ViewMut<'__out, M2>,
                ) -> #root::View<'__out, #root::ViewPair<#root::Mut<#orig_ty>, #root::Mut<M2>>> {
                    self.as_view().with_mut(other)
                }

                #[inline(always)]
                pub fn with_view<'__out, V2: #root::ViewTarget>(
                    &'__out mut self,
                    other: #root::View<'__out, V2>,
                ) -> #root::View<'__out, #root::ViewPair<#root::Mut<#orig_ty>, V2>> {
                    self.as_view().with_view(other)
                }

                #visitor_methods
            }
        },
        ViewKind::Ref => quote! {
            #[allow(dead_code, unreachable_pub, clippy::items_after_statements)]
            impl<'__view> __LocalViewStruct<'__view> {
                #[inline(always)]
                pub fn as_view(&self) -> #root::ViewRef<'__view, #orig_ty> {
                    unsafe { #root::ViewRef::from_ptrs(#const_ptrs_expr) }
                }

                #[inline(always)]
                pub fn narrow<Sub, Indices>(&self) -> #root::ViewRef<'__view, Sub>
                where
                    Sub: #root::ExtractRef<#orig_ty, Indices>,
                {
                    let ptrs = #const_ptrs_expr;
                    unsafe { #root::ViewRef::from_ptrs(Sub::extract_ref_ptrs(ptrs)) }
                }

                #[inline(always)]
                pub fn split_view<Out, Indices>(&self) -> Out
                where
                    Out: #root::ViewSplitOutput<'__view, #root::Ref<#orig_ty>, Indices>,
                {
                    let () = #root::AssertSplitValid::<Out::Spec>::OK;
                    let ptrs = #const_ptrs_expr;
                    unsafe { Out::split_output(ptrs) }
                }

                #[inline(always)]
                pub fn run<F, Marker, Indices, Out>(&self, mut f: F) -> Out
                where
                    F: #root::ViewTask<#root::Ref<#orig_ty>, Marker, Indices, Out>,
                {
                    let () = #root::AssertSplitValid::<F::Spec>::OK;
                    let ptrs = #const_ptrs_expr;
                    unsafe { f.execute_view(ptrs) }
                }

                #visitor_methods
            }
        },
        ViewKind::View if has_mut => quote! {
            #[allow(dead_code, unreachable_pub, clippy::items_after_statements)]
            impl<'__view> __LocalViewStruct<'__view> {
                #[inline(always)]
                pub fn as_view(&mut self) -> #root::View<'_, #orig_ty> {
                    unsafe { #root::View::from_ptrs(#ptrs_expr) }
                }

                #[inline(always)]
                pub fn into_view(self) -> #root::View<'__view, #orig_ty> {
                    unsafe { #root::View::from_ptrs(#ptrs_expr) }
                }

                #[inline(always)]
                pub fn narrow<Sub, Indices>(&mut self) -> #root::View<'_, Sub>
                where
                    Sub: #root::ExtractView<#orig_ty, Indices> + #root::ViewNarrowAccess<Indices>,
                {
                    let () = #root::AssertViewNarrow::<Sub, Indices>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { #root::View::from_ptrs(Sub::extract_view_ptrs(ptrs)) }
                }

                #[inline(always)]
                pub fn narrow_mut<Sub, Indices>(&mut self) -> #root::ViewMut<'_, Sub>
                where
                    Sub: #root::ExtractMutFromView<#orig_ty, Indices>,
                    Indices: #root::ViewPathList,
                {
                    let () = #root::AssertViewNarrowValid::<Indices>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { #root::ViewMut::from_ptrs(Sub::extract_mut_from_view(ptrs)) }
                }

                // View<'_, (Mut<Pos>, Ref<Vel>)> が展開された __LocalViewStruct では、
                // pos フィールドの型は &'__view mut Pos
                //
                // narrow_ref(&self) は &self（不変参照） で呼びたいため、self.pos から取り出せるのは &Pos（*const Pos）だけで、*mut Pos は作れない。
                //
                // そこで、
                //
                // 1. すべてのリーフを from_ref で *const にした式 #const_ptrs_expr を作る。
                // 2. 同時に、型の方もすべて #root::Ref<#ty> に差し替えた擬似ターゲット型 #all_ref_ty（(Ref<Pos>, Ref<Vel>)）を生成して ExtractRefFromView<#all_ref_ty, Indices> を呼ぶ。
                //
                // これによって、&mut フィールドを含む構造体からでも、
                // &self のまま型安全かつサウンドに ViewRef を切り出せる。
                #[inline(always)]
                pub fn narrow_ref<Sub, Indices>(&self) -> #root::ViewRef<'_, Sub>
                where
                    Sub: #root::ExtractRefFromView<#all_ref_ty, Indices>,
                {
                    let ptrs = #const_ptrs_expr;
                    unsafe { #root::ViewRef::from_ptrs(Sub::extract_ref_from_view(ptrs)) }
                }

                #[inline(always)]
                pub fn split_view<'__out, Out, Indices>(&'__out mut self) -> Out
                where
                    Out: #root::ViewSplitOutput<'__out, #orig_ty, Indices>,
                {
                    let () = #root::AssertSplitValid::<Out::Spec>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { Out::split_output(ptrs) }
                }

                #[inline(always)]
                pub fn run<F, Marker, Indices, Out>(&mut self, mut f: F) -> Out
                where
                    F: #root::ViewTask<#orig_ty, Marker, Indices, Out>,
                {
                    let () = #root::AssertSplitValid::<F::Spec>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { f.execute_view(ptrs) }
                }

                #[inline(always)]
                pub fn with_ref<'__out, R: #root::RefTarget>(
                    &'__out mut self,
                    other: #root::ViewRef<'__out, R>,
                ) -> #root::View<'__out, #root::ViewPair<#orig_ty, #root::Ref<R>>> {
                    self.as_view().with_ref(other)
                }

                #[inline(always)]
                pub fn with_mut<'__out, M2: #root::MutTarget>(
                    &'__out mut self,
                    other: #root::ViewMut<'__out, M2>,
                ) -> #root::View<'__out, #root::ViewPair<#orig_ty, #root::Mut<M2>>> {
                    self.as_view().with_mut(other)
                }

                #[inline(always)]
                pub fn with_view<'__out, V2: #root::ViewTarget>(
                    &'__out mut self,
                    other: #root::View<'__out, V2>,
                ) -> #root::View<'__out, #root::ViewPair<#orig_ty, V2>> {
                    self.as_view().with_view(other)
                }

                #visitor_methods
            }
        },
        ViewKind::View => quote! {
            #[allow(dead_code, unreachable_pub, clippy::items_after_statements)]
            impl<'__view> __LocalViewStruct<'__view> {
                #[inline(always)]
                pub fn as_view(&self) -> #root::View<'__view, #orig_ty> {
                    unsafe { #root::View::from_ptrs(#ptrs_expr) }
                }

                #[inline(always)]
                pub fn narrow<Sub, Indices>(&self) -> #root::View<'__view, Sub>
                where
                    Sub: #root::ExtractView<#orig_ty, Indices> + #root::ViewNarrowAccess<Indices>,
                {
                    let () = #root::AssertViewNarrow::<Sub, Indices>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { #root::View::from_ptrs(Sub::extract_view_ptrs(ptrs)) }
                }

                #[inline(always)]
                pub fn narrow_ref<Sub, Indices>(&self) -> #root::ViewRef<'__view, Sub>
                where
                    Sub: #root::ExtractRefFromView<#orig_ty, Indices>,
                {
                    let ptrs = #ptrs_expr;
                    unsafe { #root::ViewRef::from_ptrs(Sub::extract_ref_from_view(ptrs)) }
                }

                #[inline(always)]
                pub fn split_view<Out, Indices>(&self) -> Out
                where
                    Out: #root::ViewSplitOutput<'__view, #orig_ty, Indices>,
                {
                    let () = #root::AssertSplitValid::<Out::Spec>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { Out::split_output(ptrs) }
                }

                #[inline(always)]
                pub fn run<F, Marker, Indices, Out>(&self, mut f: F) -> Out
                where
                    F: #root::ViewTask<#orig_ty, Marker, Indices, Out>,
                {
                    let () = #root::AssertSplitValid::<F::Spec>::OK;
                    let ptrs = #ptrs_expr;
                    unsafe { f.execute_view(ptrs) }
                }

                #visitor_methods
            }
        },
    }
}

pub fn resolve_field_ident(ty: &Type, aliases: &HashMap<String, Ident>) -> Result<Ident> {
    if let Some(alias) = aliases.get(&normalize_type(ty)) {
        return Ok(alias.clone());
    }

    let Type::Path(type_path) = ty else {
        return Err(Error::new_spanned(
            ty,
            "cannot infer field name from non-path type; specify an alias",
        ));
    };

    let Some(last_seg) = type_path.path.segments.last() else {
        return Err(Error::new_spanned(ty, "empty type path in view tuple"));
    };

    let raw_name = last_seg.ident.to_string();
    let snake = to_snake_case(&raw_name);
    Ok(make_safe_ident(&snake, last_seg.ident.span()))
}

pub fn normalize_type(ty: &Type) -> String {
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
