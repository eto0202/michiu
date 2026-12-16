use crate::__private::{MutTarget, PhantomData, RefTarget};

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
    #[must_use]
    fn borrow<'a, Out, Marker, Paths>(&'a mut self) -> Out
    where
        Out: DodBorrowOutput<'a, Self, Marker, Paths>,
    {
        let () = AssertNoConflict::<Self, Out::Spec>::OK;
        unsafe { Out::fetch_output(std::ptr::from_mut(self)) }
    }
}

impl<S: DodStore> DodStoreExt for S {}
