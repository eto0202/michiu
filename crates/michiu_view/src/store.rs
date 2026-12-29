use crate::{
    __private::{AccessNode, MutTarget, PhantomData, RefTarget},
    ViewMut, ViewRef,
};

// ============================================================================
// 任意階層 Store 借用 & 区間交差検証
//
// 各Storeに SLOT_COUNT: usize（配下の全スロット数の合計）を持たせる。
//
// フィールドやサブStoreを辿るパス Leaf / Step<FIELD_IDX, Tail> に応じて、コンパイル時に (BIT_OFFSET, BIT_LEN)（一次元上の開始位置と幅） を足し算で計算する。
//
// 競合チェックはビット配列ではなく区間交差判定（s1 < s2 + l2 && s2 < s1 + l1）で行う。
//
// たとえば以下のような入れ子の Store があったとする。
//
// ```ignore
// struct PhysicsStore {
//     pos: Vec<Pos>,
//     vel: Vec<Vel>,
// }
//
// struct WorldStore {
//     physics: PhysicsStore, // tore の中に Store がある
//     hp: Vec<Hp>,
// }
// ```
//
// このとき、`world.run(...)` では
// - `physics` の中の `Vec<Pos>` だけを借りられる
// - `PhysicsStore` 全体を丸ごと借りられる
// - `hp` と `pos` を同時に借りられる
//
// もし単なる番号 (0, 1, 2) だと、`PhysicsStore` 全体とその中身の `Vec<Pos>` が親子関係で被っていることを判定できない。
//
// そこで、各 Store に配下の全フィールド数 `SLOT_COUNT` を持たせて1本の数直線に割り振ります。
//
// - `WorldStore` (全体: 幅 3) -> `[0, 3)`
//   - `physics`: `PhysicsStore` (幅 2) -> `[0, 2)`
//     - `pos`: `Vec<Pos>` (幅 1) -> `[0, 1)`
//     - `vel`: `Vec<Vel>` (幅 1) -> `[1, 2)`
//   - `hp`: `Vec<Hp>` (幅 1) -> `[2, 3)`
//
// こうすると、2つの区間 `[s1, s1 + l1)` と `[s2, s2 + l2)` が重なるかどうかが以下の数式で判定できる。
//
// `s1 < s2 + l2 && s2 < s1 + l1`
//
// - `PhysicsStore` と `Vec<Pos>` を同時に借りようとすると `0 < 1 && 0 < 2` が真のためコンパイルエラー
// - `PhysicsStore` と `Vec<Hp>` なら `2 < 2` が偽のため問題なし
// ============================================================================

// ============================================================================
// Store の中から目的のカラムまで辿る型レベルのパス
// - 直下のカラムや自分自身なら `Leaf`
// - 0 番目のサブ Store physics の奥にある `pos` なら `Step<0, Leaf>`
// - さらにその奥なら `Step<0, Step<1, Leaf>>`
//
// という形でコンパイラが `_` からパスを推論。
//
// そして `BorrowStoreCol` が、そのパスを辿った先の `BIT_OFFSET`（開始位置）と `BIT_LEN`（幅）をコンパイル時に足し算で計算する。
// ============================================================================

/// 末端（そのStore自身、または直下のカラムフィールド）を指すパス
pub struct Leaf;
/// `FIELD_IDX` 番目のサブStoreをさらに辿るパス
pub struct Step<const FIELD_IDX: usize, Tail>(PhantomData<Tail>);

