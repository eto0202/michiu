use crate::__private::{MutTarget, RefTarget, ViewMut, ViewRef};
use core::ops::ControlFlow;

/// `ViewRef` 内の各要素に対して読み取り処理を順番に適用する
pub trait ViewRefVisitor<T: ?Sized> {
    fn visit(&mut self, item: &T);
}

/// `ViewMut` 内の各要素に対して可変処理を順番に適用する
pub trait ViewMutVisitor<T: ?Sized> {
    fn visit_mut(&mut self, item: &mut T);
}

/// `ViewRef` 内の各要素に対して早期中断（`ControlFlow::Break`）ありの読み取り処理を適用する
pub trait TryViewRefVisitor<T: ?Sized, B = ()> {
    fn try_visit(&mut self, item: &T) -> ControlFlow<B>;
}

/// `ViewMut` 内の各要素に対して早期中断（`ControlFlow::Break`）ありの可変処理を適用する
pub trait TryViewMutVisitor<T: ?Sized, B = ()> {
    fn try_visit_mut(&mut self, item: &mut T) -> ControlFlow<B>;
}

// ============================================================================
// 内部ポインタ走査トレイト
// Orphan Rule / Coherence を回避するためポインタ側に実装
// ============================================================================

#[doc(hidden)]
pub trait VisitRefPtrs<V: ?Sized> {
    /// # Safety
    /// ポインタ群が有効であり、読み取り借用ルールを満たしていること。
    unsafe fn visit_ref_ptrs(ptrs: Self, visitor: &mut V);
}

#[doc(hidden)]
pub trait TryVisitRefPtrs<V: ?Sized, B> {
    /// # Safety
    /// ポインタ群が有効であり、読み取り借用ルールを満たしていること。
    unsafe fn try_visit_ref_ptrs(ptrs: Self, visitor: &mut V) -> ControlFlow<B>;
}

#[doc(hidden)]
pub trait VisitMutPtrs<V: ?Sized> {
    /// # Safety
    /// ポインタ群が有効であり、互いに重複しない可変借用ルールを満たしていること。
    unsafe fn visit_mut_ptrs(ptrs: Self, visitor: &mut V);
}

#[doc(hidden)]
pub trait TryVisitMutPtrs<V: ?Sized, B> {
    /// # Safety
    /// ポインタ群が有効であり、互いに重複しない可変借用ルールを満たしていること。
    unsafe fn try_visit_mut_ptrs(ptrs: Self, visitor: &mut V) -> ControlFlow<B>;
}

// 単体ポインタ (*const T / *mut T)
impl<T, V> VisitRefPtrs<V> for *const T
where
    V: ViewRefVisitor<T> + ?Sized,
{
    #[inline(always)]
    unsafe fn visit_ref_ptrs(ptr: Self, visitor: &mut V) {
        visitor.visit(unsafe { &*ptr });
    }
}

impl<T, V, B> TryVisitRefPtrs<V, B> for *const T
where
    V: TryViewRefVisitor<T, B> + ?Sized,
{
    #[inline(always)]
    unsafe fn try_visit_ref_ptrs(ptr: Self, visitor: &mut V) -> ControlFlow<B> {
        visitor.try_visit(unsafe { &*ptr })
    }
}

impl<T, V> VisitMutPtrs<V> for *mut T
where
    V: ViewMutVisitor<T> + ?Sized,
{
    #[inline(always)]
    unsafe fn visit_mut_ptrs(ptr: Self, visitor: &mut V) {
        visitor.visit_mut(unsafe { &mut *ptr });
    }
}

impl<T, V, B> TryVisitMutPtrs<V, B> for *mut T
where
    V: TryViewMutVisitor<T, B> + ?Sized,
{
    #[inline(always)]
    unsafe fn try_visit_mut_ptrs(ptr: Self, visitor: &mut V) -> ControlFlow<B> {
        visitor.try_visit_mut(unsafe { &mut *ptr })
    }
}

// 空タプル ()
impl<V: ?Sized> VisitRefPtrs<V> for () {
    #[inline(always)]
    unsafe fn visit_ref_ptrs((): Self, _: &mut V) {}
}

impl<V: ?Sized, B> TryVisitRefPtrs<V, B> for () {
    #[inline(always)]
    unsafe fn try_visit_ref_ptrs((): Self, _: &mut V) -> ControlFlow<B> {
        ControlFlow::Continue(())
    }
}

impl<V: ?Sized> VisitMutPtrs<V> for () {
    #[inline(always)]
    unsafe fn visit_mut_ptrs((): Self, _: &mut V) {}
}

impl<V: ?Sized, B> TryVisitMutPtrs<V, B> for () {
    #[inline(always)]
    unsafe fn try_visit_mut_ptrs((): Self, _: &mut V) -> ControlFlow<B> {
        ControlFlow::Continue(())
    }
}

