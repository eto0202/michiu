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

#[expect(clippy::expect_used)]
pub fn expand(input: &DeriveInput) -> Result<TokenStream> {
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "`#[derive(DodStore)]` does not support generic parameters.",
        ));
    }

    let Data::Struct(data_struct) = &input.data else {
        return Err(Error::new_spanned(
            input,
            "`#[derive(DodStore)]` can only be derived for structs.",
        ));
    };

    let Fields::Named(fields_named) = &data_struct.fields else {
        return Err(Error::new_spanned(
            &data_struct.fields,
            "`#[derive(DodStore)]` requires a struct with named fields.",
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
                    }
                });

                offset_terms.push(quote!(<#fty as #root::DodStore>::SLOT_COUNT));
            }
            FieldKind::Col => {
                // トークン列を空白除去して正規化し、同一Store内の重複カラム型を事前検出する
                let normalized_ty: String = quote!(#fty).to_string().split_whitespace().collect();

                if !seen_col_types.insert(normalized_ty) {
                    return Err(Error::new_spanned(
                        fty,
                        format!(
                            "duplicate column type `{}` in DodStore; wrap it in a NewType (e.g. `dod_cols!`) or mark it with `#[dod(opaque)]`",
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
    let dod_target_impls = crate::dod_col::gen_dod_target_impls(&quote!(#store_ident), &root);

    Ok(quote! {
        impl #root::DodStore for #store_ident {
            const SLOT_COUNT: usize = {
                const SUM: usize = #sum_expr;
                if SUM == 0 { 1 } else { SUM }
            };
        }

        unsafe impl #root::BorrowStoreCol<#store_ident, #root::Leaf> for #store_ident {
            const BIT_OFFSET: usize = 0;
            const BIT_LEN: usize = <Self as #root::DodStore>::SLOT_COUNT;

            #[inline(always)]
            unsafe fn col_ptr(store: *mut Self) -> *mut Self {
                store
            }
        }

        #dod_target_impls
        #(#field_impls)*
    })
}

fn parse_field_kind(attrs: &[syn::Attribute]) -> Result<FieldKind> {
    let mut kind: Option<FieldKind> = None;

    for attr in attrs {
        if !attr.path().is_ident("dod") {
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
                    meta.error("unknown `dod` attribute; expected `sub`, `opaque`, or `col`")
                );
            };

            if kind.is_some() {
                return Err(meta.error("conflicting `dod` attributes on the same field"));
            }
            kind = Some(next);
            Ok(())
        })?;
    }

    Ok(kind.unwrap_or(FieldKind::Col))
}
