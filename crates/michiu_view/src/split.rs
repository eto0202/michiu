use crate::{
    ExtractMut, ExtractRef, FieldIdxList, MutTarget, ViewMut, ViewRef, assert_unique_positions,
};
use std::marker::PhantomData;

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

impl<T: MutTarget> ViewMut<'_, T> {
    /// `ViewMut` を、重複しない複数の `ViewMut` / `ViewRef` へ安全に分割して返す。
    #[inline(always)]
    pub fn split<'b, Out, Marker, Indices>(&'b mut self) -> Out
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

generate_view_splits!();

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_asset::*;
    use rustc_hash::{FxHashMap};
    use slotmap::{SecondaryMap, SlotMap};
    use smallvec::SmallVec;

    fn sub_mut_and_ref(
        target: ViewMut<'_, (TestFxHashMap, TestSecondaryMap)>,
        deps: ViewRef<'_, (TestVec, TestSlotMap)>,
        bonus: f32,
    ) -> usize {
        let (fx, sec) = target.unpack();
        let (vec, slots) = deps.unpack();

        for &k in vec.iter() {
            if let Some(&val) = sec.get(k) {
                fx.insert(k, val + bonus);
            }
        }
        slots.len()
    }

    fn sub_two_muts(m1: ViewMut<'_, TestVec>, m2: ViewMut<'_, TestSmallVec>, k: Key) {
        m1.unpack().push(k);
        m2.unpack().push(k);
    }

    #[test]
    #[expect(clippy::cast_precision_loss)]
    fn test_view_split_and_run() {
        let mut slots = TestSlotMap(SlotMap::with_key());
        let mut sec = TestSecondaryMap(SecondaryMap::new());
        let mut vec = TestVec(Vec::new());
        let mut fx = TestFxHashMap(FxHashMap::default());
        let mut small = TestSmallVec(SmallVec::new());

        let k1 = slots.insert(());
        let k2 = slots.insert(());
        vec.push(k1);
        vec.push(k2);
        sec.insert(k1, 10.0);
        sec.insert(k2, 20.0);

        let mut big_mut = ViewMut::from((&mut slots, &mut sec, &mut vec, &mut fx, &mut small));

        // split() で (ViewMut, ViewRef) に分割（型注釈なし・子関数の引数から型推論）
        {
            let (sub_mut, sub_ref) = big_mut.split();
            let count = sub_mut_and_ref(sub_mut, sub_ref, 5.0);
            assert_eq!(count, 2);
        }
        assert_eq!(big_mut.narrow_ref::<TestFxHashMap, _>().unpack()[&k1], 15.0);
        assert_eq!(big_mut.narrow_ref::<TestFxHashMap, _>().unpack()[&k2], 25.0);

        // ViewMut::run() でクロージャを直接実行（戻り値あり）
        let total = big_mut.run(
            |m: ViewMut<'_, (TestFxHashMap, TestSecondaryMap)>,
             r: ViewRef<'_, (TestVec, TestSlotMap)>| { sub_mut_and_ref(m, r, 100.0) },
        );
        assert_eq!(total, 2);
        assert_eq!(
            big_mut.narrow_ref::<TestFxHashMap, _>().unpack()[&k1],
            110.0
        );

        // split() で (ViewMut, ViewMut) に互いに素な分割
        {
            let k3 = big_mut.narrow::<TestSlotMap, _>().unpack().insert(());
            let (m1, m2) = big_mut.split();
            sub_two_muts(m1, m2, k3);
        }
        assert_eq!(big_mut.narrow_ref::<TestVec, _>().unpack().len(), 3);
        assert_eq!(big_mut.narrow_ref::<TestSmallVec, _>().unpack().len(), 1);

        // 3引数 split() & ViewRef 同士の重複
        // TestVec が outer_ref と inner_deps の両方に存在
        big_mut.run(
            |outer_ref: ViewRef<'_, TestVec>,
             mut inner_mut: ViewMut<'_, TestFxHashMap>,
             inner_deps: ViewRef<'_, (TestVec, TestSecondaryMap)>| {
                let (vec_ref, sec_ref) = inner_deps.unpack();
                for &id in outer_ref.unpack().iter() {
                    if let Some(&v) = sec_ref.get(id) {
                        inner_mut
                            .reborrow()
                            .unpack()
                            .insert(id, v * (vec_ref.len() as f32));
                    }
                }
            },
        );
        assert_eq!(big_mut.narrow_ref::<TestFxHashMap, _>().unpack()[&k1], 30.0); // 10.0 * 3

        // 単体カラムや空タプル () を含む split()
        let (single_mut, empty_ref): (ViewMut<'_, TestVec>, ViewRef<'_, ()>) = big_mut.split();
        assert_eq!(single_mut.unpack().len(), 3);
        let () = empty_ref.unpack();
    }

    // ビルド時にコンパイルエラーになれば成功
    /*
    // ViewMut と ViewRef の間で同じカラム (TestVec) が衝突
    #[test]
    fn test_split_mut_ref_conflict_must_fail() {
        let mut vec = TestVec(Vec::new());
        let mut sec = TestSecondaryMap(SecondaryMap::new());
        let mut view = ViewMut::from((&mut vec, &mut sec));
        let _: (
            ViewMut<'_, TestVec>,
            ViewRef<'_, (TestVec, TestSecondaryMap)>,
        ) = view.split();
    }
    */

    /*
    //  2つの ViewMut の間で同じカラム (TestSec) が衝突
    #[test]
    fn test_split_mut_mut_conflict_must_fail() {
        let mut vec = TestVec(Vec::new());
        let mut sec = TestSecondaryMap(SecondaryMap::new());
        let mut view = ViewMut::from((&mut vec, &mut sec));
        let _: (
            ViewMut<'_, (TestVec, TestSecondaryMap)>,
            ViewMut<'_, TestSecondaryMap>,
        ) = view.split();
    }
     */

    /*
    //  ViewMut::run() 内の 1つの ViewMut で重複
    #[test]
    fn test_view_run_internal_conflict_must_fail() {
        let mut vec = TestVec(Vec::new());
        let mut sec = TestSecondaryMap(SecondaryMap::new());
        let mut view = ViewMut::from((&mut vec, &mut sec));
        view.run(|_: ViewMut<'_, (TestVec, TestVec)>| {});
    }
     */
}
