#![expect(clippy::inline_always)]
#![recursion_limit = "256"]

use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::{
    collections::{HashMap, HashSet},
    marker::PhantomData,
};

/// 読み取り専用ビュー。
/// `'a` に対して共変（Covariant）であり、中身に関わらず常に `Copy` 。
pub struct ViewRef<'a, T: RefTarget> {
    ptrs: T::ConstPtrs,
    _marker: PhantomData<&'a T>,
}

/// 可変ビュー。
/// `'a` に対して共変、`T` に対して不変（`&'a mut T` と同じ）であり、`Copy` ではない。
pub struct ViewMut<'a, T: MutTarget> {
    ptrs: T::MutPtrs,
    _marker: PhantomData<&'a mut T>,
}

// 標準の &'a T と &'a mut T と同じ Send / Sync ルール
unsafe impl<T: RefTarget + Sync> Send for ViewRef<'_, T> {}
unsafe impl<T: RefTarget + Sync> Sync for ViewRef<'_, T> {}
unsafe impl<T: MutTarget + Send> Send for ViewMut<'_, T> {}
unsafe impl<T: MutTarget + Sync> Sync for ViewMut<'_, T> {}

// ============================================================================
// ターゲットトレイト
// 単体カラム、およびタプルに対して実装される
// ============================================================================
/// `ViewRef` の型パラメータとして指定可能なターゲット。
pub trait RefTarget: Sized {
    /// 内部で保持する `*const` ポインタ（またはそのタプル）。ライフタイムを持たない。
    type ConstPtrs: Copy;
    /// `unpack()` で返される実際の参照（またはそのタプル）。
    type Refs<'a>
    where
        Self: 'a;

    /// # Safety
    /// 渡されるポインタ群が有効であり、`'a` の期間中エイリアス規約（Shared）を満たすこと。
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a>;

    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs;
}

/// `ViewMut` の型パラメータとして指定可能なターゲット。
/// 可変アクセスできるものは不変アクセスも可能なため `RefTarget` を継承する。
pub trait MutTarget: RefTarget {
    /// 内部で保持する `*mut` ポインタ（またはそのタプル）。ライフタイムを持たない。
    type MutPtrs: Copy;
    /// `unpack()` で返される実際の可変参照（またはそのタプル）。
    type MutRefs<'a>
    where
        Self: 'a;

    /// # Safety
    /// 渡されるポインタ群が有効であり、互いに重複せず、`'a` の期間中排他（Exclusive）であること。
    unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a>;

    fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs;

    fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs;
}

// ============================================================================
// ViewRef / ViewMut のメソッド群
// ============================================================================
impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// 通常の参照（または参照タプル）から `ViewRef` を構築する。
    #[inline(always)]
    pub fn new(refs: T::Refs<'a>) -> Self {
        Self {
            ptrs: T::refs_to_ptrs(refs),
            _marker: PhantomData,
        }
    }

    /// 内部用コンストラクタ（`SplitBorrow` や `#[derive(DodStore)]` から呼ばれる）。
    ///
    /// # Safety
    /// ポインタ群が `'a` の間有効かつ不変借用ルールを満たしていること。
    #[inline(always)]
    pub unsafe fn from_ptrs(ptrs: T::ConstPtrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// 内部ポインタを取り出す（`narrow` や `#[dod_fn]` 内部用）。
    #[inline(always)]
    pub fn as_ptrs(self) -> T::ConstPtrs {
        self.ptrs
    }

    /// 参照（または参照タプル）へ展開する。
    #[inline(always)]
    pub fn unpack(self) -> T::Refs<'a> {
        unsafe { T::ptrs_to_refs(self.ptrs) }
    }
}

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// 可変参照（または可変参照タプル）から `ViewMut` を構築する。
    #[inline(always)]
    pub fn new(refs: T::MutRefs<'a>) -> Self {
        Self {
            ptrs: T::mut_refs_to_ptrs(refs),
            _marker: PhantomData,
        }
    }

    /// 内部用コンストラクタ（`SplitBorrow` や `#[derive(DodStore)]` から呼ばれる）。
    ///
    /// # Safety
    /// ポインタ群が `'a` の間有効かつ互いに重複しない排他借用ルールを満たしていること。
    #[inline(always)]
    pub unsafe fn from_ptrs(ptrs: T::MutPtrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// 可変参照（または可変参照タプル）へ消費して展開する。
    #[inline(always)]
    pub fn unpack(self) -> T::MutRefs<'a> {
        unsafe { T::ptrs_to_mut_refs(self.ptrs) }
    }

    /// ループ内やコールバック内で、消費せずに短いライフタイムで再借用する。
    #[inline(always)]
    pub fn reborrow(&mut self) -> ViewMut<'_, T> {
        // &mut self を借りている間のみ有効な短い寿命の ViewMut を返すため排他性は維持される
        ViewMut {
            ptrs: self.ptrs,
            _marker: PhantomData,
        }
    }

    /// 一時的に読み取り専用の `ViewRef` として借りる。
    #[inline(always)]
    pub fn as_ref(&self) -> ViewRef<'_, T> {
        ViewRef {
            ptrs: T::mut_to_const_ptrs(self.ptrs),
            _marker: PhantomData,
        }
    }
}

