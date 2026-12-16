use crate::{
    __private::{
        MutPair, MutRefPair, MutTarget, PhantomData, ViewMut, ViewRef, ViewRefSplitOutput,
        ViewRefTask, assert_unique_positions,
    },
    RefTarget,
};

// ============================================================================
// ViewMut の分割借用（split / run）
// ============================================================================
pub struct TagMut<T>(PhantomData<T>);
pub struct TagRef<T>(PhantomData<T>);

#[doc(hidden)]
pub const fn assert_no_split_conflicts(entries: &[(&'static [usize], bool)]) {
    let mut i = 0;
    while i < entries.len() {
        let (pos_a, mut_a) = entries[i];
        if mut_a {
            assert_unique_positions(pos_a);
        }
        let mut j = i + 1;
        while j < entries.len() {
            let (pos_b, mut_b) = entries[j];
            if mut_a || mut_b {
                assert_disjoint_positions(pos_a, pos_b);
            }
            j += 1;
        }
        i += 1;
    }
}

#[doc(hidden)]
const fn assert_disjoint_positions(a: &[usize], b: &[usize]) {
    let mut i = 0;
    while i < a.len() {
        let mut j = 0;
        while j < b.len() {
            assert!(
                a[i] != b[j],
                "Conflicting borrow detected in ViewMut::split() / ViewMut::run()!"
            );
            j += 1;
        }
        i += 1;
    }
}

#[doc(hidden)]
pub trait SplitAccessSpec {
    const ENTRIES: &'static [(&'static [usize], bool)];
}

#[doc(hidden)]
pub struct AssertSplitValid<Spec: ?Sized>(PhantomData<Spec>);

impl<Spec: SplitAccessSpec + ?Sized> AssertSplitValid<Spec> {
    pub const OK: () = assert_no_split_conflicts(Spec::ENTRIES);
}

pub trait ViewSplitOutput<'a, From: MutTarget, Marker, Indices>: Sized {
    type Spec: SplitAccessSpec;

    /// # Safety
    /// `AssertSplitValid::<Self::Spec>::OK` が評価済みであり、`ptrs` が `'a` の間有効であること。
    unsafe fn split_output(ptrs: From::MutPtrs) -> Self;
}

pub trait ViewTask<From: MutTarget, Marker, Indices, Out> {
    type Spec: SplitAccessSpec;

    /// # Safety
    /// `AssertSplitValid::<Self::Spec>::OK` が評価済みであり、`ptrs` が有効であること。
    unsafe fn execute_view(&mut self, ptrs: From::MutPtrs) -> Out;
}

impl<'a, T: RefTarget> ViewRef<'a, T> {
    #[inline(always)]
    #[must_use]
    pub fn split_view<Out, Marker, Indices>(self) -> Out
    where
        Out: ViewRefSplitOutput<'a, T, Marker, Indices>,
    {
        unsafe { Out::split_ref_output(self.ptrs) }
    }

    #[inline(always)]
    pub fn run<F, Marker, Indices, Out>(self, mut f: F) -> Out
    where
        F: ViewRefTask<T, Marker, Indices, Out>,
    {
        unsafe { f.execute_ref_view(self.ptrs) }
    }
}

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// `ViewMut` を、重複しない複数の `ViewMut` / `ViewRef` へ安全に分割して返す。
    #[inline(always)]
    #[must_use]
    pub fn split_view<'b, Out, Marker, Indices>(&'b mut self) -> Out
    where
        Out: ViewSplitOutput<'b, T, Marker, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(self.ptrs) }
    }

    /// `ViewMut` から必要な `ViewMut` / `ViewRef` を切り出し、クロージャや子関数を直接実行する。
    #[inline(always)]
    pub fn run<F, Marker, Indices, Out>(&mut self, mut f: F) -> Out
    where
        F: ViewTask<T, Marker, Indices, Out>,
    {
        let () = AssertSplitValid::<F::Spec>::OK;
        unsafe { f.execute_view(self.ptrs) }
    }

    /// `self` を消費して、元の寿命 `'a` のままサブビューを切り出す。
    #[inline(always)]
    #[must_use]
    pub fn into_narrow<Sub, Indices>(self) -> ViewMut<'a, Sub>
    where
        Indices: crate::__private::FieldIdxList,
        Sub: crate::__private::ExtractMut<T, Indices>,
    {
        let () = crate::__private::AssertUnique::<Indices>::OK;
        unsafe { ViewMut::from_ptrs(Sub::extract_mut_ptrs(self.ptrs)) }
    }

    /// `self` を消費して、元の寿命 `'a` のまま複数の `ViewMut` / `ViewRef` に分割する。
    #[inline(always)]
    #[must_use]
    pub fn into_split_view<Out, Marker, Indices>(self) -> Out
    where
        Out: ViewSplitOutput<'a, T, Marker, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(self.ptrs) }
    }

    /// 別の `ViewRef` を合成した新しい `ViewMut` を返す（値消費チェーン用）。
    #[inline(always)]
    #[must_use]
    pub fn with_ref<R: RefTarget>(self, other: ViewRef<'a, R>) -> ViewMut<'a, MutRefPair<T, R>> {
        unsafe { ViewMut::from_ptrs((self.ptrs, other.ptrs)) }
    }

    /// 別の `ViewMut` を合成した新しい `ViewMut` を返す（値消費チェーン用）。
    #[inline(always)]
    #[must_use]
    #[expect(clippy::needless_pass_by_value)]
    pub fn with_mut<M2: MutTarget>(self, other: ViewMut<'a, M2>) -> ViewMut<'a, MutPair<T, M2>> {
        unsafe { ViewMut::from_ptrs((self.ptrs, other.ptrs)) }
    }
}
