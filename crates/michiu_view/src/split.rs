use crate::{
    __private::{
        Mut, MutTarget, PathAccessNode, PhantomData, Ref, RefTarget, View, ViewMut, ViewPair,
        ViewRef, ViewTarget,
    },
    mixed_view::assert_no_path_access_conflicts,
};

// ============================================================================
// 分割・実行（ViewMut / ViewRef / View / ViewGroupExt 共通）
//
// `ViewMut` は `Mut<T>`、`ViewRef` は `Ref<T>`、`View` は `T`（任意の `ViewTarget`）として
// すべて同じ `ViewSplitOutput` / `ViewTask` と `AssertSplitValid` に合流する。
// ============================================================================

/// 分割先または `run` 引数が `ViewMut<'_, T>` であることを示す型レベルタグ。
///
/// `SplitAccessSpec` 自体では `T` を使用しないが、`ViewTask` 等のトレイト実装において
/// 型パラメータ `T` をトレイト引数リストへ登場させる（未使用型パラメータエラー回避）ために保持している。
pub struct TagMut<T>(PhantomData<T>);

/// 分割先または `run` 引数が `ViewRef<'_, T>` であることを示す型レベルタグ。
pub struct TagRef<T>(PhantomData<T>);

/// 分割先または `run` 引数が `View<'_, T>`（`Mut`/`Ref` 混在可）であることを示す型レベルタグ。
pub struct TagView<T>(PhantomData<T>);

/// 分割・実行時のアクセス仕様（`PathAccessNode` の定数配列）を提供する申請書トレイト。
#[doc(hidden)]
pub trait SplitAccessSpec {
    const ENTRIES: &'static [PathAccessNode];
}

/// 分割・実行時のコンパイル時競合チェック（`Mut` 同士・`Mut` と `Ref` の衝突検証）の起動装置。
#[doc(hidden)]
pub struct AssertSplitValid<Spec: ?Sized>(PhantomData<Spec>);

impl<Spec: SplitAccessSpec + ?Sized> AssertSplitValid<Spec> {
    pub const OK: () = assert_no_path_access_conflicts(Spec::ENTRIES);
}

/// 親ビュー（`From: ViewTarget`）を分割して `Self` として受け取れることを表す統一トレイト。
///
/// 1要素出力時はタプルではなく素の `ViewMut` / `ViewRef` / `View` に実装され、
/// 2要素以上では `(ViewMut<...>, ViewRef<...>, ...)` のようなタプルに実装される（`generated/view_splits_*.rs`）。
pub trait ViewSplitOutput<'a, From: ViewTarget, Indices>: Sized {
    /// コンパイル時競合チェックに使うアクセス仕様型。
    type Spec: SplitAccessSpec;

    /// # Safety
    /// `AssertSplitValid::<Self::Spec>::OK` が評価済みであり、`ptrs` が `'a` の間有効であること。
    unsafe fn split_output(ptrs: From::Ptrs) -> Self;
}

/// 親ビュー（`From: ViewTarget`）からサブビュー群を切り出して実行できる関数・クロージャの統一トレイト。
///
/// 実装側は `F: for<'a> FnMut(...) -> Out`（HRTB）を要求するため、
/// 受け取ったビューをクロージャの外へ持ち逃げることはコンパイル時に防がれる。
pub trait ViewTask<From: ViewTarget, Marker, Indices, Out> {
    /// コンパイル時競合チェックに使うアクセス仕様型。
    type Spec: SplitAccessSpec;

    /// 親ポインタ群から引数となるサブビュー群を切り出し、`self` を実行する。
    ///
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
    /// 親 [`ViewRef`] から複数のサブ [`ViewRef`] へ分割して取り出す（元の寿命 `'a` を維持）。
    ///
    /// 読み取り専用のため同じカラムを複数回取り出してもコンパイルが通る。
    /// 一方、誤って `ViewMut` として抜こうとした場合は `Ref<T>` が `HasViewMutCol` を持たないため型エラーになる。
    #[inline(always)]
    #[must_use]
    pub fn split_view<Out, Indices>(self) -> Out
    where
        Out: ViewSplitOutput<'a, Ref<T>, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(self.ptrs) }
    }

    /// 親 [`ViewRef`] からサブ [`ViewRef`] 群を切り出し、クロージャまたは関数 `f` を実行する。
    ///
    /// `ViewMut::run` と同じ呼び出し形式で読み取り専用処理を書けるため、元ビューの可変/不変の切り替えが容易になる。
    #[inline(always)]
    pub fn run<F, Marker, Indices, Out>(self, mut f: F) -> Out
    where
        F: ViewTask<Ref<T>, Marker, Indices, Out>,
    {
        let () = AssertSplitValid::<F::Spec>::OK;
        unsafe { f.execute_view(self.ptrs) }
    }

    /// この `ViewRef` と別の `ViewRef` を結合した `View<'a, ViewPair<Ref<T>, Ref<R2>>>` を返す。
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
    /// この `ViewRef` と `other`（[`ViewMut`]）を合成し、`View<'a, ViewPair<Ref<T>, Mut<M>>>` を返す。
    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_mut<M: MutTarget>(
        self,
        other: ViewMut<'a, M>,
    ) -> View<'a, ViewPair<Ref<T>, Mut<M>>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }

    /// この `ViewRef` と別の [`View`] を消費して合成し、`View<'a, ViewPair<Ref<T>, V>>` を返す。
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
    /// 親 [`ViewMut`] を消費せず、一時借用（`'b`）として複数の `ViewMut` / `ViewRef` / `View` 群へ分割する。
    ///
    /// 戻り値が生きている `'b` の期間中は元の `ViewMut` が借用ロックされ、使い終わると再び利用可能になる。
    /// 可変が絡む要素の重複がある場合は [`AssertSplitValid`] によりコンパイルエラーになる。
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

    /// 親 [`ViewMut`] からサブビュー群を切り出し、クロージャまたは関数 `f` を実行する。
    #[inline(always)]
    pub fn run<F, Marker, Indices, Out>(&mut self, mut f: F) -> Out
    where
        F: ViewTask<Mut<T>, Marker, Indices, Out>,
    {
        let () = AssertSplitValid::<F::Spec>::OK;
        unsafe { f.execute_view(self.ptrs) }
    }

    /// 親 [`ViewMut`] を消費して、元の長いライフタイム `'a` を維持したまま複数のサブビュー群へ分割する。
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

    /// この `ViewMut` を消費して別の `ViewRef` と合成し、`View<'a, ViewPair<Mut<T>, Ref<R>>>` を返す。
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
    /// この `ViewMut` と `other`（[`ViewMut`]）の両方を消費して合成し、`View<'a, ViewPair<Mut<T>, Mut<M2>>>` を返す。
    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_mut<M2: MutTarget>(
        self,
        other: ViewMut<'a, M2>,
    ) -> View<'a, ViewPair<Mut<T>, Mut<M2>>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }

    /// この `ViewMut` と別の [`View`] を消費して合成し、`View<'a, ViewPair<Mut<T>, V>>` を返す。
    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_view<V: ViewTarget>(self, other: View<'a, V>) -> View<'a, ViewPair<Mut<T>, V>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }
}
