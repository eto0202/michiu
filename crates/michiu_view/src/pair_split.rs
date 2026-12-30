use crate::__private::{
    HasViewMutCol, HasViewRefCol, MutTarget, PhantomData, RefTarget, Sealed, ViewSplitOutput,
    ViewStep, ViewTarget, ViewTask,
};

// ============================================================================
// 旧バージョン
// - MutPair / MutRefPair / RefMutPair / RefPair の4種類のペア型が必要だった
// - インデックスの衝突を避けるために、PairLeft(2n) / PairRight(2n+1) という全単射ビット演算風の数値エンコードを行っていた。
//
// 新バージョン
// - ViewPair<L, R> の1種類
// - L と R を ViewTarget で抽象化したため、Mut / Ref / 複合 View / ViewPair のどの組み合わせでも1つの型で受けられる。
// - 位置の衝突回避も、数値計算をやめて mixed_view.rs の ViewStep<0, I>（左の枝） / ViewStep<1, I>（右の枝） をそのまま被せるだけになった。
//
// 2要素タプル (L, R) も ViewTarget なのにわざわざ ViewPair<L, R> という別型を作る理由。
// ViewPair は with_* チェーンや ViewGroupExt が内部で生成する専用の二分木ノードであり、
// ユーザーが直接 View<(A, B)> のように書いたタプルと区別しやすくするため。
// ============================================================================
//
// ここ
//
// ```
// impl<L, R, Col, I> HasViewMutCol<Col, ViewStep<0, I>> for ViewPair<L, R>
// where
//     L: HasViewMutCol<Col, I>,
//     R: ViewTarget,
//     Col: MutTarget,
// ```
//
// v1.with_mut(v2).with_ref(v3) と繋ぐと、型は ViewPair<ViewPair<Mut<A>, Mut<B>>, Ref<C>> の二分木になる。
//
// ここから A を抜く場合
//
// - 外側の ViewPair の左側 (ViewStep<0, ...>) を選び
// - 内側の ViewPair の左側 (ViewStep<0, ...>) を選び
// - Mut<A> の中の Idx<...> を見つける
// - 自動的に ViewStep<0, ViewStep<0, Idx<...>>> を推論
//
// Ref 側からの可変抽出は不可能。
// HasViewMutCol の実装は L: HasViewMutCol<Col, I> / R: HasViewMutCol<Col, I> を要求する。
// Ref<C> は HasViewMutCol を実装していないため、with_ref(v3) で右側に繋いだ C を Mut として抜こうとしても、
// そもそもこの impl にマッチせずコンパイルエラー。
//
// ViewPair<L, R>(PhantomData<(L, R)>) と書かれていれば、
// 中身が Mut<A> や Ref<B> であれば Rust が L と R の Send / Sync 条件を合成してくれる。
//
//
// ============================================================================

/// 2つの `ViewTarget` を結合する統一ペアノード型（`with_*` チェーンおよび `ViewGroupExt` 用）。
///
/// 素の2要素タプル `(L, R)` ではなく専用型として切り出すことで、ユーザー定義のタプル型と
/// 意味的・エラー表示上で明確に分離し、余計な `Deref` / `From` 等が生えるのを防いでいる。
///
/// - 左の枝 `L` は [`ViewStep<0, Tail>`]、右の枝 `R` は [`ViewStep<1, Tail>`] に解決されるため、
///   3個以上の連結で左結合の二分木 `ViewPair<ViewPair<A, B>, C>` になっても位置パスが衝突しない。
/// - `HasViewMutCol` は `L` / `R` が `HasViewMutCol` を実装するときのみ実装されるため、
///   `Ref<T>` 側から可変ビューを抜くことは型レベルで禁止される。
/// - `PhantomData<(L, R)>` により、`L` と `R` の `Send` / `Sync` 条件がそのまま自動合成される。
#[doc(hidden)]
pub struct ViewPair<L, R>(PhantomData<(L, R)>);

impl<L, R> Sealed for ViewPair<L, R> {}

