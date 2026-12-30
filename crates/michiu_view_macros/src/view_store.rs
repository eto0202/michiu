use proc_macro2::{Literal, TokenStream};
use quote::quote;
use std::collections::HashSet;
use syn::{Data, DeriveInput, Error, Fields, Result};

#[derive(Clone, Copy, PartialEq, Eq)]
enum FieldKind {
    Col,
    Sub,
    Opaque,
}

// impl_view_store! と同じ
//
// `offset_terms` で足し算の式を組み立てている理由:
//
// `step_idx` (サブStoreの番号) は同じ構造体の中で数えるだけなので、
// proc-macro 側の変数 `step_idx += 1` で直接数えて、`Literal::usize_unsuffixed(step_idx)` で `Step<0, Tail>` を吐き出している。
//
// サブStore `PhysicsStore` の `SLOT_COUNT` は、別ファイルや別クレートにあるかもしれないため、proc-macro が動く段階ではまだ数値が分からない。
// そのため、`BIT_OFFSET` (位置オフセット) の計算では、`offset_terms` に式を貯めて `quote!(#(#offset_terms)+*)` で足し算の式を作っている。
//
// 型の重複は生成前に `HashSet` で型名 (空白を除去して正規化) をチェックしエラー表示。
//
// `crate::view_col::gen_view_target_impls(&quote!(#store_ident), &root)` を呼んで、`WorldStore` 自身にも RefTarget 〜 Extract*FromView の10トレイトを自動付与。
// これにより、他のさらに大きな Store から `#[view(sub)]` として丸ごと借りられるようになる。
#[expect(clippy::expect_used, clippy::too_many_lines)]
pub fn expand(input: &DeriveInput) -> Result<TokenStream> {
    // view_col と同じくジェネリクス禁止
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "`#[derive(ViewStore)]` does not support generic parameters.",
        ));
    }

    let Data::Struct(data_struct) = &input.data else {
        return Err(Error::new_spanned(
            input,
            "`#[derive(ViewStore)]` can only be derived for structs.",
        ));
    };

    let Fields::Named(fields_named) = &data_struct.fields else {
        return Err(Error::new_spanned(
            &data_struct.fields,
            "`#[derive(ViewStore)]` requires a struct with named fields.",
        ));
    };

    let store_ident = &input.ident;
    let root = crate::private_root();

    let mut offset_terms: Vec<TokenStream> = vec![quote!(0usize)];
    let mut step_idx: usize = 0;
    let mut field_impls: Vec<TokenStream> = Vec::new();
    let mut seen_col_types: HashSet<String> = HashSet::new();

    for field in &fields_named.named {
        let fname = field
            .ident
            .as_ref()
            .expect("named field must have an ident");
        let fty = &field.ty;
        let kind = parse_field_kind(&field.attrs)?;

        let offset_expr = quote!(#(#offset_terms)+*);

        match kind {
            FieldKind::Sub => {
                let step_lit = Literal::usize_unsuffixed(step_idx);
                step_idx += 1;

                field_impls.push(quote! {
                    unsafe impl<Col, Tail> #root::BorrowStoreCol<Col, #root::Step<#step_lit, Tail>> for #store_ident
                    where
                        #fty: #root::BorrowStoreCol<Col, Tail>,
                    {
                        const BIT_OFFSET: usize = (#offset_expr) + <#fty as #root::BorrowStoreCol<Col, Tail>>::BIT_OFFSET;
                        const BIT_LEN: usize = <#fty as #root::BorrowStoreCol<Col, Tail>>::BIT_LEN;

                        #[inline(always)]
                        unsafe fn col_ptr(store: *mut Self) -> *mut Col {
                            let sub = unsafe { ::core::ptr::addr_of_mut!((*store).#fname) };
                            unsafe { <#fty as #root::BorrowStoreCol<Col, Tail>>::col_ptr(sub) }
                        }

                        #[inline(always)]
                        unsafe fn col_const_ptr(store: *const Self) -> *const Col {
                            let sub = unsafe { ::core::ptr::addr_of!((*store).#fname) };
                            unsafe { <#fty as #root::BorrowStoreCol<Col, Tail>>::col_const_ptr(sub) }
                        }
                    }
                });

                offset_terms.push(quote!(<#fty as #root::ViewStore>::SLOT_COUNT));
            }
            FieldKind::Col => {
                // トークン列を空白除去して正規化し、同一Store内の重複カラム型を事前検出する
                let normalized_ty: String = quote!(#fty).to_string().split_whitespace().collect();

                if !seen_col_types.insert(normalized_ty) {
                    return Err(Error::new_spanned(
                        fty,
                        format!(
                            "duplicate column type `{}` in ViewStore; wrap it in a NewType (e.g. `view_cols!`) or mark it with `#[view(opaque)]`",
                            quote!(#fty)
                        ),
                    ));
                }

                field_impls.push(quote! {
                    unsafe impl #root::BorrowStoreCol<#fty, #root::Leaf> for #store_ident {
                        const BIT_OFFSET: usize = #offset_expr;
                        const BIT_LEN: usize = 1;

                        #[inline(always)]
                        unsafe fn col_ptr(store: *mut Self) -> *mut #fty {
                            unsafe { ::core::ptr::addr_of_mut!((*store).#fname) }
                        }

                        #[inline(always)]
                        unsafe fn col_const_ptr(store: *const Self) -> *const #fty {
                            unsafe { ::core::ptr::addr_of!((*store).#fname) }
                        }
                    }
                });

                offset_terms.push(quote!(1usize));
            }
            FieldKind::Opaque => {
                // 個別借用の対象にしないため BorrowStoreCol もスロット加算もしない
            }
        }
    }

    let sum_expr = quote!(#(#offset_terms)+*);
    let view_target_impls = crate::view_col::gen_view_target_impls(&quote!(#store_ident), &root);

    Ok(quote! {
        impl #root::ViewStore for #store_ident {
            const SLOT_COUNT: usize = {
                const SUM: usize = #sum_expr;
                if SUM == 0 { 1 } else { SUM }
            };
        }

        unsafe impl #root::BorrowStoreCol<#store_ident, #root::Leaf> for #store_ident {
            const BIT_OFFSET: usize = 0;
            const BIT_LEN: usize = <Self as #root::ViewStore>::SLOT_COUNT;

            #[inline(always)]
            unsafe fn col_ptr(store: *mut Self) -> *mut Self {
                store
            }

            #[inline(always)]
            unsafe fn col_const_ptr(store: *const Self) -> *const Self {
                store
            }
        }

        #view_target_impls
        #(#field_impls)*
    })
}

fn parse_field_kind(attrs: &[syn::Attribute]) -> Result<FieldKind> {
    let mut kind: Option<FieldKind> = None;

    for attr in attrs {
        if !attr.path().is_ident("view") {
            continue;
        }

        attr.parse_nested_meta(|meta| {
            let next = if meta.path.is_ident("sub") {
                FieldKind::Sub
            } else if meta.path.is_ident("opaque") {
                FieldKind::Opaque
            } else if meta.path.is_ident("col") {
                FieldKind::Col
            } else {
                return Err(
                    meta.error("unknown `view` attribute; expected `sub`, `opaque`, or `col`")
                );
            };

            if kind.is_some() {
                return Err(meta.error("conflicting `view` attributes on the same field"));
            }
            kind = Some(next);
            Ok(())
        })?;
    }

    Ok(kind.unwrap_or(FieldKind::Col))
}