// ViewRef は参照のみを持つため無条件で Copy / Clone
impl<T: RefTarget> Copy for ViewRef<'_, T> {}
impl<T: RefTarget> Clone for ViewRef<'_, T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

// タプル
impl RefTarget for () {
    type ConstPtrs = ();
    type Refs<'a>
        = ()
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>((): Self::ConstPtrs) -> Self::Refs<'a> {}

    #[inline(always)]
    fn refs_to_ptrs((): Self::Refs<'_>) -> Self::ConstPtrs {}
}
impl MutTarget for () {
    type MutPtrs = ();
    type MutRefs<'a>
        = ()
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_mut_refs<'a>((): Self::MutPtrs) -> Self::MutRefs<'a> {}

    #[inline(always)]
    fn mut_refs_to_ptrs((): Self::MutRefs<'_>) -> Self::MutPtrs {}

    #[inline(always)]
    fn mut_to_const_ptrs((): Self::MutPtrs) -> Self::ConstPtrs {}
}

// 残りはマクロで生成
macro_rules! impl_view_target_tuple {
    ($(($T:ident : $idx:tt)),+ $(,)?) => {
        impl<$($T: RefTarget),+> RefTarget for ($($T,)+) {
            type ConstPtrs = ($($T::ConstPtrs,)+);
            type Refs<'a> = ($($T::Refs<'a>,)+) where Self: 'a;

            #[inline(always)]
            unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a> {
                unsafe { ($($T::ptrs_to_refs(ptrs.$idx),)+) }
            }

            #[inline(always)]
            fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
                ($($T::refs_to_ptrs(refs.$idx),)+)
            }
        }

        impl<$($T: MutTarget),+> MutTarget for ($($T,)+) {
            type MutPtrs = ($($T::MutPtrs,)+);
            type MutRefs<'a> = ($($T::MutRefs<'a>,)+) where Self: 'a;

            #[inline(always)]
            unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a> {
                unsafe { ($($T::ptrs_to_mut_refs(ptrs.$idx),)+) }
            }

            #[inline(always)]
            fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
                ($($T::mut_refs_to_ptrs(refs.$idx),)+)
            }

            #[inline(always)]
            fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs {
                ($($T::mut_to_const_ptrs(ptrs.$idx),)+)
            }
        }

        impl<'a, $($T: RefTarget<ConstPtrs = *const $T>),+> From<($(&'a $T,)+)> for ViewRef<'a, ($($T,)+)> {
            #[inline(always)]
            fn from(refs: ($(&'a $T,)+)) -> Self {
                unsafe { Self::from_ptrs(($(std::ptr::from_ref::<$T>(refs.$idx),)+)) }
            }
        }

        impl<'a, $($T: MutTarget<MutPtrs = *mut $T>),+> From<($(&'a mut $T,)+)> for ViewMut<'a, ($($T,)+)> {
            #[inline(always)]
            fn from(refs: ($(&'a mut $T,)+)) -> Self {
                unsafe { Self::from_ptrs(($(std::ptr::from_mut::<$T>(refs.$idx),)+)) }
            }
        }
    };
}

