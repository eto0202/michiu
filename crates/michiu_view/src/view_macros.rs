/// 既存の型（NewTypeや丸ごと借用したいサブStore等）に、
/// `ViewRef` / `ViewMut` / `narrow` / `Fetch` に必要なコアトレイトを一括実装するマクロ。
///
/// 実装内容:
///
/// 1: `RefTarget` / `MutTarget`
///
/// `ConstPtrs = *const $Ty`, `MutPtrs = *mut $Ty` に設定。
///
/// 2: `From<&'a $Ty>` / `From<&'a mut $Ty>`
///
/// 普通の参照 `&pos` から `ViewRef::from(&pos)` でビューを作れるようにする。
///
/// 3: 自分自身に対する `HasColRef<$Ty, Idx<0>>` / `HasColMut<$Ty, Idx<0>>`
///
/// 単体の `ViewMut<Pos>` でも、
/// タプルのときと同じように `.narrow::<Pos, _>()` や `.run(|p: ViewMut<Pos>| ...)` が動くようにするため。
///
/// 自分自身を長さ1のビューの0番目とみなす。
///
/// 4: 単体用の `ExtractRef<From, I>` / `ExtractMut<From, I>`
///
/// 親 `From` が `$Ty` を位置 `I` に持っていれば、単体 `$Ty` として切り出せるようになる。
///
/// 5: `FetchRef<Store, Path>` / `FetchMut<Store, Path>`
///
/// `Store` の中の `Path` の位置にある `$Ty` について、
/// `BIT_OFFSET` と `BIT_LEN` から `RangeNode::Span(offset, len)` を作り、ポインタ `col_ptr` で引っ張ってくる実装。
///
/// 6: `ExtractRefFromView` / `ExtractMutFromView`
///
/// 単体カラムを新しい View<'a, T> から引き抜く。
///
/// ---
///
/// サブStore自身にも `impl_view_target!` を当てれば、サブStore丸ごとも 1つの `Span` として安全に借りられる。
#[macro_export]
macro_rules! impl_view_target {
    ($($Ty:ty),* $(,)?) => {
        $(
            impl $crate::__private::Sealed for $Ty {}

            unsafe impl $crate::__private::RefTarget for $Ty {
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

            unsafe impl $crate::__private::MutTarget for $Ty {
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
                unsafe fn fetch_ref_ptrs(store: *const Store) -> Self::ConstPtrs {
                    unsafe { <Store as $crate::__private::BorrowStoreCol<$Ty, Path>>::col_const_ptr(store) }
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

            impl<From: $crate::__private::HasViewRefCol<$Ty, I>, I> $crate::__private::ExtractRefFromView<From, I> for $Ty {
                #[inline(always)]
                unsafe fn extract_ref_from_view(ptrs: From::Ptrs) -> Self::ConstPtrs {
                    unsafe { From::get_view_ref_ptrs(ptrs) }
                }
            }

            impl<From: $crate::__private::HasViewMutCol<$Ty, I>, I> $crate::__private::ExtractMutFromView<From, I> for $Ty {
                #[inline(always)]
                unsafe fn extract_mut_from_view(ptrs: From::Ptrs) -> Self::MutPtrs {
                    unsafe { From::get_view_mut_ptrs(ptrs) }
                }
            }
        )*
    };
}

/// NewType定義、干渉しない最小限のトレイト、Viewコアトレイト実装を一括生成するマクロ
///
/// # Examples
///
/// ```ignore
/// view_cols! {
///     pub Positions(Vec<f32>);
///     pub Velocities(Vec<f32>);
///     pub Healths(pub(crate) Vec<i32>); // 内側の公開範囲も指定できる
/// }
/// ```
///
/// 実装内容:
///
/// 1: `Deref` / `DerefMut`
///
/// 2: `From<Inner>`
///
/// 3: [`impl_view_target!($Ty)`](crate::impl_view_target)
#[macro_export]
macro_rules! view_cols {
    () => {};

    // 内部フィールドの可視性を省略した場合（構造体と同じ $vis を使う）
    (
        $(#[$meta:meta])*
        $vis:vis $Ty:ident ( $Inner:ty ) ;
        $($rest:tt)*
    ) => {
        $crate::__private::view_cols!(@define $(#[$meta])* $vis struct $Ty ( $vis $Inner ));
        $crate::__private::view_cols!($($rest)*);
    };

    // 内部フィールドの可視性を明示した場合
    (
        $(#[$meta:meta])*
        $vis:vis $Ty:ident ( $field_vis:vis $Inner:ty ) ;
        $($rest:tt)*
    ) => {
        $crate::__private::view_cols!(@define $(#[$meta])* $vis struct $Ty ( $field_vis $Inner ));
        $crate::__private::view_cols!($($rest)*);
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

        $crate::__private::impl_view_target!($Ty);
    };
}

#[macro_export]
macro_rules! borrow_ref {
    ($store:expr, $T:ty) => {
        $crate::__private::ViewStoreExt::borrow_ref::<$T, _>($store)
    };
}

#[macro_export]
macro_rules! borrow_mut {
    ($store:expr, $T:ty) => {
        $crate::__private::ViewStoreExt::borrow_mut::<$T, _>($store)
    };
}

// ============================================================================
// borrow_ref!(&cx, Map) が返すのは一時値 ViewRef<'a, Map>（'a は &cx の寿命）。
//
// 普通の .deref()（*view_ref）だと返り値の &Map が一時値 ViewRef の寿命に縛られてしまうが、
// .unpack() は ViewRef<'a, T> を消費して元の長い寿命 'a を持つ &'a Map をそのまま返す。
//
// 一時値 ViewRef がセミコロンの前に破棄されても、取り出された参照 &'a Map は &cx が生きている限り問題なく使い続けらる。
// ============================================================================

#[macro_export]
macro_rules! refs {
    ($store:expr, $T:ty) => {
        $crate::borrow_ref!($store, $T).unpack()
    };
}

#[macro_export]
macro_rules! muts {
    ($store:expr, $T:ty) => {
        $crate::borrow_mut!($store, $T).unpack()
    };
}