// タプル向け
// 既存の for_each_tuple_tiered! を再利用）
macro_rules! impl_visit_tuple {
    ($(($T:ident : $idx:tt)),+ $(,)?) => {
        impl<$($T: VisitRefPtrs<V>),+, V: ?Sized> VisitRefPtrs<V> for ($($T,)+) {
            #[inline(always)]
            unsafe fn visit_ref_ptrs(ptrs: Self, visitor: &mut V) {
                $(unsafe { $T::visit_ref_ptrs(ptrs.$idx, visitor) };)+
            }
        }

        impl<$($T: TryVisitRefPtrs<V, B>),+, V: ?Sized, B> TryVisitRefPtrs<V, B> for ($($T,)+) {
            #[inline(always)]
            unsafe fn try_visit_ref_ptrs(ptrs: Self, visitor: &mut V) -> ControlFlow<B> {
                $(
                    if let ControlFlow::Break(b) = unsafe { $T::try_visit_ref_ptrs(ptrs.$idx, visitor) } {
                        return ControlFlow::Break(b);
                    }
                )+
                ControlFlow::Continue(())
            }
        }

        impl<$($T: VisitMutPtrs<V>),+, V: ?Sized> VisitMutPtrs<V> for ($($T,)+) {
            #[inline(always)]
            unsafe fn visit_mut_ptrs(ptrs: Self, visitor: &mut V) {
                $(unsafe { $T::visit_mut_ptrs(ptrs.$idx, visitor) };)+
            }
        }

        impl<$($T: TryVisitMutPtrs<V, B>),+, V: ?Sized, B> TryVisitMutPtrs<V, B> for ($($T,)+) {
            #[inline(always)]
            unsafe fn try_visit_mut_ptrs(ptrs: Self, visitor: &mut V) -> ControlFlow<B> {
                $(
                    if let ControlFlow::Break(b) = unsafe { $T::try_visit_mut_ptrs(ptrs.$idx, visitor) } {
                        return ControlFlow::Break(b);
                    }
                )+
                ControlFlow::Continue(())
            }
        }
    };
}

#[rustfmt::skip]
for_each_tuple_tiered!(
    impl_visit_tuple, [];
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
// ViewRef / ViewMut のメソッド
// ============================================================================

impl<T: RefTarget> ViewRef<'_, T> {
    /// View 内のすべての要素に対して `visitor.visit(elem)` を順番に適用する。
    #[inline(always)]
    pub fn visit<V>(&self, visitor: &mut V)
    where
        T::ConstPtrs: VisitRefPtrs<V>,
        V: ?Sized,
    {
        unsafe { T::ConstPtrs::visit_ref_ptrs(self.ptrs, visitor) }
    }

    /// View 内の各要素に対して `visitor.try_visit(elem)` を順番に適用し、`Break` で即座に中断する。
    #[inline(always)]
    pub fn try_visit<V, B>(&self, visitor: &mut V) -> ControlFlow<B>
    where
        T::ConstPtrs: TryVisitRefPtrs<V, B>,
        V: ?Sized,
    {
        unsafe { T::ConstPtrs::try_visit_ref_ptrs(self.ptrs, visitor) }
    }
}

impl<T: MutTarget> ViewMut<'_, T> {
    /// View 内のすべての要素に対して読み取り専用の `visitor.visit(elem)` を順番に適用する。
    #[inline(always)]
    pub fn visit<V>(&self, visitor: &mut V)
    where
        T::ConstPtrs: VisitRefPtrs<V>,
        V: ?Sized,
    {
        unsafe { T::ConstPtrs::visit_ref_ptrs(T::mut_to_const_ptrs(self.ptrs), visitor) }
    }

    /// View 内の各要素に対して読み取り専用の `visitor.try_visit(elem)` を適用し、`Break` で中断する。
    #[inline(always)]
    pub fn try_visit<V, B>(&self, visitor: &mut V) -> ControlFlow<B>
    where
        T::ConstPtrs: TryVisitRefPtrs<V, B>,
        V: ?Sized,
    {
        unsafe { T::ConstPtrs::try_visit_ref_ptrs(T::mut_to_const_ptrs(self.ptrs), visitor) }
    }

    /// View 内のすべての要素に対して可変の `visitor.visit_mut(elem)` を順番に適用する。
    #[inline(always)]
    pub fn visit_mut<V>(&mut self, visitor: &mut V)
    where
        T::MutPtrs: VisitMutPtrs<V>,
        V: ?Sized,
    {
        unsafe { T::MutPtrs::visit_mut_ptrs(self.ptrs, visitor) }
    }

    /// View 内の各要素に対して可変の `visitor.try_visit_mut(elem)` を適用し、`Break` で中断する。
    #[inline(always)]
    pub fn try_visit_mut<V, B>(&mut self, visitor: &mut V) -> ControlFlow<B>
    where
        T::MutPtrs: TryVisitMutPtrs<V, B>,
        V: ?Sized,
    {
        unsafe { T::MutPtrs::try_visit_mut_ptrs(self.ptrs, visitor) }
    }
}