macro_rules! for_each_tuple {
    ($cb:ident, [ $($acc:tt)* ] ; ) => {};
    ($cb:ident, [ $($acc:tt)* ] ; $head:tt $(, $tail:tt)* $(,)?) => {
        $cb!($($acc)* $head);
        for_each_tuple!($cb, [ $($acc)* $head, ] ; $($tail),*);
    };
}

macro_rules! for_each_tuple_tiered {
    ($cb:ident, [ $($acc:tt)* ] ; ) => {};
    (
        $cb:ident, [ $($acc:tt)* ] ;
        @tier $feat:tt => [ $($item:tt),+ $(,)? ]
        $(, @tier $rest_feat:tt => [ $($rest_item:tt),+ $(,)? ])* $(,)?
    ) => {
        #[cfg(feature = $feat)]
        for_each_tuple!($cb, [ $($acc)* ] ; $($item),+);

        #[cfg(feature = $feat)]
        for_each_tuple_tiered!(
            $cb, [ $($acc)* $($item,)+ ] ;
            $(@tier $rest_feat => [ $($rest_item),+ ]),*
        );
    };
}

#[rustfmt::skip]
for_each_tuple_tiered!(
    impl_view_target_tuple, [];
    @tier "view-10" => [
        (P0: 0), (P1: 1), (P2: 2), (P3: 3), (P4: 4),
        (P5: 5), (P6: 6), (P7: 7), (P8: 8), (P9: 9),
    ],
    @tier "view-20" => [
        (P10: 10), (P11: 11), (P12: 12), (P13: 13), (P14: 14),
        (P15: 15), (P16: 16), (P17: 17), (P18: 18), (P19: 19),
    ],
    @tier "view-30" => [
        (P20: 20), (P21: 21), (P22: 22), (P23: 23), (P24: 24),
        (P25: 25), (P26: 26), (P27: 27), (P28: 28), (P29: 29),
    ],
    @tier "view-40" => [
        (P30: 30), (P31: 31), (P32: 32), (P33: 33), (P34: 34),
        (P35: 35), (P36: 36), (P37: 37), (P38: 38), (P39: 39),
    ],
    @tier "view-50" => [
        (P40: 40), (P41: 41), (P42: 42), (P43: 43), (P44: 44),
        (P45: 45), (P46: 46), (P47: 47), (P48: 48), (P49: 49),
    ],
    @tier "view-60" => [
        (P50: 50), (P51: 51), (P52: 52), (P53: 53), (P54: 54),
        (P55: 55), (P56: 56), (P57: 57), (P58: 58), (P59: 59),
    ],
    @tier "view-70" => [
        (P60: 60), (P61: 61), (P62: 62), (P63: 63), (P64: 64),
        (P65: 65), (P66: 66), (P67: 67), (P68: 68), (P69: 69),
    ],
    @tier "view-80" => [
        (P70: 70), (P71: 71), (P72: 72), (P73: 73), (P74: 74),
        (P75: 75), (P76: 76), (P77: 77), (P78: 78), (P79: 79),
    ],
    @tier "view-90" => [
        (P80: 80), (P81: 81), (P82: 82), (P83: 83), (P84: 84),
        (P85: 85), (P86: 86), (P87: 87), (P88: 88), (P89: 89),
    ],
    @tier "view-100" => [
        (P90: 90), (P91: 91), (P92: 92), (P93: 93), (P94: 94),
        (P95: 95), (P96: 96), (P97: 97), (P98: 98), (P99: 99),
    ],
);

