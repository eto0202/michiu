use crate::__private::{
    HasViewMutCol, HasViewRefCol, MutTarget, PhantomData, RefTarget, Sealed, ViewSplitOutput,
    ViewStep, ViewTarget, ViewTask,
};

/// 2つの `ViewTarget` を結合する唯一のペア型。
///
/// `L` が `ViewStep<0, Tail>`、`R` が `ViewStep<1, Tail>` になるため、
/// 何段ネストしても位置パスが衝突せず、`Ref` 側から `Mut` を抜くことも型レベルで禁止される。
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

/// 複数の `ViewMut` / `ViewRef` / `View` タプル（2〜6個・順不同）に対する統合 `.split_view()` / `.run()` トレイト
pub trait ViewGroupExt<'out, Src: ViewTarget> {
    #[must_use]
    fn split_view<Out, Indices>(self) -> Out
    where
        Out: ViewSplitOutput<'out, Src, Indices>;

    fn run<F, Marker, Indices, Out>(self, f: F) -> Out
    where
        F: ViewTask<Src, Marker, Indices, Out>;
}
