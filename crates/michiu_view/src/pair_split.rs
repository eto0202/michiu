use crate::__private::{
    AssertSplitValid, ExtractRef, FieldIdx, FieldIdxList, HasColMut, HasColRef, MutTarget,
    PhantomData, RefTarget, TagRef, ViewMut, ViewRef, ViewSplitOutput, ViewTask,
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

macro_rules! impl_view_ref_split_and_task {
    ($(($T:ident $I:ident)),+ $(,)?) => {
        impl_view_ref_split_and_task!(
            @acc ptrs: ptrs, count: none, generics: [], fn_args: [], tags: [], indices: [], bounds: [], fetches: [], rest: [$(($T $I)),+]
        );
    };
    (@acc ptrs: $ptrs:ident, count: none, generics: [$($g:tt)*], fn_args: [$($a:tt)*], tags: [$($tg:tt)*], indices: [$($ix:tt)*], bounds: [$($b:tt)*], fetches: [$($f:tt)*], rest: [($T:ident $I:ident) $(, $rest:tt)*]) => {
        impl_view_ref_split_and_task!(
            @acc ptrs: $ptrs, count: single, generics: [$($g)* $T, $I,], fn_args: [$($a)* ViewRef<'a, $T>,], tags: [$($tg)* TagRef<$T>,], indices: [$($ix)* $I,], bounds: [$($b)* $T: ExtractRef<From, $I>,], fetches: [$($f)* unsafe { ViewRef::from_ptrs(<$T as ExtractRef<From, $I>>::extract_ref_ptrs($ptrs)) },], rest: [$($rest),*]
        );
    };
    (@acc ptrs: $ptrs:ident, count: $cnt:ident, generics: [$($g:tt)*], fn_args: [$($a:tt)*], tags: [$($tg:tt)*], indices: [$($ix:tt)*], bounds: [$($b:tt)*], fetches: [$($f:tt)*], rest: [($T:ident $I:ident) $(, $rest:tt)*]) => {
        impl_view_ref_split_and_task!(
            @acc ptrs: $ptrs, count: multi, generics: [$($g)* $T, $I,], fn_args: [$($a)* ViewRef<'a, $T>,], tags: [$($tg)* TagRef<$T>,], indices: [$($ix)* $I,], bounds: [$($b)* $T: ExtractRef<From, $I>,], fetches: [$($f)* unsafe { ViewRef::from_ptrs(<$T as ExtractRef<From, $I>>::extract_ref_ptrs($ptrs)) },], rest: [$($rest),*]
        );
    };
    (@acc ptrs: $ptrs:ident, count: single, generics: [$($g:tt)*], fn_args: [$arg:ident < $lt:lifetime, $ty:ident > ,], tags: [$($tg:tt)*], indices: [$($ix:tt)*], bounds: [$($b:tt)*], fetches: [$fetch:expr,], rest: []) => {
        impl<From, F, Out, $($g)*> ViewRefTask<From, ($($tg)*), ($($ix)*), Out> for F
        where From: RefTarget, F: for<'a> FnMut($arg<$lt, $ty>) -> Out, $($b)*
        {
            #[inline(always)]
            unsafe fn execute_ref_view(&mut self, $ptrs: From::ConstPtrs) -> Out { self($fetch) }
        }
        impl<'a, From, $($g)*> ViewRefSplitOutput<'a, From, ($($tg)*), ($($ix)*)> for $arg<'a, $ty>
        where From: RefTarget, $($b)*
        {
            #[inline(always)]
            unsafe fn split_ref_output($ptrs: From::ConstPtrs) -> Self { $fetch }
        }
    };
    (@acc ptrs: $ptrs:ident, count: multi, generics: [$($g:tt)*], fn_args: [$($a:tt)*], tags: [$($tg:tt)*], indices: [$($ix:tt)*], bounds: [$($b:tt)*], fetches: [$($f:tt)*], rest: []) => {
        impl<From, F, Out, $($g)*> ViewRefTask<From, ($($tg)*), ($($ix)*), Out> for F
        where From: RefTarget, F: for<'a> FnMut($($a)*) -> Out, $($b)*
        {
            #[inline(always)]
            unsafe fn execute_ref_view(&mut self, $ptrs: From::ConstPtrs) -> Out { self($($f)*) }
        }
        impl<'a, From, $($g)*> ViewRefSplitOutput<'a, From, ($($tg)*), ($($ix)*)> for ($($a)*)
        where From: RefTarget, $($b)*
        {
            #[inline(always)]
            unsafe fn split_ref_output($ptrs: From::ConstPtrs) -> Self { ($($f)*) }
        }
    };
}

impl_view_ref_split_and_task!((T0 I0));
impl_view_ref_split_and_task!((T0 I0), (T1 I1));
impl_view_ref_split_and_task!((T0 I0), (T1 I1), (T2 I2));
impl_view_ref_split_and_task!((T0 I0), (T1 I1), (T2 I2), (T3 I3));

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

// 2〜4入力（Mut/Ref 順不同の全28通り）
macro_rules! impl_view_group {
    ($(($Kind:ident $v:ident $T:ident $lt:lifetime)),+ $(,)?) => {
        impl_view_group!(@init [$(($Kind $v $T $lt)),+]);
    };

    // 1つ目の要素で初期状態を決定
    (@init [(Mut $v:ident $T:ident $lt:lifetime) $(, $rest:tt)+]) => {
        impl_view_group!(
            @acc
            kind: mut_kind,
            src_ty: $T,
            vars: [$v,],
            ptrs: [$v.ptrs],
            tuple_tys: [&'out mut ViewMut<$lt, $T>,],
            lts: [$lt,],
            generics: [$T: MutTarget,],
            ref_bounds: [],
            rest: [$($rest),+]
        );
    };
    (@init [(Ref $v:ident $T:ident $lt:lifetime) $(, $rest:tt)+]) => {
        impl_view_group!(
            @acc
            kind: ref_kind,
            src_ty: $T,
            vars: [$v,],
            ptrs: [$v.ptrs],
            tuple_tys: [ViewRef<$lt, $T>,],
            lts: [$lt,],
            generics: [$T: RefTarget,],
            ref_bounds: [$lt: 'out,],
            rest: [$($rest),+]
        );
    };

    // (Mut, Mut) -> mut_kind / MutPair
    (
        @acc
        kind: mut_kind,
        src_ty: $src:ty,
        vars: [$($vars:tt)*],
        ptrs: [$($ptrs:tt)*],
        tuple_tys: [$($tys:tt)*],
        lts: [$($lts:tt)*],
        generics: [$($g:tt)*],
        ref_bounds: [$($rb:tt)*],
        rest: [(Mut $v:ident $T:ident $lt:lifetime) $(, $rest:tt)*]
    ) => {
        impl_view_group!(
            @acc kind: mut_kind, src_ty: MutPair<$src, $T>, vars: [$($vars)* $v,], ptrs: [($($ptrs)*, $v.ptrs)],
            tuple_tys: [$($tys)* &'out mut ViewMut<$lt, $T>,], lts: [$($lts)* $lt,],
            generics: [$($g)* $T: MutTarget,], ref_bounds: [$($rb)*], rest: [$($rest),*]
        );
    };
    // (Mut, Ref) -> mut_kind / MutRefPair
    (
        @acc
        kind: mut_kind,
        src_ty: $src:ty,
        vars: [$($vars:tt)*],
        ptrs: [$($ptrs:tt)*],
        tuple_tys: [$($tys:tt)*],
        lts: [$($lts:tt)*],
        generics: [$($g:tt)*],
        ref_bounds: [$($rb:tt)*],
        rest: [(Ref $v:ident $T:ident $lt:lifetime) $(, $rest:tt)*]
    ) => {
        impl_view_group!(
            @acc kind: mut_kind, src_ty: MutRefPair<$src, $T>, vars: [$($vars)* $v,], ptrs: [($($ptrs)*, $v.ptrs)],
            tuple_tys: [$($tys)* ViewRef<$lt, $T>,], lts: [$($lts)* $lt,],
            generics: [$($g)* $T: RefTarget,], ref_bounds: [$($rb)* $lt: 'out,], rest: [$($rest),*]
        );
    };
    // (Ref, Mut) -> mut_kind / RefMutPair
    (
        @acc
        kind: ref_kind,
        src_ty: $src:ty,
        vars: [$($vars:tt)*],
        ptrs: [$($ptrs:tt)*],
        tuple_tys: [$($tys:tt)*],
        lts: [$($lts:tt)*],
        generics: [$($g:tt)*],
        ref_bounds: [$($rb:tt)*],
        rest: [(Mut $v:ident $T:ident $lt:lifetime) $(, $rest:tt)*]
    ) => {
        impl_view_group!(
            @acc kind: mut_kind, src_ty: RefMutPair<$src, $T>, vars: [$($vars)* $v,], ptrs: [($($ptrs)*, $v.ptrs)],
            tuple_tys: [$($tys)* &'out mut ViewMut<$lt, $T>,], lts: [$($lts)* $lt,],
            generics: [$($g)* $T: MutTarget,], ref_bounds: [$($rb)*], rest: [$($rest),*]
        );
    };
    // (Ref, Ref) -> ref_kind / RefPair
    (
        @acc
        kind: ref_kind,
        src_ty: $src:ty,
        vars: [$($vars:tt)*],
        ptrs: [$($ptrs:tt)*],
        tuple_tys: [$($tys:tt)*],
        lts: [$($lts:tt)*],
        generics: [$($g:tt)*],
        ref_bounds: [$($rb:tt)*],
        rest: [(Ref $v:ident $T:ident $lt:lifetime) $(, $rest:tt)*]
    ) => {
        impl_view_group!(
            @acc kind: ref_kind, src_ty: RefPair<$src, $T>, vars: [$($vars)* $v,], ptrs: [($($ptrs)*, $v.ptrs)],
            tuple_tys: [$($tys)* ViewRef<$lt, $T>,], lts: [$($lts)* $lt,],
            generics: [$($g)* $T: RefTarget,], ref_bounds: [$($rb)* $lt: 'out,], rest: [$($rest),*]
        );
    };

    // 終端：MutSource
    (
        @acc
        kind: mut_kind,
        src_ty: $src:ty,
        vars: [$($vars:tt)*],
        ptrs: [$($ptrs:tt)*],
        tuple_tys: [$($tys:tt)*],
        lts: [$($lts:tt)*],
        generics: [$($g:tt)*],
        ref_bounds: [$($rb:tt)*],
        rest: []
    ) => {
        impl<'out, $($lts)* $($g)*> ViewGroupExt<'out, MutSource<$src>> for ($($tys)*)
        where $($rb)*
        {
            #[inline(always)]
            fn split_view<Out, Marker, Indices>(self) -> Out
            where Out: GroupSplitOutput<'out, MutSource<$src>, Marker, Indices>
            {
                let ($($vars)*) = self;
                unsafe { Out::group_split(($($ptrs)*)) }
            }
            #[inline(always)]
            fn run<F, Marker, Indices, Out>(self, mut f: F) -> Out
            where F: GroupTask<MutSource<$src>, Marker, Indices, Out>
            {
                let ($($vars)*) = self;
                unsafe { f.group_execute(($($ptrs)*)) }
            }
        }
    };
    // 終端：RefSource
    (
        @acc
        kind: ref_kind,
        src_ty: $src:ty,
        vars: [$($vars:tt)*],
        ptrs: [$($ptrs:tt)*],
        tuple_tys: [$($tys:tt)*],
        lts: [$($lts:tt)*],
        generics: [$($g:tt)*],
        ref_bounds: [$($rb:tt)*],
        rest: []
    ) => {
        impl<'out, $($lts)* $($g)*> ViewGroupExt<'out, RefSource<$src>> for ($($tys)*)
        where $($rb)*
        {
            #[inline(always)]
            fn split_view<Out, Marker, Indices>(self) -> Out
            where Out: GroupSplitOutput<'out, RefSource<$src>, Marker, Indices>
            {
                let ($($vars)*) = self;
                unsafe { Out::group_split(($($ptrs)*)) }
            }
            #[inline(always)]
            fn run<F, Marker, Indices, Out>(self, mut f: F) -> Out
            where F: GroupTask<RefSource<$src>, Marker, Indices, Out>
            {
                let ($($vars)*) = self;
                unsafe { f.group_execute(($($ptrs)*)) }
            }
        }
    };
}

macro_rules! generate_view_groups {
    () => {
        generate_view_groups!(@step ; (v0 T0 'l0), (v1 T1 'l1), (v2 T2 'l2), (v3 T3 'l3));
    };
    (@step ; ($v:ident $T:ident $lt:lifetime) $(, ($rv:ident $rT:ident $rlt:lifetime))*) => {
        generate_view_groups!(@branch [ (Mut $v $T $lt) ] ; $(($rv $rT $rlt)),*);
        generate_view_groups!(@branch [ (Ref $v $T $lt) ] ; $(($rv $rT $rlt)),*);
    };
    (@branch [$($acc:tt)+] ; ) => {};
    (@branch [$($acc:tt)+] ; ($v:ident $T:ident $lt:lifetime) $(, ($rv:ident $rT:ident $rlt:lifetime))*) => {
        generate_view_groups!(@emit [$($acc)+, (Mut $v $T $lt)] ; $(($rv $rT $rlt)),*);
        generate_view_groups!(@emit [$($acc)+, (Ref $v $T $lt)] ; $(($rv $rT $rlt)),*);
    };
    (@emit [$($acc:tt)+] ; ) => {
        impl_view_group!($($acc)+);
    };
    (@emit [$($acc:tt)+] ; ($v:ident $T:ident $lt:lifetime) $(, ($rv:ident $rT:ident $rlt:lifetime))*) => {
        impl_view_group!($($acc)+);
        generate_view_groups!(@emit [$($acc)+, (Mut $v $T $lt)] ; $(($rv $rT $rlt)),*);
        generate_view_groups!(@emit [$($acc)+, (Ref $v $T $lt)] ; $(($rv $rT $rlt)),*);
    };
}

generate_view_groups!();