// ============================================================================
// 位置特定とコンパイル時重複検証
// ============================================================================
/// タプル内の位置を表すインデックス
pub struct Idx<const N: usize>;

pub trait FieldIdx {
    const POS: usize;
}

impl<const N: usize> FieldIdx for Idx<N> {
    const POS: usize = N;
}

pub trait FieldIdxList {
    const POSITIONS: &'static [usize];
}

// 単体・空タプル用
impl FieldIdxList for () {
    const POSITIONS: &'static [usize] = &[];
}
impl<const N: usize> FieldIdxList for Idx<N> {
    const POSITIONS: &'static [usize] = &[N];
}

/// コンパイル時重複チェックを行うためのヘルパー
#[doc(hidden)]
pub struct AssertUnique<Indices: FieldIdxList + ?Sized>(PhantomData<Indices>);

// OK の評価をマクロの外に出す
impl<Indices: FieldIdxList + ?Sized> AssertUnique<Indices> {
    pub const OK: () = assert_unique_positions(Indices::POSITIONS);
}

#[doc(hidden)]
#[expect(clippy::manual_assert, clippy::panic)]
pub const fn assert_unique_positions(positions: &[usize]) {
    let mut i = 0;
    while i < positions.len() {
        let mut j = i + 1;
        while j < positions.len() {
            if positions[i] == positions[j] {
                panic!("Duplicate mutable borrow detected in ViewMut::narrow()!");
            }
            j += 1;
        }
        i += 1;
    }
}

// ============================================================================
// 要素抽出・サブビュー構築トレイト
// ============================================================================
/// `Self`（単体カラム）のポインタを、親ターゲットのポインタ群の `Idx` 番目から取り出す。
pub trait HasColRef<Col: RefTarget, Idx>: RefTarget {
    /// # Safety
    /// 渡された `ptrs` が有効であること。
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs;
}

pub trait HasColMut<Col: MutTarget, Idx>: MutTarget + HasColRef<Col, Idx> {
    /// # Safety
    /// 渡された `ptrs` が有効であること。
    unsafe fn get_mut_ptrs(ptrs: Self::MutPtrs) -> Col::MutPtrs;
}

/// `From` ビューからサブビュー `Self` を読み取り専用として抜き出す。
pub trait ExtractRef<From: RefTarget, Indices>: RefTarget {
    /// # Safety
    /// 渡された `ptrs` が有効であること。
    unsafe fn extract_ref_ptrs(ptrs: From::ConstPtrs) -> Self::ConstPtrs;
}

/// `From` ビューからサブビュー `Self` を可変として抜き出す。
pub trait ExtractMut<From: MutTarget, Indices>: MutTarget {
    /// # Safety
    /// 渡された `ptrs` が有効かつ `Indices` 間で重複借用が起きないこと。
    unsafe fn extract_mut_ptrs(ptrs: From::MutPtrs) -> Self::MutPtrs
    where
        Indices: FieldIdxList;
}

// ============================================================================
// ViewRef / ViewMut への narrow メソッド実装
// ============================================================================
impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// 親 `ViewRef` から、必要な部分だけの `ViewRef` を切り出す（元の寿命 `'a` を維持）。
    #[inline(always)]
    pub fn narrow<Sub, Indices>(self) -> ViewRef<'a, Sub>
    where
        Sub: ExtractRef<T, Indices>,
    {
        unsafe { ViewRef::from_ptrs(Sub::extract_ref_ptrs(self.ptrs)) }
    }
}

