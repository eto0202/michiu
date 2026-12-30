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
//
// たとえば、`ViewRef<(Pos, Vel, Hp)>` の中身を全部まとめて処理（たとえば全カラムの長さを足す、全部表示するなど）したいとする。
//
// すべての単体の型 T に実装する (`impl<T> VisitRef for T`) と書くと、タプル `(P0, P1)` に実装する (`impl<P0, P1> VisitRef for (P0, P1)`) と衝突してコンパイルエラーになる。
//
// そのため、元の型 `T` ではなく `ConstPtrs (*const T)` 側に実装する。
//
// - 単体カラムの `ConstPtrs` = `*const T` (生ポインタ)
// - タプルの `ConstPtrs` = `(P0, P1)` (タプル)
// - 空の `ConstPtrs` = `()` (ユニット型)
//
// 生ポインタ `*const T` とタプル `(P0, P1)` はRustの型として被らない。
//
// - `impl<T, V> VisitRefPtrs<V> for *const T`: あらゆる単体カラムをこの1個だけで完結
// - `impl<V> VisitRefPtrs<V> for ()`: 空タプル用
// - `impl<P0, P1, V> VisitRefPtrs<V> for (P0, P1)`: タプル用 (visit_*.rs で事前生成)
//
// `VisitRefPtrs` は独自のトレイトのため、標準型である `*const T` やタプルに実装しても Orphan Ruleには引っかからない。
//
// `MutRefPair` (読み取り専用が混ざった `ViewMut`) との整合性:
//
// `with_ref` を使って、`ViewMut` の中に読み取り専用の型 `R` が混ざっていたとする (`MutRefPair<L, R>`)。
//
// - MutPtrs は (L::MutPtrs, *const R) になる。
// - 間違って `visit_mut` を呼ぶと、`*const R` には `VisitMutPtrs` が実装されていない (*mut T にしか実装していない) ため安全にコンパイルエラー
// - 読み取り専用の `visit` を呼ぶと、`mut_to_const_ptrs` で全て `*const` に揃えてから走査するので問題なし。
//
// `V: ?Sized` と `T: ?Sized`:
//
// `&mut dyn ViewRefVisitor<...>` のようなトレイトオブジェクトもそのまま `.visit(...)` に渡せる。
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

// `View<'_, (Mut<A>, Ref<B>)>` 用
// Mut と Ref が混ざった View で v.visit(...) を呼べるようにするため
//
// View<'_, (Mut<A>, Ref<B>)> の内部ポインタ Ptrs は (*mut A, *const B)
//
// - view.visit(&mut v)
//   - *mut A にも *const B にも VisitRefPtrs が実装されているため問題なし
// - view.visit_mut(&mut v)
//   - VisitMutPtrs は *mut T にしか実装されていないため、Ref<B>（*const B）が1つでも混ざっていると T::Ptrs: VisitMutPtrs<V> が満たされず、コンパイルエラー。

impl<T, V> VisitRefPtrs<V> for *mut T
where
    V: ViewRefVisitor<T> + ?Sized,
{
    #[inline(always)]
    unsafe fn visit_ref_ptrs(ptr: Self, visitor: &mut V) {
        visitor.visit(unsafe { &*ptr.cast_const() });
    }
}

impl<T, V, B> TryVisitRefPtrs<V, B> for *mut T
where
    V: TryViewRefVisitor<T, B> + ?Sized,
{
    #[inline(always)]
    unsafe fn try_visit_ref_ptrs(ptr: Self, visitor: &mut V) -> ControlFlow<B> {
        visitor.try_visit(unsafe { &*ptr.cast_const() })
    }
}

// ============================================================================
// ViewRef / ViewMut のメソッド
//
// 使い方イメージ:
//
// ```
// struct ClearAll;
//
// // Clear できる型なら何でもOKという感じで一括実装できる
// impl<T: Clearable> ViewMutVisitor<T> for ClearAll {
//     fn visit_mut(&mut self, item: &mut T) {
//         item.clear();
//     }
// }
//
// // どんな組み合わせの `ViewMut` でも全要素に適用される
// view_mut.visit_mut(&mut ClearAll);
// ```
//
// 最初の要素だけ見つかったらループを途中で打ち切りたいときは、`TryViewRefVisitor` / `TryViewMutVisitor` を使う。
//
// 標準ライブラリの `core::ops::ControlFlow` を使っているため、タプル展開側では `?` 演算子を使って自然に早期中断 (`ControlFlow::Break`) が書けるようになっている。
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
