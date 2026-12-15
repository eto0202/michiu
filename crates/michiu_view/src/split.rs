use crate::{
    __private::{
        ExtractMut, ExtractRef, FieldIdxList, MutPair, MutRefPair, MutTarget, PhantomData, ViewMut,
        ViewRef, ViewRefSplitOutput, ViewRefTask, assert_unique_positions,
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

// ============================================================================
// 1〜4引数の ViewSplitOutput & ViewTask 生成マクロ
// ============================================================================
macro_rules! impl_view_split_and_task {
    ($(($Kind:ident $T:ident $I:ident)),+ $(,)?) => {
        impl_view_split_and_task!(
            @acc
            ptrs: ptrs,
            count: none,
            generics: [],
            spec_generics: [],
            fn_args: [],
            tags: [],
            indices: [],
            bounds: [],
            idx_bounds: [],
            entries: [],
            fetches: [],
            rest: [$(($Kind $T $I)),+]
        );
    };

    // Mut（none -> single）
    (
        @acc
        ptrs: $ptrs:ident,
        count: none,
        generics: [$($generics:tt)*],
        spec_generics: [$($spec_generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        indices: [$($indices:tt)*],
        bounds: [$($bounds:tt)*],
        idx_bounds: [$($idx_bounds:tt)*],
        entries: [$($entries:tt)*],
        fetches: [$($fetches:tt)*],
        rest: [(Mut $T:ident $I:ident) $(, $rest:tt)*]
    ) => {
        impl_view_split_and_task!(
            @acc
            ptrs: $ptrs,
            count: single,
            generics: [$($generics)* $T, $I,],
            spec_generics: [$($spec_generics)* $I,],
            fn_args: [$($fn_args)* ViewMut<'a, $T>,],
            tags: [$($tags)* TagMut<$T>,],
            indices: [$($indices)* $I,],
            bounds: [$($bounds)* $T: ExtractMut<From, $I>, $I: FieldIdxList,],
            idx_bounds: [$($idx_bounds)* $I: FieldIdxList,],
            entries: [$($entries)* (<$I as FieldIdxList>::POSITIONS, true),],
            fetches: [$($fetches)* unsafe { ViewMut::from_ptrs(<$T as ExtractMut<From, $I>>::extract_mut_ptrs($ptrs)) },],
            rest: [$($rest),*]
        );
    };

    // Mut（single/multi -> multi）
    (
        @acc
        ptrs: $ptrs:ident,
        count: $cnt:ident,
        generics: [$($generics:tt)*],
        spec_generics: [$($spec_generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        indices: [$($indices:tt)*],
        bounds: [$($bounds:tt)*],
        idx_bounds: [$($idx_bounds:tt)*],
        entries: [$($entries:tt)*],
        fetches: [$($fetches:tt)*],
        rest: [(Mut $T:ident $I:ident) $(, $rest:tt)*]
    ) => {
        impl_view_split_and_task!(
            @acc
            ptrs: $ptrs,
            count: multi,
            generics: [$($generics)* $T, $I,],
            spec_generics: [$($spec_generics)* $I,],
            fn_args: [$($fn_args)* ViewMut<'a, $T>,],
            tags: [$($tags)* TagMut<$T>,],
            indices: [$($indices)* $I,],
            bounds: [$($bounds)* $T: ExtractMut<From, $I>, $I: FieldIdxList,],
            idx_bounds: [$($idx_bounds)* $I: FieldIdxList,],
            entries: [$($entries)* (<$I as FieldIdxList>::POSITIONS, true),],
            fetches: [$($fetches)* unsafe { ViewMut::from_ptrs(<$T as ExtractMut<From, $I>>::extract_mut_ptrs($ptrs)) },],
            rest: [$($rest),*]
        );
    };

    // Ref（none -> single）
    (
        @acc
        ptrs: $ptrs:ident,
        count: none,
        generics: [$($generics:tt)*],
        spec_generics: [$($spec_generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        indices: [$($indices:tt)*],
        bounds: [$($bounds:tt)*],
        idx_bounds: [$($idx_bounds:tt)*],
        entries: [$($entries:tt)*],
        fetches: [$($fetches:tt)*],
        rest: [(Ref $T:ident $I:ident) $(, $rest:tt)*]
    ) => {
        impl_view_split_and_task!(
            @acc
            ptrs: $ptrs,
            count: single,
            generics: [$($generics)* $T, $I,],
            spec_generics: [$($spec_generics)* $I,],
            fn_args: [$($fn_args)* ViewRef<'a, $T>,],
            tags: [$($tags)* TagRef<$T>,],
            indices: [$($indices)* $I,],
            bounds: [$($bounds)* $T: ExtractRef<From, $I>, $I: FieldIdxList,],
            idx_bounds: [$($idx_bounds)* $I: FieldIdxList,],
            entries: [$($entries)* (<$I as FieldIdxList>::POSITIONS, false),],
            fetches: [$($fetches)* unsafe { ViewRef::from_ptrs(<$T as ExtractRef<From, $I>>::extract_ref_ptrs(From::mut_to_const_ptrs($ptrs))) },],
            rest: [$($rest),*]
        );
    };

    // Ref（single/multi -> multi）
    (
        @acc
        ptrs: $ptrs:ident,
        count: $cnt:ident,
        generics: [$($generics:tt)*],
        spec_generics: [$($spec_generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        indices: [$($indices:tt)*],
        bounds: [$($bounds:tt)*],
        idx_bounds: [$($idx_bounds:tt)*],
        entries: [$($entries:tt)*],
        fetches: [$($fetches:tt)*],
        rest: [(Ref $T:ident $I:ident) $(, $rest:tt)*]
    ) => {
        impl_view_split_and_task!(
            @acc
            ptrs: $ptrs,
            count: multi,
            generics: [$($generics)* $T, $I,],
            spec_generics: [$($spec_generics)* $I,],
            fn_args: [$($fn_args)* ViewRef<'a, $T>,],
            tags: [$($tags)* TagRef<$T>,],
            indices: [$($indices)* $I,],
            bounds: [$($bounds)* $T: ExtractRef<From, $I>, $I: FieldIdxList,],
            idx_bounds: [$($idx_bounds)* $I: FieldIdxList,],
            entries: [$($entries)* (<$I as FieldIdxList>::POSITIONS, false),],
            fetches: [$($fetches)* unsafe { ViewRef::from_ptrs(<$T as ExtractRef<From, $I>>::extract_ref_ptrs(From::mut_to_const_ptrs($ptrs))) },],
            rest: [$($rest),*]
        );
    };

    // 終端：1要素
    (
        @acc
        ptrs: $ptrs:ident,
        count: single,
        generics: [$($generics:tt)*],
        spec_generics: [$($spec_generics:tt)*],
        fn_args: [$arg_ident:ident < $lt:lifetime, $ty_param:ident > ,],
        tags: [$($tags:tt)*],
        indices: [$($indices:tt)*],
        bounds: [$($bounds:tt)*],
        idx_bounds: [$($idx_bounds:tt)*],
        entries: [$($entries:tt)*],
        fetches: [$single_fetch:expr,],
        rest: []
    ) => {
        impl<$($generics)*> SplitAccessSpec for (($($tags)*), ($($indices)*))
        where
            $($idx_bounds)*
        {
            const ENTRIES: &'static [(&'static [usize], bool)] = &[$($entries)*];
        }

        impl<From, F, Out, $($generics)*> ViewTask<From, ($($tags)*), ($($indices)*), Out> for F
        where
            From: MutTarget,
            F: for<'a> FnMut($arg_ident<$lt, $ty_param>) -> Out,
            $($bounds)*
        {
            type Spec = (($($tags)*), ($($indices)*));

            #[inline(always)]
            unsafe fn execute_view(&mut self, $ptrs: From::MutPtrs) -> Out {
                self($single_fetch)
            }
        }

        impl<'a, From, $($generics)*> ViewSplitOutput<'a, From, ($($tags)*), ($($indices)*)> for $arg_ident<'a, $ty_param>
        where
            From: MutTarget,
            $($bounds)*
        {
            type Spec = (($($tags)*), ($($indices)*));

            #[inline(always)]
            unsafe fn split_output($ptrs: From::MutPtrs) -> Self {
                $single_fetch
            }
        }
    };

    // 終端：2要素以上
    (
        @acc
        ptrs: $ptrs:ident,
        count: multi,
        generics: [$($generics:tt)*],
        spec_generics: [$($spec_generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        indices: [$($indices:tt)*],
        bounds: [$($bounds:tt)*],
        idx_bounds: [$($idx_bounds:tt)*],
        entries: [$($entries:tt)*],
        fetches: [$($fetches:tt)*],
        rest: []
    ) => {
        impl<$($generics)*> SplitAccessSpec for (($($tags)*), ($($indices)*))
        where
            $($idx_bounds)*
        {
            const ENTRIES: &'static [(&'static [usize], bool)] = &[$($entries)*];
        }

        impl<From, F, Out, $($generics)*> ViewTask<From, ($($tags)*), ($($indices)*), Out> for F
        where
            From: MutTarget,
            F: for<'a> FnMut($($fn_args)*) -> Out,
            $($bounds)*
        {
            type Spec = (($($tags)*), ($($indices)*));

            #[inline(always)]
            unsafe fn execute_view(&mut self, $ptrs: From::MutPtrs) -> Out {
                self($($fetches)*)
            }
        }

        impl<'a, From, $($generics)*> ViewSplitOutput<'a, From, ($($tags)*), ($($indices)*)> for ($($fn_args)*)
        where
            From: MutTarget,
            $($bounds)*
        {
            type Spec = (($($tags)*), ($($indices)*));

            #[inline(always)]
            unsafe fn split_output($ptrs: From::MutPtrs) -> Self {
                ($($fetches)*)
            }
        }
    };
}

macro_rules! generate_view_splits {
    () => {
        generate_view_splits!(@step ; (T0 I0), (T1 I1), (T2 I2), (T3 I3));
    };
    (@step ; ($T:ident $I:ident) $(, ($rT:ident $rI:ident))*) => {
        generate_view_splits!(@branch [ (Mut $T $I) ] ; $(($rT $rI)),*);
        generate_view_splits!(@branch [ (Ref $T $I) ] ; $(($rT $rI)),*);
    };
    (@branch [$($acc:tt)+] ; ) => {
        impl_view_split_and_task!($($acc)+);
    };
    (@branch [$($acc:tt)+] ; ($T:ident $I:ident) $(, ($rT:ident $rI:ident))*) => {
        impl_view_split_and_task!($($acc)+);
        generate_view_splits!(@branch [$($acc)+, (Mut $T $I)] ; $(($rT $rI)),*);
        generate_view_splits!(@branch [$($acc)+, (Ref $T $I)] ; $(($rT $rI)),*);
    };
}

#[rustfmt::skip]
generate_view_splits!();
