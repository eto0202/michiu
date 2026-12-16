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
