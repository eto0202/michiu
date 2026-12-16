use crate::__private::{
    AssertSplitValid, FieldIdx, FieldIdxList, HasColMut, HasColRef, MutTarget, PhantomData,
    RefTarget, ViewSplitOutput, ViewTask,
};

// ============================================================================
// 位置
// 偶数 / 奇数による完全単射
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

// ============================================================================
// 4種類のペア合成型（MutPair / MutRefPair / RefMutPair / RefPair）
// ============================================================================

#[doc(hidden)]
pub struct MutPair<L, R>(PhantomData<(L, R)>);
#[doc(hidden)]
pub struct MutRefPair<L, R>(PhantomData<(L, R)>);
#[doc(hidden)]
pub struct RefMutPair<L, R>(PhantomData<(L, R)>);
#[doc(hidden)]
pub struct RefPair<L, R>(PhantomData<(L, R)>);

// MutPair (L: Mut, R: Mut)
impl<L: MutTarget, R: MutTarget> RefTarget for MutPair<L, R> {
    type ConstPtrs = (L::ConstPtrs, R::ConstPtrs);
    type Refs<'a>
        = (L::Refs<'a>, R::Refs<'a>)
    where
        Self: 'a;
    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a> {
        unsafe { (L::ptrs_to_refs(ptrs.0), R::ptrs_to_refs(ptrs.1)) }
    }
    #[inline(always)]
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
        (L::refs_to_ptrs(refs.0), R::refs_to_ptrs(refs.1))
    }
}
impl<L: MutTarget, R: MutTarget> MutTarget for MutPair<L, R> {
    type MutPtrs = (L::MutPtrs, R::MutPtrs);
    type MutRefs<'a>
        = (L::MutRefs<'a>, R::MutRefs<'a>)
    where
        Self: 'a;
    #[inline(always)]
    unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a> {
        unsafe { (L::ptrs_to_mut_refs(ptrs.0), R::ptrs_to_mut_refs(ptrs.1)) }
    }
    #[inline(always)]
    fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
        (L::mut_refs_to_ptrs(refs.0), R::mut_refs_to_ptrs(refs.1))
    }
    #[inline(always)]
    fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs {
        (L::mut_to_const_ptrs(ptrs.0), R::mut_to_const_ptrs(ptrs.1))
    }
}
impl<L: MutTarget + HasColRef<Col, I>, R: MutTarget, Col: RefTarget, I> HasColRef<Col, PairLeft<I>>
    for MutPair<L, R>
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { L::get_ref_ptrs(ptrs.0) }
    }
}
impl<L: MutTarget, R: MutTarget + HasColRef<Col, I>, Col: RefTarget, I> HasColRef<Col, PairRight<I>>
    for MutPair<L, R>
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { R::get_ref_ptrs(ptrs.1) }
    }
}
impl<L: MutTarget + HasColMut<Col, I>, R: MutTarget, Col: MutTarget, I> HasColMut<Col, PairLeft<I>>
    for MutPair<L, R>
{
    #[inline(always)]
    unsafe fn get_mut_ptrs(ptrs: Self::MutPtrs) -> Col::MutPtrs {
        unsafe { L::get_mut_ptrs(ptrs.0) }
    }
}
impl<L: MutTarget, R: MutTarget + HasColMut<Col, I>, Col: MutTarget, I> HasColMut<Col, PairRight<I>>
    for MutPair<L, R>
{
    #[inline(always)]
    unsafe fn get_mut_ptrs(ptrs: Self::MutPtrs) -> Col::MutPtrs {
        unsafe { R::get_mut_ptrs(ptrs.1) }
    }
}

