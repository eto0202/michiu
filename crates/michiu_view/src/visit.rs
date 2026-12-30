use crate::__private::{MutTarget, RefTarget, ViewMut, ViewRef};
use core::ops::ControlFlow;

/// [`ViewRef`]・[`ViewMut`]・[`View`](crate::mixed_view::View) 内の各要素に対して
/// 読み取り処理を順番に適用するためのビジタートレイト。
pub trait ViewRefVisitor<T: ?Sized> {
    fn visit(&mut self, item: &T);
}

/// [`ViewMut`]・[`View`](crate::mixed_view::View)（全要素が `Mut` のときのみ）内の各要素に対して
/// 可変処理を順番に適用するためのビジタートレイト。
pub trait ViewMutVisitor<T: ?Sized> {
    fn visit_mut(&mut self, item: &mut T);
}

/// [`ViewRef`]・[`ViewMut`]・[`View`](crate::mixed_view::View) 内の各要素に対して
/// 早期中断（[`ControlFlow::Break`]）ありの読み取り処理を適用するビジタートレイト。
pub trait TryViewRefVisitor<T: ?Sized, B = ()> {
    fn try_visit(&mut self, item: &T) -> ControlFlow<B>;
}

/// [`ViewMut`]・[`View`](crate::mixed_view::View)（全要素が `Mut` のときのみ）内の各要素に対して
/// 早期中断（[`ControlFlow::Break`]）ありの可変処理を適用するビジタートレイト。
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
// そのため、元の型 `T` ではなく `ConstPtrs` / `MutPtrs` / `Ptrs`（生ポインタとタプル）側に実装する。
//
// - 単体カラムのポインタ = `*const T` または `*mut T` (生ポインタ)
// - タプルのポインタ = `(P0, P1)` (タプル。ネストや `ViewPair` も再帰で潜る)
// - 空のポインタ = `()` (ユニット型)
//
// 生ポインタとタプル `(P0, P1)` と `()` は Rust の型として衝突しない。
//
// - `impl<T, V> VisitRefPtrs<V> for *const T` / `*mut T`: あらゆる単体カラムを完結
// - `impl<V> VisitRefPtrs<V> for ()`: 空タプル用
// - `impl<P0, P1, V> VisitRefPtrs<V> for (P0, P1)`: タプル用 (`generated/visit_*.rs` で事前生成)
//
// `VisitRefPtrs` はクレート独自トレイトのため、標準型である `*const T` / `*mut T` やタプルに実装しても Orphan Rule には引っかからない。
//
// 混在 `View<'_, (Mut<A>, Ref<B>)>`（および `ViewPair`）との整合性:
// - `Ptrs` は `(*mut A, *const B)` になる。
// - 読み取り専用の `visit` を呼ぶと、`*mut A` にも `VisitRefPtrs` が実装されている（`.cast_const()` で参照化）ため、
//   `Mut` と `Ref` が混ざっていても問題なく全要素を読み取り走査できる。
// - 間違って `visit_mut` を呼ぶと、`*const B` には `VisitMutPtrs` が実装されていないため安全にコンパイルエラーになる。
//
// `V: ?Sized` と `T: ?Sized`:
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
// トレイト解決コストを省くため `if let ControlFlow::Break(b) = ... { return ControlFlow::Break(b); }` により明示的に早期中断を展開している。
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