/// 区間表現のツリー
/// Stable Rust で配列長を固定せずにネストタプルや () を扱うため
///
/// 連結できないならそのまま入れ子の配列にして、チェックする関数側で再帰的に潜って調べればいいじゃん。
#[derive(Copy, Clone)]
pub enum RangeNode {
    Span(usize, usize),
    Group(&'static [RangeNode]),
}

/// コンパイル時競合チェック
/// `Mut` 同士、または `Mut` と `Ref` の区間が重なっていたら panic
#[doc(hidden)]
pub(crate) const fn assert_no_borrow_conflicts(entries: &[(&'static [RangeNode], bool)]) {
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

/// `assert_group_internal_disjoint`:
///
/// 同じグループ内の要素同士も再帰で衝突チェックする関数。
///
/// `let v: ViewMut<(Pos, Pos)> = store.borrow();` のように1つの `ViewMut` タプルの中に同じ要素を2つ入れてしまったときを捕まえるため。
///
/// 1: `ViewMut<(Pos, Pos)>` なので `mut_a = true` になる
///
/// 2: `ENTRIES` には [Group(&[Span(0,` 1)]), Group(&[Span(0, 1)])]` が入る
///
/// 3: `assert_group_internal_disjoint` がグループ内の `i=0` と `j=1` の `Group` 同士を比較し、奥の `Span(0, 1)` 同士の衝突を検知してコンパイルエラーで止める
///
/// 4: `ViewRef<(Pos, Pos)>` なら `mut_a = false` なので内部チェックはスキップされ問題なく通る
#[doc(hidden)]
pub const fn assert_group_internal_disjoint(nodes: &[RangeNode]) {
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
pub const fn assert_groups_disjoint(a: &[RangeNode], b: &[RangeNode]) {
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
                "Conflicting borrow detected in ViewStore::run()! A field or sub-store is borrowed mutably twice or both mutably and immutably."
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

/// `#[derive(ViewStore)]` が実装するマーカートレイト。
pub trait ViewStore: Sized {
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
    // たとえば `world` から `world.physics.pos` のポインタを取るとき、以下のようなコードを書くと未定義動作になる。
    //
    // ```
    // let phys_mut: &mut PhysicsStore = &mut (*store).physics;
    // let pos_ptr = &raw mut phys_mut.pos;
    // ```
    //
    // `&mut PhysicsStore` を作った瞬間、Rust のメモリ規約上、
    // `PhysicsStore` 全体が独占され他のポインタは無効という宣言になってしまう。
    //
    // そうすると、隣の `vel` のポインタも同時に取り出して使おうとした瞬間に未定義動作になる。
    //
    // そのため、途中を絶対に `&mut` にせず、`&raw mut (*store).physics` のように、
    // 生ポインタのオフセット計算だけで目的のフィールドまで直行する必要がある。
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

#[doc(hidden)]
pub struct BorrowMutSpec<M, Path>(PhantomData<(M, Path)>);

impl<Store, M, Path> BorrowAccessSpec<Store> for BorrowMutSpec<M, Path>
where
    M: FetchMut<Store, Path>,
{
    const ENTRIES: &'static [AccessNode] = &[AccessNode::Group(M::RANGES, true)];
}

// ============================================================================
// run() 用タスク実行トレイト（複数 ViewMut / ViewRef 同時受け取り）
// ============================================================================

#[doc(hidden)]
pub trait BorrowAccessSpec<Store> {
    const ENTRIES: &'static [AccessNode];
}

#[doc(hidden)]
pub struct AssertNoConflict<Store, Spec: ?Sized>(PhantomData<(Store, Spec)>);

impl<Store, Spec: BorrowAccessSpec<Store> + ?Sized> AssertNoConflict<Store, Spec> {
    pub const OK: () = crate::mixed_view::assert_no_access_conflicts(Spec::ENTRIES);
}

pub trait Task<Store, Marker, Paths, Out> {
    type Spec: BorrowAccessSpec<Store>;

    /// # Safety
    /// 呼び出し元（`ViewStoreRun::run`）で `AssertNoConflict::<Store, Self::Spec>::OK` が評価されていること。
    unsafe fn execute(&mut self, store: &mut Store) -> Out;
}

pub trait BorrowOutput<'a, Store, Marker, Paths>: Sized {
    type Spec: BorrowAccessSpec<Store>;

    /// # Safety
    /// 呼び出し元（`ViewStoreExt::borrow`）で `AssertNoConflict::<Store, Self::Spec>::OK` が評価されていること。
    unsafe fn fetch_output(store: *mut Store) -> Self;
}

// ============================================================================
// ユーザー向け ViewStoreExt トレイト
// ============================================================================

pub trait ViewStoreExt: ViewStore {
    /// クロージャや関数に分割借用した View 群を渡して実行する。
    #[inline(always)]
    fn run<F, Marker, Paths, Out>(&mut self, mut f: F) -> Out
    where
        F: Task<Self, Marker, Paths, Out>,
    {
        let () = AssertNoConflict::<Self, F::Spec>::OK;
        unsafe { f.execute(self) }
    }

    /// 戻り値の型推論を使って、分割借用した View（またはそのタプル）を直接取り出す。
    #[inline(always)]
    #[must_use]
    fn borrow<'a, Out, Marker, Paths>(&'a mut self) -> Out
    where
        Out: BorrowOutput<'a, Self, Marker, Paths>,
    {
        let () = AssertNoConflict::<Self, Out::Spec>::OK;
        unsafe { Out::fetch_output(std::ptr::from_mut(self)) }
    }

    /// 単体カラム（またはタプル）を `ViewRef` として直接取得する。
    /// 読み取り専用のため、`&self`（不変参照）のまま呼び出せる。
    #[inline(always)]
    #[must_use]
    fn borrow_ref<R, Path>(&self) -> ViewRef<'_, R>
    where
        R: FetchRef<Self, Path>,
    {
        unsafe { ViewRef::from_ptrs(R::fetch_ref_ptrs(core::ptr::from_ref(self).cast_mut())) }
    }

    /// 単体カラム（またはタプル）を `ViewMut` として直接取得する。
    /// タプル内に重複や親子Store間の競合がある場合はコンパイルエラーになる。
    #[inline(always)]
    #[must_use]
    fn borrow_mut<M, Path>(&mut self) -> ViewMut<'_, M>
    where
        M: FetchMut<Self, Path>,
    {
        let () = AssertNoConflict::<Self, BorrowMutSpec<M, Path>>::OK;
        unsafe { ViewMut::from_ptrs(M::fetch_mut_ptrs(core::ptr::from_mut(self))) }
    }
}

impl<S: ViewStore> ViewStoreExt for S {}
