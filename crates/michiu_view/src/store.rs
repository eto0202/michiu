use crate::{
    __for_each_tuple, __for_each_tuple_tiered, MutTarget, PhantomData, RefTarget, TagMut, TagRef,
    ViewMut, ViewRef,
};

// ============================================================================
// 任意階層 Store 借用 & 区間交差検証
// ============================================================================

// 各Storeに SLOT_COUNT: usize（配下の全スロット数の合計）を持たせる。
//
// フィールドやサブStoreを辿るパス Leaf / Step<FIELD_IDX, Tail> に応じて、コンパイル時に (BIT_OFFSET, BIT_LEN)（一次元上の開始位置と幅） を足し算で計算する。
//
// 競合チェックはビット配列ではなく区間交差判定（s1 < s2 + l2 && s2 < s1 + l1）で行う。

/// 末端（そのStore自身、または直下のカラムフィールド）を指すパス
pub struct Leaf;

/// `FIELD_IDX` 番目のサブStoreをさらに辿るパス
pub struct Step<const FIELD_IDX: usize, Tail>(PhantomData<Tail>);

/// 区間表現のツリー
/// Stable Rust で配列長を固定せずにネストタプルや () を扱うため
#[derive(Copy, Clone)]
pub enum RangeNode {
    Span(usize, usize),
    Group(&'static [RangeNode]),
}

/// コンパイル時競合チェック
/// `Mut` 同士、または `Mut` と `Ref` の区間が重なっていたら panic
#[doc(hidden)]
pub const fn assert_no_borrow_conflicts(entries: &[(&'static [RangeNode], bool)]) {
    // 同一グループ内（特に is_mut == true のグループ内の要素同士）の衝突チェック
    let mut i = 0;
    while i < entries.len() {
        let (nodes_a, mut_a) = entries[i];
        if mut_a {
            assert_group_internal_disjoint(nodes_a);
        }
        // 異なるグループ間の衝突チェック
        let mut j = i + 1;
        while j < entries.len() {
            let (nodes_b, mut_b) = entries[j];
            if mut_a || mut_b {
                assert_groups_disjoint(nodes_a, nodes_b);
            }
            j += 1;
        }
        i += 1;
    }
}

#[doc(hidden)]
const fn assert_group_internal_disjoint(nodes: &[RangeNode]) {
    let mut i = 0;
    while i < nodes.len() {
        match nodes[i] {
            RangeNode::Span(s, l) => {
                // 自分自身の子グループとは当然比較せず、兄弟以降と比較
                let mut j = i + 1;
                while j < nodes.len() {
                    assert_span_vs_node(s, l, nodes[j]);
                    j += 1;
                }
            }
            RangeNode::Group(inner) => {
                assert_group_internal_disjoint(inner);
                let mut j = i + 1;
                while j < nodes.len() {
                    assert_node_vs_node(nodes[i], nodes[j]);
                    j += 1;
                }
            }
        }
        i += 1;
    }
}

#[doc(hidden)]
const fn assert_groups_disjoint(a: &[RangeNode], b: &[RangeNode]) {
    let mut i = 0;
    while i < a.len() {
        let mut j = 0;
        while j < b.len() {
            assert_node_vs_node(a[i], b[j]);
            j += 1;
        }
        i += 1;
    }
}

#[doc(hidden)]
const fn assert_node_vs_node(a: RangeNode, b: RangeNode) {
    match a {
        RangeNode::Span(s, l) => assert_span_vs_node(s, l, b),
        RangeNode::Group(list) => {
            let mut i = 0;
            while i < list.len() {
                assert_node_vs_node(list[i], b);
                i += 1;
            }
        }
    }
}

#[doc(hidden)]
const fn assert_span_vs_node(s1: usize, l1: usize, node: RangeNode) {
    match node {
        RangeNode::Span(s2, l2) => {
            assert!(
                !(s1 < s2 + l2 && s2 < s1 + l1),
                "Conflicting borrow detected in DodStore::run()! A field or sub-store is borrowed mutably twice or both mutably and immutably."
            );
        }
        RangeNode::Group(list) => {
            let mut i = 0;
            while i < list.len() {
                assert_span_vs_node(s1, l1, list[i]);
                i += 1;
            }
        }
    }
}

// ============================================================================
// Store トレイト & Fetch トレイト
// ============================================================================

/// `#[derive(DodStore)]` が実装するマーカートレイト。
pub trait DodStore: Sized {
    /// この Store 配下にある全スロット数の合計（ネストしたサブStore分も含む）。
    const SLOT_COUNT: usize;
}

/// `Self`（Store）から任意階層の `Col` へのポインタと占有範囲を取り出す。
///
/// # Safety
/// `BIT_OFFSET` と `BIT_LEN` が `Self` のメモリ構造上の排他区間と一致していること。
pub unsafe trait BorrowStoreCol<Col, Path> {
    const BIT_OFFSET: usize;
    const BIT_LEN: usize;

    /// # Safety
    /// `store` は有効な `*mut Self` であること。中間フィールドに `&mut` を作らずポインタのみ計算すること。
    unsafe fn col_ptr(store: *mut Self) -> *mut Col;
}

pub trait FetchRef<Store, Paths>: RefTarget {
    const RANGES: &'static [RangeNode];

    /// # Safety
    /// `store` は有効な `*mut Store` であること。
    unsafe fn fetch_ref_ptrs(store: *mut Store) -> Self::ConstPtrs;
}

pub trait FetchMut<Store, Paths>: MutTarget {
    const RANGES: &'static [RangeNode];

    /// # Safety
    /// `store` は有効な `*mut Store` であること。
    unsafe fn fetch_mut_ptrs(store: *mut Store) -> Self::MutPtrs;
}

// () 空タプル用
impl<Store> FetchRef<Store, ()> for () {
    const RANGES: &'static [RangeNode] = &[];
    #[inline(always)]
    unsafe fn fetch_ref_ptrs(_: *mut Store) -> Self::ConstPtrs {}
}

impl<Store> FetchMut<Store, ()> for () {
    const RANGES: &'static [RangeNode] = &[];
    #[inline(always)]
    unsafe fn fetch_mut_ptrs(_: *mut Store) -> Self::MutPtrs {}
}

// タプル用（既存の __for_each_tuple_tiered! をそのまま流用）
macro_rules! impl_fetch_tuple {
    ($(($T:ident : $idx:tt : $P:ident)),+ $(,)?) => {
        impl<Store, $($T, $P),+> FetchRef<Store, ($($P,)+)> for ($($T,)+)
        where
            $($T: FetchRef<Store, $P>,)+
        {
            const RANGES: &'static [RangeNode] = &[$(RangeNode::Group($T::RANGES),)+];

            #[inline(always)]
            unsafe fn fetch_ref_ptrs(store: *mut Store) -> Self::ConstPtrs {
                unsafe { ($($T::fetch_ref_ptrs(store),)+) }
            }
        }

        impl<Store, $($T, $P),+> FetchMut<Store, ($($P,)+)> for ($($T,)+)
        where
            $($T: FetchMut<Store, $P>,)+
        {
            const RANGES: &'static [RangeNode] = &[$(RangeNode::Group($T::RANGES),)+];

            #[inline(always)]
            unsafe fn fetch_mut_ptrs(store: *mut Store) -> Self::MutPtrs {
                unsafe { ($($T::fetch_mut_ptrs(store),)+) }
            }
        }
    };
}

#[rustfmt::skip]
__for_each_tuple_tiered!(
    impl_fetch_tuple, [];
    @tier "view-10" => [
        (P0: 0: I0), (P1: 1: I1), (P2: 2: I2), (P3: 3: I3), (P4: 4: I4),
        (P5: 5: I5), (P6: 6: I6), (P7: 7: I7), (P8: 8: I8), (P9: 9: I9),
    ],
    @tier "view-20" => [
        (P10: 10: I10), (P11: 11: I11), (P12: 12: I12), (P13: 13: I13), (P14: 14: I14),
        (P15: 15: I15), (P16: 16: I16), (P17: 17: I17), (P18: 18: I18), (P19: 19: I19),
    ],
    @tier "view-30" => [
        (P20: 20: I20), (P21: 21: I21), (P22: 22: I22), (P23: 23: I23), (P24: 24: I24),
        (P25: 25: I25), (P26: 26: I26), (P27: 27: I27), (P28: 28: I28), (P29: 29: I29),
    ],
    @tier "view-40" => [
        (P30: 30: I30), (P31: 31: I31), (P32: 32: I32), (P33: 33: I33), (P34: 34: I34),
        (P35: 35: I35), (P36: 36: I36), (P37: 37: I37), (P38: 38: I38), (P39: 39: I39),
    ],
    @tier "view-50" => [
        (P40: 40: I40), (P41: 41: I41), (P42: 42: I42), (P43: 43: I43), (P44: 44: I44),
        (P45: 45: I45), (P46: 46: I46), (P47: 47: I47), (P48: 48: I48), (P49: 49: I49),
    ],
    @tier "view-60" => [
        (P50: 50: I50), (P51: 51: I51), (P52: 52: I52), (P53: 53: I53), (P54: 54: I54),
        (P55: 55: I55), (P56: 56: I56), (P57: 57: I57), (P58: 58: I58), (P59: 59: I59),
    ],
    @tier "view-70" => [
        (P60: 60: I60), (P61: 61: I61), (P62: 62: I62), (P63: 63: I63), (P64: 64: I64),
        (P65: 65: I65), (P66: 66: I66), (P67: 67: I67), (P68: 68: I68), (P69: 69: I69),
    ],
    @tier "view-80" => [
        (P70: 70: I70), (P71: 71: I71), (P72: 72: I72), (P73: 73: I73), (P74: 74: I74),
        (P75: 75: I75), (P76: 76: I76), (P77: 77: I77), (P78: 78: I78), (P79: 79: I79),
    ],
    @tier "view-90" => [
        (P80: 80: I80), (P81: 81: I81), (P82: 82: I82), (P83: 83: I83), (P84: 84: I84),
        (P85: 85: I85), (P86: 86: I86), (P87: 87: I87), (P88: 88: I88), (P89: 89: I89),
    ],
    @tier "view-100" => [
        (P90: 90: I90), (P91: 91: I91), (P92: 92: I92), (P93: 93: I93), (P94: 94: I94),
        (P95: 95: I95), (P96: 96: I96), (P97: 97: I97), (P98: 98: I98), (P99: 99: I99),
    ],
);

// ============================================================================
// run() 用タスク実行トレイト（複数 ViewMut / ViewRef 同時受け取り）
// ============================================================================

#[doc(hidden)]
pub trait BorrowAccessSpec<Store> {
    const ENTRIES: &'static [(&'static [RangeNode], bool)];
}

#[doc(hidden)]
pub struct AssertNoConflict<Store, Spec: ?Sized>(PhantomData<(Store, Spec)>);

impl<Store, Spec: BorrowAccessSpec<Store> + ?Sized> AssertNoConflict<Store, Spec> {
    pub const OK: () = assert_no_borrow_conflicts(Spec::ENTRIES);
}

pub trait DodTask<Store, Marker, Paths, Out> {
    type Spec: BorrowAccessSpec<Store>;

