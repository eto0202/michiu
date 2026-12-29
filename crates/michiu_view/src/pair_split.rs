use crate::__private::{
    AssertSplitValid, FieldIdx, FieldIdxList, HasColMut, HasColRef, MutTarget, PhantomData,
    RefTarget, ViewRefSplitOutput, ViewRefTask, ViewSplitOutput, ViewTask,
};

// ============================================================================
// 位置
// 偶数 / 奇数による全単射
//
// 2つのビューを合体させると位置番号が被ってしまう。
//
// - 左のビュー `L`: `ViewMut<(Pos, Vel)>` -> `Pos` は 0番目、`Vel` は 1番目
// - 右のビュー `R`: `ViewMut<(Hp, Mp)>` -> `Hp` は 0番目、`Mp` は 1番目
//
// これを合体させて `run(|pos, hp| ...)` と呼んだとする。
// もしそのまま位置番号を使うと、左の `Pos` と右の `Hp` がどちらも0番目になってしまい、`AssertSplitValid` がコンパイルエラーにする。
// そこで、左から来たものは `x 2`（偶数） に、右から来たものは `x 2 + 1`（奇数） に変換する。これで左と右の要素は絶対に衝突しない。
//
// - 左の `L` から来た要素: 0 -> 0、1 -> 2、2 -> 4...（必ず偶数）
// - 右の `R` から来た要素: 0 -> 1、1 -> 3、2 -> 5...（必ず奇数）
//
// これを木構造で3段、4段とネストさせても絶対に1つも被らない。
//
// 左のさらに左は `4i`、左の右は `4j+2`、右の左は `4k+1`、右の右は `4m+3` となり、どの葉から来た番号も絶対に混ざらない。
// 一方で、同じ葉の同じ位置から2回取ろうとしたときだけ同じ値になるのでコンパイルエラーで止まる。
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
//
// タプルや `with_ref` / `with_mut` で2つのビューを合体させるとき、左と右がそれぞれ `Mut` か `Ref` かで4パターンある。
//
// | ペア型 | 左 (`L`) | 右 (`R`) | 読み取り (`HasColRef`) | 可変 (`HasColMut`) |
// | :--- | :---: | :---: | :--- | :--- |
// | `MutPair` | Mut | Mut | 左右どちらもOK | 左右どちらもOK |
// | `MutRefPair` | Mut | Ref | 左右どちらもOK | 左（`PairLeft`）だけOK |
// | `RefMutPair` | Ref | Mut | 左右どちらもOK | 右（`PairRight`）だけOK |
// | `RefPair` | Ref | Ref | 左右どちらもOK | 実装なし = 不可 |
//
// たとえば `MutRefPair` では、`R` 側は読み取り専用（`RefTarget`）なのに、
// ペア全体としては `MutTarget` を実装している（`MutPtrs = (L::MutPtrs, R::ConstPtrs)` と裏で混合にしている）。
//
// そのうえで、`HasColMut`（可変で抜き出す権利）を `PairLeft`（L側）だけに実装し、`PairRight`（R側）には実装しないことで、
// `ViewRef` として混ぜたはずの `R` を間違って `ViewMut` として抜き出すのを型レベルで不可能にしている。
// ============================================================================

#[doc(hidden)]
pub struct MutPair<L, R>(PhantomData<(L, R)>);
#[doc(hidden)]
pub struct MutRefPair<L, R>(PhantomData<(L, R)>);
#[doc(hidden)]
pub struct RefMutPair<L, R>(PhantomData<(L, R)>);
#[doc(hidden)]
pub struct RefPair<L, R>(PhantomData<(L, R)>);

// ============================================================================
// MutPair (L: Mut, R: Mut)
// ============================================================================

unsafe impl<L: MutTarget, R: MutTarget> RefTarget for MutPair<L, R> {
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
unsafe impl<L: MutTarget, R: MutTarget> MutTarget for MutPair<L, R> {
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

// ============================================================================
// MutRefPair (L: Mut, R: Ref)
// ============================================================================

unsafe impl<L: MutTarget, R: RefTarget> RefTarget for MutRefPair<L, R> {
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
unsafe impl<L: MutTarget, R: RefTarget> MutTarget for MutRefPair<L, R> {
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

// ============================================================================
// RefMutPair (L: Ref, R: Mut)
// ============================================================================

unsafe impl<L: RefTarget, R: MutTarget> RefTarget for RefMutPair<L, R> {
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
unsafe impl<L: RefTarget, R: MutTarget> MutTarget for RefMutPair<L, R> {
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

// ============================================================================
// RefPair (L: Ref, R: Ref)
// ============================================================================

unsafe impl<L: RefTarget, R: RefTarget> RefTarget for RefPair<L, R> {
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
// 統合 (MutSource / RefSource) と ViewGroupExt（2〜4入力・全順不同）
// ============================================================================

// `ViewMut` が1つでも混ざっているグループと全部 `ViewRef` だけのグループを、
// 同じ `.split_view()` / `.run()` メソッドで呼べるように統合するアダプター
//
// - 合体させたタプルの中に `ViewMut` が1つでも含まれているとき:
// `Src = MutSource<合成されたペア>` になり、`GroupSplitOutput` / `GroupTask` の中で `let () = AssertSplitValid::<...::Spec>::OK;` で借用チェック。
//
// - 合体させたタプルが すべて `ViewRef` のとき:
// `Src = RefSource<合成されたペア>` になり、チェックなしで `ViewRefSplitOutput` / `ViewRefTask` へ流れる。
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
