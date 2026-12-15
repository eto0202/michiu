use crate::__private::{
    AssertUnique, FieldIdx, FieldIdxList, Idx, MutTarget, RefTarget, ViewMut, ViewRef,
};

// ============================================================================
// ViewRef / ViewMut への narrow メソッド実装
// ============================================================================
impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// 親 `ViewRef` から、必要な部分だけの `ViewRef` を切り出す（元の寿命 `'a` を維持）。
    #[inline(always)]
    #[must_use]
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
    #[must_use]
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
    #[must_use]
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
__for_each_tuple_tiered!(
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