// MutRefPair (L: Mut, R: Ref)
impl<L: MutTarget, R: RefTarget> RefTarget for MutRefPair<L, R> {
    type ConstPtrs = (L::ConstPtrs, R::ConstPtrs);
    type Refs<'a>
        = (L::Refs<'a>, R::Refs<'a>)
    where
        Self: 'a;
    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a> {
        unsafe { (L::ptrs_to_refs(ptrs.0), R::ptrs_to_refs(ptrs.1)) }
    }
    #[inline(always)]
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
        (L::refs_to_ptrs(refs.0), R::refs_to_ptrs(refs.1))
    }
}
impl<L: MutTarget, R: RefTarget> MutTarget for MutRefPair<L, R> {
    type MutPtrs = (L::MutPtrs, R::ConstPtrs);
    type MutRefs<'a>
        = (L::MutRefs<'a>, R::Refs<'a>)
    where
        Self: 'a;
    #[inline(always)]
    unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a> {
        unsafe { (L::ptrs_to_mut_refs(ptrs.0), R::ptrs_to_refs(ptrs.1)) }
    }
    #[inline(always)]
    fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
        (L::mut_refs_to_ptrs(refs.0), R::refs_to_ptrs(refs.1))
    }
    #[inline(always)]
    fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs {
        (L::mut_to_const_ptrs(ptrs.0), ptrs.1)
    }
}
impl<L: MutTarget + HasColRef<Col, I>, R: RefTarget, Col: RefTarget, I> HasColRef<Col, PairLeft<I>>
    for MutRefPair<L, R>
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { L::get_ref_ptrs(ptrs.0) }
    }
}
impl<L: MutTarget, R: RefTarget + HasColRef<Col, I>, Col: RefTarget, I> HasColRef<Col, PairRight<I>>
    for MutRefPair<L, R>
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { R::get_ref_ptrs(ptrs.1) }
    }
}
impl<L: MutTarget + HasColMut<Col, I>, R: RefTarget, Col: MutTarget, I> HasColMut<Col, PairLeft<I>>
    for MutRefPair<L, R>
{
    #[inline(always)]
    unsafe fn get_mut_ptrs(ptrs: Self::MutPtrs) -> Col::MutPtrs {
        unsafe { L::get_mut_ptrs(ptrs.0) }
    }
}

// RefMutPair (L: Ref, R: Mut)
impl<L: RefTarget, R: MutTarget> RefTarget for RefMutPair<L, R> {
    type ConstPtrs = (L::ConstPtrs, R::ConstPtrs);
    type Refs<'a>
        = (L::Refs<'a>, R::Refs<'a>)
    where
        Self: 'a;
    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a> {
        unsafe { (L::ptrs_to_refs(ptrs.0), R::ptrs_to_refs(ptrs.1)) }
    }
    #[inline(always)]
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
        (L::refs_to_ptrs(refs.0), R::refs_to_ptrs(refs.1))
    }
}
impl<L: RefTarget, R: MutTarget> MutTarget for RefMutPair<L, R> {
    type MutPtrs = (L::ConstPtrs, R::MutPtrs);
    type MutRefs<'a>
        = (L::Refs<'a>, R::MutRefs<'a>)
    where
        Self: 'a;
    #[inline(always)]
    unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a> {
        unsafe { (L::ptrs_to_refs(ptrs.0), R::ptrs_to_mut_refs(ptrs.1)) }
    }
    #[inline(always)]
    fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
        (L::refs_to_ptrs(refs.0), R::mut_refs_to_ptrs(refs.1))
    }
    #[inline(always)]
    fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs {
        (ptrs.0, R::mut_to_const_ptrs(ptrs.1))
    }
}
impl<L: RefTarget + HasColRef<Col, I>, R: MutTarget, Col: RefTarget, I> HasColRef<Col, PairLeft<I>>
    for RefMutPair<L, R>
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { L::get_ref_ptrs(ptrs.0) }
    }
}
impl<L: RefTarget, R: MutTarget + HasColRef<Col, I>, Col: RefTarget, I> HasColRef<Col, PairRight<I>>
    for RefMutPair<L, R>
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { R::get_ref_ptrs(ptrs.1) }
    }
}
impl<L: RefTarget, R: MutTarget + HasColMut<Col, I>, Col: MutTarget, I> HasColMut<Col, PairRight<I>>
    for RefMutPair<L, R>
{
    #[inline(always)]
    unsafe fn get_mut_ptrs(ptrs: Self::MutPtrs) -> Col::MutPtrs {
        unsafe { R::get_mut_ptrs(ptrs.1) }
    }
}