impl<T: MutTarget> ViewMut<'_, T> {
    /// 親 `ViewMut` から、必要な部分だけの `ViewMut` を一時的に切り出す。
    /// 同じ要素を2回指定するとコンパイルエラーになる。
    #[inline(always)]
    pub fn narrow<Sub, Indices>(&mut self) -> ViewMut<'_, Sub>
    where
        Indices: FieldIdxList,
        Sub: ExtractMut<T, Indices>,
    {
        let () = AssertUnique::<Indices>::OK;
        unsafe { ViewMut::from_ptrs(Sub::extract_mut_ptrs(self.ptrs)) }
    }

    /// 親 `ViewMut` から、必要な部分だけの読み取り専用 `ViewRef` を一時的に切り出す。
    #[inline(always)]
    pub fn narrow_ref<Sub, Indices>(&self) -> ViewRef<'_, Sub>
    where
        Sub: ExtractRef<T, Indices>,
    {
        unsafe { ViewRef::from_ptrs(Sub::extract_ref_ptrs(T::mut_to_const_ptrs(self.ptrs))) }
    }
}

// ============================================================================
// () 空タプル・単体カラム用の実装
// ============================================================================
impl<From: RefTarget> ExtractRef<From, ()> for () {
    #[inline(always)]
    unsafe fn extract_ref_ptrs(_: From::ConstPtrs) -> Self::ConstPtrs {}
}

impl<From: MutTarget> ExtractMut<From, ()> for () {
    #[inline(always)]
    unsafe fn extract_mut_ptrs(_: From::MutPtrs) -> Self::MutPtrs {}
}

// 単体カラム向けの第1段階マクロ（dod_cols! / #[derive(DodCol)]）が各型に生成するコード
/*
impl HasColRef<ParentsSecondary, Idx<0>> for ParentsSecondary {
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptr: Self::ConstPtrs) -> Self::ConstPtrs { ptr }
}
impl HasColMut<ParentsSecondary, Idx<0>> for ParentsSecondary {
    #[inline(always)]
    unsafe fn get_mut_ptrs(ptr: Self::MutPtrs) -> Self::MutPtrs { ptr }
}
impl<From: HasColRef<ParentsSecondary, I>, I> ExtractRef<From, I> for ParentsSecondary {
    #[inline(always)]
    unsafe fn extract_ref_ptrs(ptrs: From::ConstPtrs) -> Self::ConstPtrs {
        unsafe { From::get_ref_ptrs(ptrs) }
    }
}
impl<From: HasColMut<ParentsSecondary, I>, I> ExtractMut<From, I> for ParentsSecondary {
    #[inline(always)]
    unsafe fn extract_mut_ptrs(ptrs: From::MutPtrs) -> Self::MutPtrs {
        unsafe { From::get_mut_ptrs(ptrs) }
    }
}
*/

// ============================================================================
// タプル用のマクロ
// ============================================================================
macro_rules! impl_has_col_tuple {
    ($(($all:ident : $all_idx:tt : $I:ident)),+ $(,)?) => {
        impl_has_col_tuple!(@iter [$($all),+] ; $($all : $all_idx),+);
    };
    (@iter [$($all:ident),+] ; ) => {};
    (@iter [$($all:ident),+] ; $Target:ident : $idx:tt $(, $rest_T:ident : $rest_idx:tt)*) => {
        impl<$($all: RefTarget),+> HasColRef<$Target, Idx<$idx>> for ($($all,)+) {
            #[inline(always)]
            unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> <$Target as RefTarget>::ConstPtrs {
                ptrs.$idx
            }
        }

        impl<$($all: MutTarget),+> HasColMut<$Target, Idx<$idx>> for ($($all,)+) {
            #[inline(always)]
            unsafe fn get_mut_ptrs(ptrs: Self::MutPtrs) -> <$Target as MutTarget>::MutPtrs {
                ptrs.$idx
            }
        }

        impl_has_col_tuple!(@iter [$($all),+] ; $($rest_T : $rest_idx),*);
    };
}