unsafe impl<L: ViewTarget, R: ViewTarget> ViewTarget for ViewPair<L, R> {
    type Ptrs = (L::Ptrs, R::Ptrs);
    type Refs<'a>
        = (L::Refs<'a>, R::Refs<'a>)
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::Ptrs) -> Self::Refs<'a> {
        unsafe { (L::ptrs_to_refs(ptrs.0), R::ptrs_to_refs(ptrs.1)) }
    }

    #[inline(always)]
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::Ptrs {
        (L::refs_to_ptrs(refs.0), R::refs_to_ptrs(refs.1))
    }
}

impl<L, R, Col, I> HasViewRefCol<Col, ViewStep<0, I>> for ViewPair<L, R>
where
    L: HasViewRefCol<Col, I>,
    R: ViewTarget,
    Col: RefTarget,
{
    #[inline(always)]
    unsafe fn get_view_ref_ptrs(ptrs: Self::Ptrs) -> Col::ConstPtrs {
        unsafe { L::get_view_ref_ptrs(ptrs.0) }
    }
}

impl<L, R, Col, I> HasViewRefCol<Col, ViewStep<1, I>> for ViewPair<L, R>
where
    L: ViewTarget,
    R: HasViewRefCol<Col, I>,
    Col: RefTarget,
{
    #[inline(always)]
    unsafe fn get_view_ref_ptrs(ptrs: Self::Ptrs) -> Col::ConstPtrs {
        unsafe { R::get_view_ref_ptrs(ptrs.1) }
    }
}

impl<L, R, Col, I> HasViewMutCol<Col, ViewStep<0, I>> for ViewPair<L, R>
where
    L: HasViewMutCol<Col, I>,
    R: ViewTarget,
    Col: MutTarget,
{
    #[inline(always)]
    unsafe fn get_view_mut_ptrs(ptrs: Self::Ptrs) -> Col::MutPtrs {
        unsafe { L::get_view_mut_ptrs(ptrs.0) }
    }
}

impl<L, R, Col, I> HasViewMutCol<Col, ViewStep<1, I>> for ViewPair<L, R>
where
    L: ViewTarget,
    R: HasViewMutCol<Col, I>,
    Col: MutTarget,
{
    #[inline(always)]
    unsafe fn get_view_mut_ptrs(ptrs: Self::Ptrs) -> Col::MutPtrs {
        unsafe { R::get_view_mut_ptrs(ptrs.1) }
    }
}

/// 複数の [`ViewMut`](crate::ViewMut) / [`ViewRef`](crate::ViewRef) / [`View`](crate::mixed_view::View) タプル
/// （2〜6個・順不同、`args-2`/`args-4`/`args-6` feature 依存）に対する統合 `.split_view()` / `.run()` トレイト。
///
/// 異なる Store や場所から取得した複数ビューを消費せずに束ねて再配分できる。
/// タプル内では可変性・所有権維持のため以下のように渡す：
/// - `ViewMut` / `View`: `&mut view_mut` / `&mut view`（借用ロックし、終了後も再利用可能）
/// - `ViewRef`: `view_ref`（`Copy` のため値渡し）
///
/// 内部では左結合の [`ViewPair`] 木へ畳み込まれ、[`AssertSplitValid`](crate::split::AssertSplitValid) による
/// コンパイル時競合チェックを通過した上で切り出される。
///
/// # Examples
///
/// ```ignore
/// (&mut view_mut_1, view_ref_2, &mut view_3).run(
///     |mut p: ViewMut<Positions>, c: ViewRef<Config>, h: ViewMut<Healths>| {
///         // 処理
///     },
/// );
///
/// let (p, c): (ViewMut<Positions>, ViewRef<Config>) = (&mut view_mut_1, view_ref_2).split_view();
/// ```
pub trait ViewGroupExt<'out, Src: ViewTarget> {
    /// タプルで束ねた複数ビューを、別の `ViewMut` / `ViewRef` / `View` 群へ安全に分割・再配分する。
    #[must_use]
    fn split_view<Out, Indices>(self) -> Out
    where
        Out: ViewSplitOutput<'out, Src, Indices>;

    /// タプルで束ねた複数ビューからサブビュー群を切り出し、クロージャまたは関数 `f` を実行する。
    fn run<F, Marker, Indices, Out>(self, f: F) -> Out
    where
        F: ViewTask<Src, Marker, Indices, Out>;
}
