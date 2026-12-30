use crate::{
    __private::{
        Mut, MutTarget, PathAccessNode, PhantomData, Ref, RefTarget, View, ViewMut, ViewPair,
        ViewRef, ViewTarget,
    },
    mixed_view::assert_no_path_access_conflicts,
};

pub struct TagMut<T>(PhantomData<T>);
pub struct TagRef<T>(PhantomData<T>);
pub struct TagView<T>(PhantomData<T>);

#[doc(hidden)]
pub trait SplitAccessSpec {
    const ENTRIES: &'static [PathAccessNode];
}

#[doc(hidden)]
pub struct AssertSplitValid<Spec: ?Sized>(PhantomData<Spec>);

impl<Spec: SplitAccessSpec + ?Sized> AssertSplitValid<Spec> {
    pub const OK: () = assert_no_path_access_conflicts(Spec::ENTRIES);
}

/// 親ビュー（`ViewTarget`）を分割して `Self` として受け取れることを表す統一トレイト。
pub trait ViewSplitOutput<'a, From: ViewTarget, Indices>: Sized {
    type Spec: SplitAccessSpec;

    /// # Safety
    /// `AssertSplitValid::<Self::Spec>::OK` が評価済みであり、`ptrs` が `'a` の間有効であること。
    unsafe fn split_output(ptrs: From::Ptrs) -> Self;
}

/// 親ビュー（`ViewTarget`）からサブビュー群を切り出して実行できる関数・クロージャの統一トレイト。
pub trait ViewTask<From: ViewTarget, Marker, Indices, Out> {
    type Spec: SplitAccessSpec;

    /// # Safety
    /// `AssertSplitValid::<Self::Spec>::OK` が評価済みであり、`ptrs` が有効であること。
    unsafe fn execute_view(&mut self, ptrs: From::Ptrs) -> Out;
}

// ============================================================================
// ## with_mut / with_ref は寿命 'a 1つだけ
//
// ViewMut<'a, T>、ViewRef<'a, T>、View<'a, T> はすべて 'a に対して共変 （PhantomData<&'a T> / PhantomData<&'a mut T> の 'a 部分）。
//
// そのため、'long なビューと 'short なビューを with_mut で合体させると、
// コンパイラが自動的にサブタイピングで長い方を 'short に縮め、 共通の 'a = 'short として結合してくれる。
// ============================================================================

// ============================================================================
// ViewRef のメソッド (From = Ref<T>)
//
// ## ViewRef で AssertSplitValid を呼ぶ意味
//
// 誤って view_ref.split_view::<(ViewMut<Pos>, ViewRef<Vel>), _>() を呼ぼうとしても、
// そもそも Ref<T> には HasViewMutCol が実装されていないためトレイト境界で弾かれる。
//
// ViewRef 同士の分割では Spec::ENTRIES 内の bool がすべて false になるため AssertSplitValid は衝突しない。
// ============================================================================

impl<'a, T: RefTarget> ViewRef<'a, T> {
    #[inline(always)]
    #[must_use]
    pub fn split_view<Out, Indices>(self) -> Out
    where
        Out: ViewSplitOutput<'a, Ref<T>, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(self.ptrs) }
    }

    #[inline(always)]
    pub fn run<F, Marker, Indices, Out>(self, mut f: F) -> Out
    where
        F: ViewTask<Ref<T>, Marker, Indices, Out>,
    {
        let () = AssertSplitValid::<F::Spec>::OK;
        unsafe { f.execute_view(self.ptrs) }
    }

    #[inline(always)]
    pub fn with_ref<R2: RefTarget>(
        self,
        other: ViewRef<'a, R2>,
    ) -> View<'a, ViewPair<Ref<T>, Ref<R2>>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }

    // other.ptrs 自体は Copy なので Clippy は参照渡しで十分と判定するが、
    // 実際には意図的に other を値でムーブして排他所有権を新しい View<'a, ...> に移す ことで、
    // 元の寿命 'a を維持しつつ other の二重使用を防いでいる。
    // 参照渡しに変えるとサウンドネスと API の使い勝手（一時値チェーン）の両方が崩れてしまうため警告を抑止する。
    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_mut<M: MutTarget>(
        self,
        other: ViewMut<'a, M>,
    ) -> View<'a, ViewPair<Ref<T>, Mut<M>>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }

    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_view<V: ViewTarget>(self, other: View<'a, V>) -> View<'a, ViewPair<Ref<T>, V>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }
}

// ============================================================================
// ViewMut のメソッド (From = Mut<T>)
// ============================================================================

impl<'a, T: MutTarget> ViewMut<'a, T> {
    #[inline(always)]
    #[must_use]
    pub fn split_view<'b, Out, Indices>(&'b mut self) -> Out
    // split_view(&'b mut self) は元の ViewMut を消費せず一時的に貸し出すため、
    // 返り値 Out に含まれるサブビュー群のライフタイムは &'b mut self の短い借用期間 'b に厳密に縛られる必要がある。
    where
        Out: ViewSplitOutput<'b, Mut<T>, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(self.ptrs) }
    }

    #[inline(always)]
    pub fn run<F, Marker, Indices, Out>(&mut self, mut f: F) -> Out
    where
        F: ViewTask<Mut<T>, Marker, Indices, Out>,
    {
        let () = AssertSplitValid::<F::Spec>::OK;
        unsafe { f.execute_view(self.ptrs) }
    }

    #[inline(always)]
    #[must_use]
    pub fn into_split_view<Out, Indices>(self) -> Out
    // into_split_view(self) は self の所有権ごと消費するため、
    // 元の長いライフタイム 'a をそのまま ViewSplitOutput<'a, Mut<T>, Indices> に渡して返すことができる。
    where
        Out: ViewSplitOutput<'a, Mut<T>, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(self.ptrs) }
    }

    #[inline(always)]
    pub fn with_ref<R: RefTarget>(
        self,
        other: ViewRef<'a, R>,
    ) -> View<'a, ViewPair<Mut<T>, Ref<R>>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }

    // other.ptrs 自体は Copy なので Clippy は参照渡しで十分と判定するが、
    // 実際には意図的に other を値でムーブして排他所有権を新しい View<'a, ...> に移すことで、
    // 元の寿命 'a を維持しつつ other の二重使用を防いでいる。
    // 参照渡しに変えるとサウンドネスと API の使い勝手（一時値チェーン）の両方が崩れてしまうため警告を抑止する。
    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_mut<M2: MutTarget>(
        self,
        other: ViewMut<'a, M2>,
    ) -> View<'a, ViewPair<Mut<T>, Mut<M2>>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }

    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_view<V: ViewTarget>(self, other: View<'a, V>) -> View<'a, ViewPair<Mut<T>, V>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }
}