    /// # Safety
    /// 呼び出し元（`DodStoreRun::run`）で `AssertNoConflict::<Store, Self::Spec>::OK` が評価されていること。
    unsafe fn execute(&mut self, store: &mut Store) -> Out;
}

pub trait DodBorrowOutput<'a, Store, Marker, Paths>: Sized {
    type Spec: BorrowAccessSpec<Store>;

    /// # Safety
    /// 呼び出し元（`DodStoreExt::borrow`）で `AssertNoConflict::<Store, Self::Spec>::OK` が評価されていること。
    unsafe fn fetch_output(store: *mut Store) -> Self;
}

pub trait DodStoreExt: DodStore {
    /// クロージャや関数に分割借用した View 群を渡して実行する。
    #[inline(always)]
    fn run<F, Marker, Paths, Out>(&mut self, mut f: F) -> Out
    where
        F: DodTask<Self, Marker, Paths, Out>,
    {
        let () = AssertNoConflict::<Self, F::Spec>::OK;
        unsafe { f.execute(self) }
    }

    /// 戻り値の型推論を使って、分割借用した View（またはそのタプル）を直接取り出す。
    #[inline(always)]
    fn borrow<'a, Out, Marker, Paths>(&'a mut self) -> Out
    where
        Out: DodBorrowOutput<'a, Self, Marker, Paths>,
    {
        let () = AssertNoConflict::<Self, Out::Spec>::OK;
        unsafe { Out::fetch_output(std::ptr::from_mut(self)) }
    }
}

