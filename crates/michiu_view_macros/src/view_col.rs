use proc_macro2::TokenStream;
use quote::quote;
use syn::{DeriveInput, Error, Result};

pub fn expand(input: &DeriveInput) -> Result<TokenStream> {
    // ジェネリクスに対応しようとすると `impl<T> ... for MyCol<T>` のようにジェネリクス分割・合成が必要になり、
    // さらにトレイト衝突リスクも増えるため禁止する
    if !input.generics.params.is_empty() {
        return Err(Error::new_spanned(
            &input.generics,
            "`#[derive(ViewCol)]` does not support generic parameters.",
        ));
    }

    let ident = &input.ident;
    let root = crate::private_root();
    Ok(gen_view_target_impls(&quote!(#ident), &root))
}

// impl_view_target! と同じ
/// 指定された型 `ty` に対して `RefTarget` 〜 `Extract*FromView` のコアトレイトを生成する。
/// 
/// `#[derive(ViewStore)]` からも共通で利用する
#[allow(clippy::too_many_lines)]
pub fn gen_view_target_impls(ty: &TokenStream, root: &TokenStream) -> TokenStream {
    quote! {
        impl #root::Sealed for #ty {}

        unsafe impl #root::RefTarget for #ty {
            type ConstPtrs = *const #ty;
            type Refs<'a> = &'a #ty where Self: 'a;

            #[inline(always)]
            unsafe fn ptrs_to_refs<'a>(ptr: Self::ConstPtrs) -> Self::Refs<'a> {
                unsafe { &*ptr }
            }

            #[inline(always)]
            fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
                ::core::ptr::from_ref::<#ty>(refs)
            }
        }

        unsafe impl #root::MutTarget for #ty {
            type MutPtrs = *mut #ty;
            type MutRefs<'a> = &'a mut #ty where Self: 'a;

            #[inline(always)]
            unsafe fn ptrs_to_mut_refs<'a>(ptr: Self::MutPtrs) -> Self::MutRefs<'a> {
                unsafe { &mut *ptr }
            }

            #[inline(always)]
            fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
                ::core::ptr::from_mut::<#ty>(refs)
            }

            #[inline(always)]
            fn mut_to_const_ptrs(ptr: Self::MutPtrs) -> Self::ConstPtrs {
                ptr.cast_const()
            }
        }

        impl<'a> ::core::convert::From<&'a #ty> for #root::ViewRef<'a, #ty> {
            #[inline(always)]
            fn from(r: &'a #ty) -> Self {
                Self::new(r)
            }
        }

        impl<'a> ::core::convert::From<&'a mut #ty> for #root::ViewMut<'a, #ty> {
            #[inline(always)]
            fn from(r: &'a mut #ty) -> Self {
                Self::new(r)
            }
        }

        impl #root::HasColRef<#ty, #root::Idx<0>> for #ty {
            #[inline(always)]
            unsafe fn get_ref_ptrs(ptr: Self::ConstPtrs) -> Self::ConstPtrs {
                ptr
            }
        }

        impl #root::HasColMut<#ty, #root::Idx<0>> for #ty {
            #[inline(always)]
            unsafe fn get_mut_ptrs(ptr: Self::MutPtrs) -> Self::MutPtrs {
                ptr
            }
        }

        impl<From: #root::HasColRef<#ty, I>, I> #root::ExtractRef<From, I> for #ty {
            #[inline(always)]
            unsafe fn extract_ref_ptrs(ptrs: From::ConstPtrs) -> Self::ConstPtrs {
                unsafe { From::get_ref_ptrs(ptrs) }
            }
        }

        impl<From: #root::HasColMut<#ty, I>, I> #root::ExtractMut<From, I> for #ty {
            #[inline(always)]
            unsafe fn extract_mut_ptrs(ptrs: From::MutPtrs) -> Self::MutPtrs {
                unsafe { From::get_mut_ptrs(ptrs) }
            }
        }

        impl<Store, Path> #root::FetchRef<Store, Path> for #ty
        where
            Store: #root::BorrowStoreCol<#ty, Path>,
        {
            const RANGES: &'static [#root::RangeNode] = &[#root::RangeNode::Span(
                <Store as #root::BorrowStoreCol<#ty, Path>>::BIT_OFFSET,
                <Store as #root::BorrowStoreCol<#ty, Path>>::BIT_LEN,
            )];

            #[inline(always)]
            unsafe fn fetch_ref_ptrs(store: *const Store) -> Self::ConstPtrs {
                unsafe { <Store as #root::BorrowStoreCol<#ty, Path>>::col_const_ptr(store) }
            }
        }

        impl<Store, Path> #root::FetchMut<Store, Path> for #ty
        where
            Store: #root::BorrowStoreCol<#ty, Path>,
        {
            const RANGES: &'static [#root::RangeNode] = &[#root::RangeNode::Span(
                <Store as #root::BorrowStoreCol<#ty, Path>>::BIT_OFFSET,
                <Store as #root::BorrowStoreCol<#ty, Path>>::BIT_LEN,
            )];

            #[inline(always)]
            unsafe fn fetch_mut_ptrs(store: *mut Store) -> Self::MutPtrs {
                unsafe { <Store as #root::BorrowStoreCol<#ty, Path>>::col_ptr(store) }
            }
        }

        impl<From: #root::HasViewRefCol<#ty, I>, I> #root::ExtractRefFromView<From, I> for #ty {
            #[inline(always)]
            unsafe fn extract_ref_from_view(ptrs: From::Ptrs) -> Self::ConstPtrs {
                unsafe { From::get_view_ref_ptrs(ptrs) }
            }
        }

        impl<From: #root::HasViewMutCol<#ty, I>, I> #root::ExtractMutFromView<From, I> for #ty {
            #[inline(always)]
            unsafe fn extract_mut_from_view(ptrs: From::Ptrs) -> Self::MutPtrs {
                unsafe { From::get_view_mut_ptrs(ptrs) }
            }
        }
    }
}