macro_rules! impl_extract_tuple {
    ($(($S:ident : $idx:tt : $I:ident)),+ $(,)?) => {
        impl<$($I: FieldIdx),+> FieldIdxList for ($($I,)+) {
            const POSITIONS: &'static [usize] = &[$($I::POS),+];
        }

        impl<From, $($S, $I),+> ExtractRef<From, ($($I,)+)> for ($($S,)+)
        where
            From: RefTarget $(+ HasColRef<$S, $I>)+,
            $($S: RefTarget,)+
        {
            #[inline(always)]
            unsafe fn extract_ref_ptrs(ptrs: From::ConstPtrs) -> Self::ConstPtrs {
                unsafe { ($(<From as HasColRef<$S, $I>>::get_ref_ptrs(ptrs),)+) }
            }
        }

        impl<From, $($S, $I),+> ExtractMut<From, ($($I,)+)> for ($($S,)+)
        where
            From: MutTarget $(+ HasColMut<$S, $I>)+,
            $($S: MutTarget,)+
            $($I: FieldIdx,)+
        {
            #[inline(always)]
            unsafe fn extract_mut_ptrs(ptrs: From::MutPtrs) -> Self::MutPtrs {
                unsafe { ($(<From as HasColMut<$S, $I>>::get_mut_ptrs(ptrs),)+) }
            }
        }
    };
}

macro_rules! impl_narrow_tuple {
    ($($args:tt)*) => {
        impl_has_col_tuple!($($args)*);
        impl_extract_tuple!($($args)*);
    };
}

#[rustfmt::skip]
for_each_tuple_tiered!(
    impl_narrow_tuple, [];
    @tier "view-10" => [
        (P0: 0: I0), (P1: 1: I1), (P2: 2: I2), (P3: 3: I3), (P4: 4: I4),
        (P5: 5: I5), (P6: 6: I6), (P7: 7: I7), (P8: 8: I8), (P9: 9: I9),
    ],
    @tier "view-20" => [
        (P10: 10: I10), (P11: 11: I11), (P12: 12: I12), (P13: 13: I13), (P14: 14: I14),
        (P15: 15: I15), (P16: 16: I16), (P17: 17: I17), (P18: 18: I18), (P19: 19: I19),
    ],
    @tier "view-30" => [
        (P20: 20: I20), (P21: 21: I21), (P22: 22: I22), (P23: 23: I23), (P24: 24: I24),
        (P25: 25: I25), (P26: 26: I26), (P27: 27: I27), (P28: 28: I28), (P29: 29: I29),
    ],
    @tier "view-40" => [
        (P30: 30: I30), (P31: 31: I31), (P32: 32: I32), (P33: 33: I33), (P34: 34: I34),
        (P35: 35: I35), (P36: 36: I36), (P37: 37: I37), (P38: 38: I38), (P39: 39: I39),
    ],
    @tier "view-50" => [
        (P40: 40: I40), (P41: 41: I41), (P42: 42: I42), (P43: 43: I43), (P44: 44: I44),
        (P45: 45: I45), (P46: 46: I46), (P47: 47: I47), (P48: 48: I48), (P49: 49: I49),
    ],
    @tier "view-60" => [
        (P50: 50: I50), (P51: 51: I51), (P52: 52: I52), (P53: 53: I53), (P54: 54: I54),
        (P55: 55: I55), (P56: 56: I56), (P57: 57: I57), (P58: 58: I58), (P59: 59: I59),
    ],
    @tier "view-70" => [
        (P60: 60: I60), (P61: 61: I61), (P62: 62: I62), (P63: 63: I63), (P64: 64: I64),
        (P65: 65: I65), (P66: 66: I66), (P67: 67: I67), (P68: 68: I68), (P69: 69: I69),
    ],
    @tier "view-80" => [
        (P70: 70: I70), (P71: 71: I71), (P72: 72: I72), (P73: 73: I73), (P74: 74: I74),
        (P75: 75: I75), (P76: 76: I76), (P77: 77: I77), (P78: 78: I78), (P79: 79: I79),
    ],
    @tier "view-90" => [
        (P80: 80: I80), (P81: 81: I81), (P82: 82: I82), (P83: 83: I83), (P84: 84: I84),
        (P85: 85: I85), (P86: 86: I86), (P87: 87: I87), (P88: 88: I88), (P89: 89: I89),
    ],
    @tier "view-100" => [
        (P90: 90: I90), (P91: 91: I91), (P92: 92: I92), (P93: 93: I93), (P94: 94: I94),
        (P95: 95: I95), (P96: 96: I96), (P97: 97: I97), (P98: 98: I98), (P99: 99: I99),
    ],
);