impl<S: DodStore> DodStoreExt for S {}

macro_rules! impl_dod_task_and_borrow {
    ($(($Kind:ident $T:ident $P:ident)),+ $(,)?) => {
        impl_dod_task_and_borrow!(
            @acc
            ptr: ptr,
            count: none,
            generics: [],
            fn_args: [],
            tags: [],
            paths: [],
            bounds: [],
            ranges: [],
            fetches: [],
            rest: [$(($Kind $T $P)),+]
        );
    };

    // count の遷移（1要素なら単体View、2要素以上ならタプルとして DodBorrowOutput を実装するため）
    (@next_count none) => { single };
    (@next_count single) => { multi };
    (@next_count multi) => { multi };

    // Mut の蓄積（count: none -> single）
    (
        @acc
        ptr: $ptr:ident,
        count: none,
        generics: [$($generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        paths: [$($paths:tt)*],
        bounds: [$($bounds:tt)*],
        ranges: [$($ranges:tt)*],
        fetches: [$($fetches:tt)*],
        rest: [(Mut $T:ident $P:ident) $(, $rest:tt)*]
    ) => {
        impl_dod_task_and_borrow!(
            @acc
            ptr: $ptr,
            count: single,
            generics: [$($generics)* $T, $P,],
            fn_args: [$($fn_args)* ViewMut<'a, $T>,],
            tags: [$($tags)* TagMut<$T>,],
            paths: [$($paths)* $P,],
            bounds: [$($bounds)* $T: FetchMut<Store, $P>,],
            ranges: [$($ranges)* (<$T as FetchMut<Store, $P>>::RANGES, true),],
            fetches: [$($fetches)* unsafe { ViewMut::from_ptrs(<$T as FetchMut<Store, $P>>::fetch_mut_ptrs($ptr)) },],
            rest: [$($rest),*]
        );
    };

    // Mut の蓄積（count: single/multi -> multi）
    (
        @acc
        ptr: $ptr:ident,
        count: $cnt:ident,
        generics: [$($generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        paths: [$($paths:tt)*],
        bounds: [$($bounds:tt)*],
        ranges: [$($ranges:tt)*],
        fetches: [$($fetches:tt)*],
        rest: [(Mut $T:ident $P:ident) $(, $rest:tt)*]
    ) => {
        impl_dod_task_and_borrow!(
            @acc
            ptr: $ptr,
            count: multi,
            generics: [$($generics)* $T, $P,],
            fn_args: [$($fn_args)* ViewMut<'a, $T>,],
            tags: [$($tags)* TagMut<$T>,],
            paths: [$($paths)* $P,],
            bounds: [$($bounds)* $T: FetchMut<Store, $P>,],
            ranges: [$($ranges)* (<$T as FetchMut<Store, $P>>::RANGES, true),],
            fetches: [$($fetches)* unsafe { ViewMut::from_ptrs(<$T as FetchMut<Store, $P>>::fetch_mut_ptrs($ptr)) },],
            rest: [$($rest),*]
        );
    };

    // Ref の蓄積（count: none -> single）
    (
        @acc
        ptr: $ptr:ident,
        count: none,
        generics: [$($generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        paths: [$($paths:tt)*],
        bounds: [$($bounds:tt)*],
        ranges: [$($ranges:tt)*],
        fetches: [$($fetches:tt)*],
        rest: [(Ref $T:ident $P:ident) $(, $rest:tt)*]
    ) => {
        impl_dod_task_and_borrow!(
            @acc
            ptr: $ptr,
            count: single,
            generics: [$($generics)* $T, $P,],
            fn_args: [$($fn_args)* ViewRef<'a, $T>,],
            tags: [$($tags)* TagRef<$T>,],
            paths: [$($paths)* $P,],
            bounds: [$($bounds)* $T: FetchRef<Store, $P>,],
            ranges: [$($ranges)* (<$T as FetchRef<Store, $P>>::RANGES, false),],
            fetches: [$($fetches)* unsafe { ViewRef::from_ptrs(<$T as FetchRef<Store, $P>>::fetch_ref_ptrs($ptr)) },],
            rest: [$($rest),*]
        );
    };

    // Ref の蓄積（count: single/multi -> multi）
    (
        @acc
        ptr: $ptr:ident,
        count: $cnt:ident,
        generics: [$($generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        paths: [$($paths:tt)*],
        bounds: [$($bounds:tt)*],
        ranges: [$($ranges:tt)*],
        fetches: [$($fetches:tt)*],
        rest: [(Ref $T:ident $P:ident) $(, $rest:tt)*]
    ) => {
        impl_dod_task_and_borrow!(
            @acc
            ptr: $ptr,
            count: multi,
            generics: [$($generics)* $T, $P,],
            fn_args: [$($fn_args)* ViewRef<'a, $T>,],
            tags: [$($tags)* TagRef<$T>,],
            paths: [$($paths)* $P,],
            bounds: [$($bounds)* $T: FetchRef<Store, $P>,],
            ranges: [$($ranges)* (<$T as FetchRef<Store, $P>>::RANGES, false),],
            fetches: [$($fetches)* unsafe { ViewRef::from_ptrs(<$T as FetchRef<Store, $P>>::fetch_ref_ptrs($ptr)) },],
            rest: [$($rest),*]
        );
    };

    // 終端：1要素の場合（DodBorrowOutput は単体 ViewMut / ViewRef に対して実装）
    (
        @acc
        ptr: $ptr:ident,
        count: single,
        generics: [$($generics:tt)*],
        fn_args: [$arg_ident:ident < $lt:lifetime, $ty_param:ident > ,],
        tags: [$($tags:tt)*],
        paths: [$($paths:tt)*],
        bounds: [$($bounds:tt)*],
        ranges: [$($ranges:tt)*],
        fetches: [$single_fetch:expr,],
        rest: []
    ) => {
        impl<Store, $($generics)*> BorrowAccessSpec<Store> for (($($tags)*), ($($paths)*))
        where
            $($bounds)*
        {
            const ENTRIES: &'static [(&'static [RangeNode], bool)] = &[$($ranges)*];
        }

        impl<Store, F, Out, $($generics)*> DodTask<Store, ($($tags)*), ($($paths)*), Out> for F
        where
            F: for<'a> FnMut($arg_ident<$lt, $ty_param>) -> Out,
            $($bounds)*
        {
            type Spec = (($($tags)*), ($($paths)*));

            #[inline(always)]
            unsafe fn execute(&mut self, store: &mut Store) -> Out {
                let $ptr = std::ptr::from_mut(store);
                self($single_fetch)
            }
        }

        impl<'a, Store, $($generics)*> DodBorrowOutput<'a, Store, ($($tags)*), ($($paths)*)> for $arg_ident<'a, $ty_param>
        where
            $($bounds)*
        {
            type Spec = (($($tags)*), ($($paths)*));

            #[inline(always)]
            unsafe fn fetch_output($ptr: *mut Store) -> Self {
                $single_fetch
            }
        }
    };

    // 終端：2要素以上の場合（DodBorrowOutput はタプルに対して実装）
    (
        @acc
        ptr: $ptr:ident,
        count: multi,
        generics: [$($generics:tt)*],
        fn_args: [$($fn_args:tt)*],
        tags: [$($tags:tt)*],
        paths: [$($paths:tt)*],
        bounds: [$($bounds:tt)*],
        ranges: [$($ranges:tt)*],
        fetches: [$($fetches:tt)*],
        rest: []
    ) => {
        impl<Store, $($generics)*> BorrowAccessSpec<Store> for (($($tags)*), ($($paths)*))
        where
            $($bounds)*
        {
            const ENTRIES: &'static [(&'static [RangeNode], bool)] = &[$($ranges)*];
        }

        impl<Store, F, Out, $($generics)*> DodTask<Store, ($($tags)*), ($($paths)*), Out> for F
        where
            F: for<'a> FnMut($($fn_args)*) -> Out,
            $($bounds)*
        {
            type Spec = (($($tags)*), ($($paths)*));

            #[inline(always)]
            unsafe fn execute(&mut self, store: &mut Store) -> Out {
                let $ptr = std::ptr::from_mut(store);
                self($($fetches)*)
            }
        }

        impl<'a, Store, $($generics)*> DodBorrowOutput<'a, Store, ($($tags)*), ($($paths)*)> for ($($fn_args)*)
        where
            $($bounds)*
        {
            type Spec = (($($tags)*), ($($paths)*));

            #[inline(always)]
            unsafe fn fetch_output($ptr: *mut Store) -> Self {
                ($($fetches)*)
            }
        }
    };
}

// 1〜4引数の全30通りを展開する直積ジェネレータ
macro_rules! generate_dod_tasks {
    () => {
        generate_dod_tasks!(@step ; (T0 P0), (T1 P1), (T2 P2), (T3 P3));
    };
    (@step ; ($T:ident $P:ident) $(, ($rT:ident $rP:ident))*) => {
        generate_dod_tasks!(@branch [ (Mut $T $P) ] ; $(($rT $rP)),*);
        generate_dod_tasks!(@branch [ (Ref $T $P) ] ; $(($rT $rP)),*);
    };
    (@branch [$($acc:tt)+] ; ) => {
        impl_dod_task_and_borrow!($($acc)+);
    };
    (@branch [$($acc:tt)+] ; ($T:ident $P:ident) $(, ($rT:ident $rP:ident))*) => {
        impl_dod_task_and_borrow!($($acc)+);
        generate_dod_tasks!(@branch [$($acc)+, (Mut $T $P)] ; $(($rT $rP)),*);
        generate_dod_tasks!(@branch [$($acc)+, (Ref $T $P)] ; $(($rT $rP)),*);
    };
}

generate_dod_tasks!();

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_asset::*;
    use rustc_hash::FxHashMap;
    use slotmap::{SecondaryMap, SlotMap};

    fn inner_update(
        k: Key,
        target: ViewMut<'_, TestFxHashMap>,
        deps: ViewRef<'_, (TestVec, TestSecondaryMap)>,
    ) {
        let fx = target.unpack();
        let (vec, sec) = deps.unpack();
        if !vec.is_empty() {
            fx.insert(k, sec[k] * 10.0);
        }
    }

    #[test]
    fn test_nested_context_run() {
        let mut cx = RootContext {
            slots: TestSlotMap(SlotMap::with_key()),
            mid: MidStore {
                leaf: LeafStore {
                    vec: TestVec(Vec::new()),
                    fx: TestFxHashMap(FxHashMap::default()),
                },
                sec: TestSecondaryMap(SecondaryMap::new()),
            },
        };

        // 3階層下まで貫通して初期化
        let k = cx.run(
            |target: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap)>| {
                let (slots, vec, sec) = target.unpack();
                let k = slots.insert(());
                vec.push(k);
                sec.insert(k, 5.0);
                k
            },
        );

        // for_each_visibility パターン（3引数 + ViewRef同士の TestVec 重複許可）
        cx.run(
            |outer_ref: ViewRef<'_, TestVec>,
             mut inner_mut: ViewMut<'_, TestFxHashMap>,
             inner_ref: ViewRef<'_, (TestVec, TestSecondaryMap)>| {
                for &_id in outer_ref.unpack().iter() {
                    inner_update(k, inner_mut.reborrow(), inner_ref);
                }
            },
        );

        // サブStore (LeafStore) ごと借用
        cx.run(|leaf_ref: ViewRef<'_, LeafStore>| {
            let leaf = leaf_ref.unpack();
            assert_eq!(leaf.fx[&k], 50.0);
        });
    }

    /*
    // ビルド時にコンパイルエラーになれば成功
    #[test]
    fn test_conflict_substore_and_leaf_must_fail() {
        let mut cx = RootContext {
            slots: TestSlotMap(SlotMap::with_key()),
            mid: MidStore {
                leaf: LeafStore {
                    vec: TestVec(Vec::new()),
                    fx: TestFxHashMap(FxHashMap::default()),
                },
                sec: TestSecondaryMap(SecondaryMap::new()),
            },
        };
        // MidStore を Mut で借りつつ、配下の TestFxHashMap を Ref で借りようとすると弾かれる
        cx.run(|_: ViewMut<'_, MidStore>, _: ViewRef<'_, TestFxHashMap>| {});
    }
     */

    fn direct_read(deps: ViewRef<'_, TestSecondaryMap>, k: Key) -> f32 {
        deps.unpack()[k]
    }

    #[test]
    fn test_direct_borrow() {
        let mut cx = RootContext {
            slots: TestSlotMap(SlotMap::with_key()),
            mid: MidStore {
                leaf: LeafStore {
                    vec: TestVec(Vec::new()),
                    fx: TestFxHashMap(FxHashMap::default()),
                },
                sec: TestSecondaryMap(SecondaryMap::new()),
            },
        };

        // 返り値型注釈だけで直接取り出し
        let init_view: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap)> = cx.borrow();
        let (slots, vec, sec) = init_view.unpack();
        let k = slots.insert(());
        vec.push(k);
        sec.insert(k, 42.0);
        // init_view の最後の使用が終わると NLL で cx の借用が即解除される

        // 関数引数に直接 cx.borrow() を渡す
        assert_eq!(direct_read(cx.borrow(), k), 42.0);

        // 3引数タプルで同時取り出し
        // 外側ループ内で早期returnや?も自由に書ける
        let (outer, mut fx_mut, sec_ref): (
            ViewRef<'_, TestVec>,
            ViewMut<'_, TestFxHashMap>,
            ViewRef<'_, TestSecondaryMap>,
        ) = cx.borrow();

        for &id in outer.unpack().iter() {
            fx_mut
                .reborrow()
                .unpack()
                .insert(id, sec_ref.unpack()[id] * 2.0);
        }

        let leaf: ViewRef<'_, LeafStore> = cx.borrow();
        assert_eq!(leaf.unpack().fx[&k], 84.0);
    }
}