// RefPair (L: Ref, R: Ref)
impl<L: RefTarget, R: RefTarget> RefTarget for RefPair<L, R> {
    type ConstPtrs = (L::ConstPtrs, R::ConstPtrs);
    type Refs<'a>
        = (L::Refs<'a>, R::Refs<'a>)
    where
        Self: 'a;
    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a> {
        unsafe { (L::ptrs_to_refs(ptrs.0), R::ptrs_to_refs(ptrs.1)) }
    }
    #[inline(always)]
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
        (L::refs_to_ptrs(refs.0), R::refs_to_ptrs(refs.1))
    }
}
impl<L: RefTarget + HasColRef<Col, I>, R: RefTarget, Col: RefTarget, I> HasColRef<Col, PairLeft<I>>
    for RefPair<L, R>
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { L::get_ref_ptrs(ptrs.0) }
    }
}
impl<L: RefTarget, R: RefTarget + HasColRef<Col, I>, Col: RefTarget, I> HasColRef<Col, PairRight<I>>
    for RefPair<L, R>
{
    #[inline(always)]
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs {
        unsafe { R::get_ref_ptrs(ptrs.1) }
    }
}

// ============================================================================
// ViewRefSplitOutput / ViewRefTask（出力 1〜4個用）
// ============================================================================

pub trait ViewRefSplitOutput<'a, From: RefTarget, Marker, Indices>: Sized {
    /// # Safety
    /// `ptrs` が `'a` の間有効であること。
    unsafe fn split_ref_output(ptrs: From::ConstPtrs) -> Self;
}

pub trait ViewRefTask<From: RefTarget, Marker, Indices, Out> {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn execute_ref_view(&mut self, ptrs: From::ConstPtrs) -> Out;
}

// ============================================================================
// 統合 (MutSource / RefSource) と ViewGroupExt（2〜4入力・全順不同）
// ============================================================================

#[doc(hidden)]
pub struct MutSource<S>(PhantomData<S>);
#[doc(hidden)]
pub struct RefSource<S>(PhantomData<S>);

#[doc(hidden)]
pub trait GroupSource {
    type Ptrs: Copy;
}
impl<S: MutTarget> GroupSource for MutSource<S> {
    type Ptrs = S::MutPtrs;
}
impl<S: RefTarget> GroupSource for RefSource<S> {
    type Ptrs = S::ConstPtrs;
}

pub trait GroupSplitOutput<'a, Src: GroupSource, Marker, Indices>: Sized {
    /// # Safety
    /// `ptrs` が `'a` の間有効であること。
    unsafe fn group_split(ptrs: Src::Ptrs) -> Self;
}

pub trait GroupTask<Src: GroupSource, Marker, Indices, Out> {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn group_execute(&mut self, ptrs: Src::Ptrs) -> Out;
}

impl<'a, S, Out, Marker, Indices> GroupSplitOutput<'a, MutSource<S>, Marker, Indices> for Out
where
    S: MutTarget,
    Out: ViewSplitOutput<'a, S, Marker, Indices>,
{
    #[inline(always)]
    unsafe fn group_split(ptrs: S::MutPtrs) -> Self {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(ptrs) }
    }
}

impl<'a, S, Out, Marker, Indices> GroupSplitOutput<'a, RefSource<S>, Marker, Indices> for Out
where
    S: RefTarget,
    Out: ViewRefSplitOutput<'a, S, Marker, Indices>,
{
    #[inline(always)]
    unsafe fn group_split(ptrs: S::ConstPtrs) -> Self {
        unsafe { Out::split_ref_output(ptrs) }
    }
}

impl<S, F, Marker, Indices, Out> GroupTask<MutSource<S>, Marker, Indices, Out> for F
where
    S: MutTarget,
    F: ViewTask<S, Marker, Indices, Out>,
{
    #[inline(always)]
    unsafe fn group_execute(&mut self, ptrs: S::MutPtrs) -> Out {
        let () = AssertSplitValid::<F::Spec>::OK;
        unsafe { self.execute_view(ptrs) }
    }
}

impl<S, F, Marker, Indices, Out> GroupTask<RefSource<S>, Marker, Indices, Out> for F
where
    S: RefTarget,
    F: ViewRefTask<S, Marker, Indices, Out>,
{
    #[inline(always)]
    unsafe fn group_execute(&mut self, ptrs: S::ConstPtrs) -> Out {
        unsafe { self.execute_ref_view(ptrs) }
    }
}

/// 複数の `ViewMut` / `ViewRef`（2〜4個、順不同）のタプルに対する統合 `.split_view()` / `.run()` トレイト
pub trait ViewGroupExt<'out, Src: GroupSource> {
    #[must_use]
    fn split_view<Out, Marker, Indices>(self) -> Out
    where
        Out: GroupSplitOutput<'out, Src, Marker, Indices>;

    fn run<F, Marker, Indices, Out>(self, f: F) -> Out
    where
        F: GroupTask<Src, Marker, Indices, Out>;
}