// ====================================================
// テスト用
// ====================================================
new_key_type! {
    pub struct Key;
}

pub struct TestSlotMap(pub SlotMap<Key, ()>);
pub struct TestSecondaryMap(pub SecondaryMap<Key, f32>);
pub struct TestSparseSecondaryMap(pub SparseSecondaryMap<Key, f32>);

pub struct TestVec(pub Vec<Key>);
pub struct TestSmallVec(pub SmallVec<[Key; 4]>);

pub struct TestHashMap(pub HashMap<Key, f32>);
pub struct TestHashSet(pub HashSet<Key>);

pub struct TestFxHashMap(pub FxHashMap<Key, f32>);
pub struct TestFxHashSet(pub FxHashSet<Key>);

// テスト用の第1段階マクロ（dod_cols!）のプロトタイプ
macro_rules! impl_dod_col {
    ($($Ty:ident ($Inner:ty)),* $(,)?) => {
        $(
            impl core::ops::Deref for $Ty {
                type Target = $Inner;
                #[inline(always)]
                fn deref(&self) -> &Self::Target { &self.0 }
            }

            impl core::ops::DerefMut for $Ty {
                #[inline(always)]
                fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
            }

            impl RefTarget for $Ty {
                type ConstPtrs = *const $Ty;
                type Refs<'a> = &'a $Ty where Self: 'a;

                #[inline(always)]
                unsafe fn ptrs_to_refs<'a>(ptr: Self::ConstPtrs) -> Self::Refs<'a> {
                    unsafe { &*ptr }
                }
                #[inline(always)]
                fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
                    std::ptr::from_ref::<$Ty>(refs)
                }
            }

            impl MutTarget for $Ty {
                type MutPtrs = *mut $Ty;
                type MutRefs<'a> = &'a mut $Ty where Self: 'a;

                #[inline(always)]
                unsafe fn ptrs_to_mut_refs<'a>(ptr: Self::MutPtrs) -> Self::MutRefs<'a> {
                    unsafe { &mut *ptr }
                }
                #[inline(always)]
                fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
                    std::ptr::from_mut::<$Ty>(refs)
                }
                #[inline(always)]
                fn mut_to_const_ptrs(ptr: Self::MutPtrs) -> Self::ConstPtrs {
                    ptr.cast_const()
                }
            }

            impl<'a> From<&'a $Ty> for ViewRef<'a, $Ty> {
                #[inline(always)]
                fn from(r: &'a $Ty) -> Self { Self::new(r) }
            }

            impl<'a> From<&'a mut $Ty> for ViewMut<'a, $Ty> {
                #[inline(always)]
                fn from(r: &'a mut $Ty) -> Self { Self::new(r) }
            }

            impl HasColRef<$Ty, Idx<0>> for $Ty {
                #[inline(always)]
                unsafe fn get_ref_ptrs(ptr: Self::ConstPtrs) -> Self::ConstPtrs { ptr }
            }

            impl HasColMut<$Ty, Idx<0>> for $Ty {
                #[inline(always)]
                unsafe fn get_mut_ptrs(ptr: Self::MutPtrs) -> Self::MutPtrs { ptr }
            }

            impl<From: HasColRef<$Ty, I>, I> ExtractRef<From, I> for $Ty {
                #[inline(always)]
                unsafe fn extract_ref_ptrs(ptrs: From::ConstPtrs) -> Self::ConstPtrs {
                    unsafe { From::get_ref_ptrs(ptrs) }
                }
            }

            impl<From: HasColMut<$Ty, I>, I> ExtractMut<From, I> for $Ty {
                #[inline(always)]
                unsafe fn extract_mut_ptrs(ptrs: From::MutPtrs) -> Self::MutPtrs {
                    unsafe { From::get_mut_ptrs(ptrs) }
                }
            }
        )*
    };
}

