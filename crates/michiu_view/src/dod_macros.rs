/// 既存の型（NewTypeや丸ごと借用したいサブStore等）に、
/// `ViewRef` / `ViewMut` / `narrow` / `Fetch` に必要なコアトレイトを一括実装するマクロ。
#[macro_export]
macro_rules! impl_dod_target {
    ($($Ty:ty),* $(,)?) => {
        $(
            impl $crate::__private::RefTarget for $Ty {
                type ConstPtrs = *const $Ty;
                type Refs<'a> = &'a $Ty where Self: 'a;

                #[inline(always)]
                unsafe fn ptrs_to_refs<'a>(ptr: Self::ConstPtrs) -> Self::Refs<'a> {
                    unsafe { &*ptr }
                }
                #[inline(always)]
                fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
                    ::core::ptr::from_ref::<$Ty>(refs)
                }
            }

            impl $crate::__private::MutTarget for $Ty {
                type MutPtrs = *mut $Ty;
                type MutRefs<'a> = &'a mut $Ty where Self: 'a;

                #[inline(always)]
                unsafe fn ptrs_to_mut_refs<'a>(ptr: Self::MutPtrs) -> Self::MutRefs<'a> {
                    unsafe { &mut *ptr }
                }
                #[inline(always)]
                fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
                    ::core::ptr::from_mut::<$Ty>(refs)
                }
                #[inline(always)]
                fn mut_to_const_ptrs(ptr: Self::MutPtrs) -> Self::ConstPtrs {
                    ptr.cast_const()
                }
            }

            impl<'a> From<&'a $Ty> for $crate::__private::ViewRef<'a, $Ty> {
                #[inline(always)]
                fn from(r: &'a $Ty) -> Self {
                    Self::new(r)
                }
            }

            impl<'a> From<&'a mut $Ty> for $crate::__private::ViewMut<'a, $Ty> {
                #[inline(always)]
                fn from(r: &'a mut $Ty) -> Self {
                    Self::new(r)
                }
            }

            impl $crate::__private::HasColRef<$Ty, $crate::__private::Idx<0>> for $Ty {
                #[inline(always)]
                unsafe fn get_ref_ptrs(ptr: Self::ConstPtrs) -> Self::ConstPtrs {
                    ptr
                }
            }

            impl $crate::__private::HasColMut<$Ty, $crate::__private::Idx<0>> for $Ty {
                #[inline(always)]
                unsafe fn get_mut_ptrs(ptr: Self::MutPtrs) -> Self::MutPtrs {
                    ptr
                }
            }

            impl<From: $crate::__private::HasColRef<$Ty, I>, I> $crate::__private::ExtractRef<From, I> for $Ty {
                #[inline(always)]
                unsafe fn extract_ref_ptrs(ptrs: From::ConstPtrs) -> Self::ConstPtrs {
                    unsafe { From::get_ref_ptrs(ptrs) }
                }
            }

            impl<From: $crate::__private::HasColMut<$Ty, I>, I> $crate::__private::ExtractMut<From, I> for $Ty {
                #[inline(always)]
                unsafe fn extract_mut_ptrs(ptrs: From::MutPtrs) -> Self::MutPtrs {
                    unsafe { From::get_mut_ptrs(ptrs) }
                }
            }

            impl<Store, Path> $crate::__private::FetchRef<Store, Path> for $Ty
            where
                Store: $crate::__private::BorrowStoreCol<$Ty, Path>,
            {
                const RANGES: &'static [$crate::__private::RangeNode] = &[$crate::__private::RangeNode::Span(
                    <Store as $crate::__private::BorrowStoreCol<$Ty, Path>>::BIT_OFFSET,
                    <Store as $crate::__private::BorrowStoreCol<$Ty, Path>>::BIT_LEN,
                )];

                #[inline(always)]
                unsafe fn fetch_ref_ptrs(store: *mut Store) -> Self::ConstPtrs {
                    unsafe { <Store as $crate::__private::BorrowStoreCol<$Ty, Path>>::col_ptr(store).cast_const() }
                }
            }

            impl<Store, Path> $crate::__private::FetchMut<Store, Path> for $Ty
            where
                Store: $crate::__private::BorrowStoreCol<$Ty, Path>,
            {
                const RANGES: &'static [$crate::__private::RangeNode] = &[$crate::__private::RangeNode::Span(
                    <Store as $crate::__private::BorrowStoreCol<$Ty, Path>>::BIT_OFFSET,
                    <Store as $crate::__private::BorrowStoreCol<$Ty, Path>>::BIT_LEN,
                )];

                #[inline(always)]
                unsafe fn fetch_mut_ptrs(store: *mut Store) -> Self::MutPtrs {
                    unsafe { <Store as $crate::__private::BorrowStoreCol<$Ty, Path>>::col_ptr(store) }
                }
            }
        )*
    };
}

/// NewType定義、干渉しない最小限のトレイト、DODコアトレイト実装を一括生成するマクロ
#[macro_export]
macro_rules! dod_cols {
    () => {};

    // 内部フィールドの可視性を省略した場合（構造体と同じ $vis を使う）
    (
        $(#[$meta:meta])*
        $vis:vis $Ty:ident ( $Inner:ty ) ;
        $($rest:tt)*
    ) => {
        $crate::__private::dod_cols!(@define $(#[$meta])* $vis struct $Ty ( $vis $Inner ));
        $crate::__private::dod_cols!($($rest)*);
    };

    // 内部フィールドの可視性を明示した場合
    (
        $(#[$meta:meta])*
        $vis:vis $Ty:ident ( $field_vis:vis $Inner:ty ) ;
        $($rest:tt)*
    ) => {
        $crate::__private::dod_cols!(@define $(#[$meta])* $vis struct $Ty ( $field_vis $Inner ));
        $crate::__private::dod_cols!($($rest)*);
    };

    // 実体生成
    (
        @define
        $(#[$meta:meta])*
        $vis:vis struct $Ty:ident ( $field_vis:vis $Inner:ty )
    ) => {
        $(#[$meta])*
        $vis struct $Ty($field_vis $Inner);

        impl ::core::ops::Deref for $Ty {
            type Target = $Inner;
            #[inline(always)]
            fn deref(&self) -> &Self::Target {
                &self.0
            }
        }

        impl ::core::ops::DerefMut for $Ty {
            #[inline(always)]
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.0
            }
        }

        impl ::core::convert::From<$Inner> for $Ty {
            #[inline(always)]
            fn from(inner: $Inner) -> Self {
                Self(inner)
            }
        }

        $crate::__private::impl_dod_target!($Ty);
    };
}
