use crate::{
    AssertSplitValid, FieldIdx, FieldIdxList, HasColMut, HasColRef, MutTarget, RefTarget, ViewMut,
    ViewRef, ViewSplitOutput, ViewTask,
};
use std::marker::PhantomData;

// ============================================================================
// (&mut ViewMut<'a, M>, ViewRef<'a, R>) の統合 split / run
// ============================================================================

#[doc(hidden)]
pub struct PairLeft<I>(PhantomData<I>);

#[doc(hidden)]
pub struct PairRight<I>(PhantomData<I>);

impl<I: FieldIdx> FieldIdx for PairLeft<I> {
    const POS: usize = I::POS * 2;
}
impl<I: FieldIdx> FieldIdx for PairRight<I> {
    const POS: usize = I::POS * 2 + 1;
}

impl<I: FieldIdx> FieldIdxList for PairLeft<I> {
    const POSITIONS: &'static [usize] = &[Self::POS];
}
impl<I: FieldIdx> FieldIdxList for PairRight<I> {
    const POSITIONS: &'static [usize] = &[Self::POS];
}

#[doc(hidden)]
pub struct MutRefPair<M, R>(PhantomData<(M, R)>);

impl<M: MutTarget, R: RefTarget> RefTarget for MutRefPair<M, R> {
    type ConstPtrs = (M::ConstPtrs, R::ConstPtrs);
    type Refs<'a>
        = (M::Refs<'a>, R::Refs<'a>)
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a> {
        unsafe { (M::ptrs_to_refs(ptrs.0), R::ptrs_to_refs(ptrs.1)) }
    }

    #[inline(always)]
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
        (M::refs_to_ptrs(refs.0), R::refs_to_ptrs(refs.1))
    }
}

impl<M: MutTarget, R: RefTarget> MutTarget for MutRefPair<M, R> {
    type MutPtrs = (M::MutPtrs, R::ConstPtrs);
    type MutRefs<'a>
        = (M::MutRefs<'a>, R::Refs<'a>)
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a> {
        unsafe { (M::ptrs_to_mut_refs(ptrs.0), R::ptrs_to_refs(ptrs.1)) }
    }

    #[inline(always)]
    fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
        (M::mut_refs_to_ptrs(refs.0), R::refs_to_ptrs(refs.1))
    }

    #[inline(always)]
    fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs {
        (M::mut_to_const_ptrs(ptrs.0), ptrs.1)
    }
}

// M（Mut側）からの抽出
// Mut / Ref どちらとしても取り出せる（同じ偶数POSなのでMutとRefの同時取得は弾かれる）
impl<M, R, Col, I> HasColRef<Col, PairLeft<I>> for MutRefPair<M, R>
where
    M: MutTarget + HasColRef<Col, I>,
    R: RefTarget,
    Col: RefTarget,
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { M::get_ref_ptrs(ptrs.0) }
    }
}

impl<M, R, Col, I> HasColMut<Col, PairLeft<I>> for MutRefPair<M, R>
where
    M: MutTarget + HasColMut<Col, I>,
    R: RefTarget,
    Col: MutTarget,
{
    #[inline(always)]
    unsafe fn get_mut_ptrs(ptrs: Self::MutPtrs) -> Col::MutPtrs {
        unsafe { M::get_mut_ptrs(ptrs.0) }
    }
}

// R（Ref側）からの抽出
// HasColRef のみ実装（ViewMut で借りようとするとコンパイルエラーになる）
impl<M, R, Col, I> HasColRef<Col, PairRight<I>> for MutRefPair<M, R>
where
    M: MutTarget,
    R: RefTarget + HasColRef<Col, I>,
    Col: RefTarget,
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { R::get_ref_ptrs(ptrs.1) }
    }
}

/// `(&mut ViewMut, ViewRef)` ペアに対する `split()` / `run()` 拡張トレイト
pub trait ViewPairExt<'b, M: MutTarget, R: RefTarget> {
    fn split<Out, Marker, Indices>(self) -> Out
    where
        Out: ViewSplitOutput<'b, MutRefPair<M, R>, Marker, Indices>;

    fn run<F, Marker, Indices, Out>(self, f: F) -> Out
    where
        F: ViewTask<MutRefPair<M, R>, Marker, Indices, Out>;
}

impl<'b, 'r, M: MutTarget, R: RefTarget> ViewPairExt<'b, M, R>
    for (&'b mut ViewMut<'_, M>, ViewRef<'r, R>)
where
    'r: 'b,
{
    #[inline(always)]
    fn split<Out, Marker, Indices>(self) -> Out
    where
        Out: ViewSplitOutput<'b, MutRefPair<M, R>, Marker, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output((self.0.ptrs, self.1.ptrs)) }
    }

    #[inline(always)]
    fn run<F, Marker, Indices, Out>(self, mut f: F) -> Out
    where
        F: ViewTask<MutRefPair<M, R>, Marker, Indices, Out>,
    {
        let () = AssertSplitValid::<F::Spec>::OK;
        unsafe { f.execute_view((self.0.ptrs, self.1.ptrs)) }
    }
}