impl_dod_col!(
    TestSlotMap(SlotMap<Key, ()>),
    TestSecondaryMap(SecondaryMap<Key, f32>),
    TestSparseSecondaryMap(SparseSecondaryMap<Key, f32>),
    TestVec(Vec<Key>),
    TestSmallVec(SmallVec<[Key; 4]>),
    TestHashMap(HashMap<Key, f32>),
    TestHashSet(HashSet<Key>),
    TestFxHashMap(FxHashMap<Key, f32>),
    TestFxHashSet(FxHashSet<Key>),
);

#[cfg(test)]
mod tests {
    use super::*;

    fn spawn_entity(
        target: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap, TestFxHashMap)>,
        val: f32,
    ) -> Key {
        let (slots, vec, sec, fx) = target.unpack();
        let k = slots.insert(());
        vec.push(k);
        sec.insert(k, val);
        fx.insert(k, val * 2.0);
        k
    }

    fn read_single(deps: ViewRef<'_, TestSecondaryMap>, k: Key) -> f32 {
        let sec = deps.unpack();
        sec[k]
    }

    fn update_reversed(target: ViewMut<'_, (TestFxHashMap, TestSecondaryMap)>, k: Key) {
        let (fx, sec) = target.unpack();
        if let Some(v) = fx.get_mut(&k) {
            *v += sec[k];
        }
    }

    #[test]
    fn test_view_and_narrow() {
        let mut slots = TestSlotMap(SlotMap::with_key());
        let mut sec = TestSecondaryMap(SecondaryMap::new());
        let mut sparse = TestSparseSecondaryMap(SparseSecondaryMap::new());
        let mut vec = TestVec(Vec::new());
        let mut small = TestSmallVec(SmallVec::new());
        let mut hash = TestHashMap(HashMap::new());
        let mut hset = TestHashSet(HashSet::new());
        let mut fx = TestFxHashMap(FxHashMap::default());
        let mut fxset = TestFxHashSet(FxHashSet::default());

        // 9個まとめた大きな ViewMut を構築
        let mut big_mut = ViewMut::from((
            &mut slots,
            &mut sec,
            &mut sparse,
            &mut vec,
            &mut small,
            &mut hash,
            &mut hset,
            &mut fx,
            &mut fxset,
        ));

        // narrow() + reborrow() 感覚で順番違いのサブセットを渡す
        let k1 = spawn_entity(big_mut.narrow(), 10.0);
        let k2 = spawn_entity(big_mut.narrow(), 20.0);

        // 逆順の narrow()
        update_reversed(big_mut.narrow(), k1);

        // narrow_ref() で単体（タプルなし）の読み取りビューとして渡す
        assert_eq!(read_single(big_mut.narrow_ref(), k1), 10.0);
        assert_eq!(read_single(big_mut.narrow_ref(), k2), 20.0);

        // () 空タプルへの narrow
        let _: ViewMut<'_, ()> = big_mut.narrow();

        // unpack して最終値確認
        let (_, _, _, vec_ref, _, _, _, fx_ref, _) = big_mut.unpack();
        assert_eq!(vec_ref.len(), 2);
        assert_eq!(fx_ref[&k1], 30.0); // 10*2 + 10 = 30
    }

    /* 
    // `cargo test`（ビルド時）にコンパイルエラーになれば成功
    #[test]
    fn test_duplicate_narrow_must_fail() {
        let mut vec = TestVec(Vec::new());
        let mut sec = TestSecondaryMap(SecondaryMap::new());
        let mut view = ViewMut::from((&mut vec, &mut sec));
        let _: ViewMut<'_, (TestVec, TestVec)> = view.narrow();
    }
    */
}
