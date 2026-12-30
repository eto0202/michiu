use crate::{
    __private::{AccessNode, MutTarget, PhantomData, RefTarget},
    ViewMut, ViewRef,
};

// ============================================================================
// 任意階層 Store 借用 & 区間交差検証
//
// 各 Store に `SLOT_COUNT: usize`（配下の全スロット数の合計、最低 1 保証）を持たせる。
//
// フィールドやサブStoreを辿るパス Leaf / Step<FIELD_IDX, Tail> に応じて、コンパイル時に (BIT_OFFSET, BIT_LEN)（一次元上の開始位置と幅） を足し算で計算する。
//
// 競合チェックはビット配列ではなく区間交差判定（s1 < s2 + l2 && s2 < s1 + l1）で行う。
// （空 Store や opaque のみの Store でも `SLOT_COUNT >= 1` を保証することで、幅 0 による判定すり抜けを防ぐ）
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
//     physics: PhysicsStore, // Store の中に Store がある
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

// narrow や mixed_view の Idx<N> / ViewStep<K, Tail> と同じ役割の Store の構造体階層版
// 第2パラメータに Path 型を入れることで、直下に Pos があり、サブ Store 内にも別の Pos があるような Store でも、
// トレイト実装の重複を起こさず曖昧な参照を型推論エラーで弾ける。
/// 末端（その Store 自身、または直下のカラムフィールド）を指すパス。
pub struct Leaf;

/// `FIELD_IDX` 番目のサブ Store をさらに辿るパス。
pub struct Step<const FIELD_IDX: usize, Tail>(PhantomData<Tail>);

// Store から ViewMut<((Pos, Vel), Hp)> のようなネストタプルや View<(Mut<Pos>, Ref<Vel>)> を借りるとき、
// 各要素の区間を配列連結してフラットにするのは Stable Rust の const 評価では困難。
//
// そこで Group(&'static [RangeNode]) として配列のまま入れ子にしておき、
// 検証側の const fn が再帰で潜るという回避策（mixed_view.rs の AccessNode / PathTree と完全に同じ）。
//
/// Store 内の占有範囲を表すツリー。
///
/// Stable Rust の `const` 評価では可変長配列の連結が難しいため、
/// タプル要素の配列を `Group` で入れ子のまま保持し、検証側の `const fn` が再帰で潜って判定する。
#[derive(Copy, Clone)]
pub enum RangeNode {
    Span(usize, usize),
    Group(&'static [RangeNode]),
}

/// `ViewStoreExt::borrow_mut()` 単発呼び出し用のアダプター申請書。
///
/// `FetchMut` 自体は可変フラグを持たない `RANGES` しか持たないため、
/// `AccessNode::Group(M::RANGES, true)` に包んで共通の [`AssertNoConflict`] パイプラインに合流させる。
#[doc(hidden)]
pub struct BorrowMutSpec<M, Path>(PhantomData<(M, Path)>);

impl<Store, M, Path> BorrowAccessSpec<Store> for BorrowMutSpec<M, Path>
where
    M: FetchMut<Store, Path>,
{
    const ENTRIES: &'static [AccessNode] = &[AccessNode::Group(M::RANGES, true)];
}

/// Store 借用時のアクセス仕様（[`AccessNode`] の定数配列）を提供する申請書トレイト。
#[doc(hidden)]
pub trait BorrowAccessSpec<Store> {
    const ENTRIES: &'static [AccessNode];
}

/// Store 借用時のコンパイル時競合チェック（`Mut` 同士・`Mut` と `Ref` の区間交差検証）の起動装置。
#[doc(hidden)]
pub struct AssertNoConflict<Store, Spec: ?Sized>(PhantomData<(Store, Spec)>);

impl<Store, Spec: BorrowAccessSpec<Store> + ?Sized> AssertNoConflict<Store, Spec> {
    pub const OK: () = crate::mixed_view::assert_no_access_conflicts(Spec::ENTRIES);
}

/// 同じ可変グループ内の要素同士も再帰で衝突チェックする関数。
///
/// `let v: ViewMut<(Pos, Pos)> = store.borrow();` や `store.borrow_mut::<(Pos, Pos), _>()` のように、
/// 1つの可変ターゲット内部に同じカラムや親子衝突が含まれているケースを捕まえるために使用する。
///
/// 1. `AccessNode::Group(ranges, true)`（`Mut` 扱い）のとき、`assert_access_node_internal` から呼ばれる
/// 2. 例えば `(Pos, Pos)` なら `ranges` に `[Group(&[Span(0, 1)]), Group(&[Span(0, 1)])]` が入る
/// 3. `i=0` と `j=1` の `Group` 同士を比較し、奥の `Span(0, 1)` 同士の衝突を検知してコンパイルエラーで止める
/// 4. 一方 `ViewRef<(Pos, Pos)>` なら `is_mut = false` のためこの内部チェックはスキップされ問題なく通る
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

/// 2つの `RangeNode` スライス間に範囲の重なりがないことをコンパイル時に検証する。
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
            // run() / borrow() / borrow_mut() すべてから呼ばれる共通の区間交差アサーション
            assert!(
                !(s1 < s2 + l2 && s2 < s1 + l1),
                "Conflicting borrow detected in `run() / borrow() / borrow_mut()` ! A field or sub-store is borrowed mutably twice or both mutably and immutably."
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

/// `#[derive(ViewStore)]` または `impl_view_store!` が実装するマーカートレイト。
pub trait ViewStore: Sized {
    /// この Store 配下にある全スロット数の合計（ネストしたサブ Store 分も含む、最小 1 保証）。
    const SLOT_COUNT: usize;
}

/// `Self`（Store）から任意階層の `Col` へのポインタと占有範囲を取り出す。
///
/// # Safety
/// - `BIT_OFFSET` と `BIT_LEN` が `Self` のメモリ構造上の排他区間と一致していること。
/// - 中間サブ Store に対して `&mut` / `&` 参照を作らず、生ポインタのオフセット操作のみで行うこと。
pub unsafe trait BorrowStoreCol<Col, Path> {
    const BIT_OFFSET: usize;
    const BIT_LEN: usize;

    /// Store の不変ポインタから対象カラムの `*const Col` を取得する。
    ///
    /// `ViewStoreExt::borrow_ref(&self)` のように `&Self`（`SharedReadOnly`）起点の経路で
    /// `addr_of_mut!`（`SharedReadWrite` retag）を踏まないための読み取り専用ルート。
    ///
    /// # Safety
    /// `store` は有効な `*const Self` であること。中間フィールドに `&` / `&mut` を作らずポインタのみ計算すること。
    unsafe fn col_const_ptr(store: *const Self) -> *const Col;

    // たとえば `world` から `world.physics.pos` のポインタを取るとき、以下のようなコードを書くと未定義動作になる。
    //
    // ```ignore
    // let phys_mut: &mut PhysicsStore = &mut (*store).physics;
    // let pos_ptr = &raw mut phys_mut.pos;
    // ```
    //
    // `&mut PhysicsStore` を作った瞬間、Rust のメモリ規約（Stacked Borrows）上、
    // `PhysicsStore` 全体が独占され他のポインタは無効という宣言になってしまう。
    // そうすると、隣の `vel` のポインタも同時に取り出して使おうとした瞬間に未定義動作になる。
    //
    // そのため、途中を絶対に `&mut` にせず、`addr_of_mut!((*store).physics)`（`&raw mut`）のように
    // 生ポインタのオフセット計算だけで目的のフィールドまで直行する必要がある。

    /// Store の可変ポインタから対象カラムの `*mut Col` を取得する。
    ///
    /// # Safety
    /// `store` は有効な `*mut Self` であること。中間フィールドに `&mut` を作らずポインタのみ計算すること。
    unsafe fn col_ptr(store: *mut Self) -> *mut Col;
}

/// `Store` から `Self`（`RefTarget`）を読み取り専用ポインタ群として取り出すトレイト。
pub trait FetchRef<Store, Paths>: RefTarget {
    const RANGES: &'static [RangeNode];

    /// # Safety
    /// `store` は有効な `*const Store` であること。
    unsafe fn fetch_ref_ptrs(store: *const Store) -> Self::ConstPtrs;
}

/// `Store` から `Self`（`MutTarget`）を可変ポインタ群として取り出すトレイト。
pub trait FetchMut<Store, Paths>: MutTarget {
    const RANGES: &'static [RangeNode];

    /// # Safety
    /// `store` は有効な `*mut Store` であり、`AssertNoConflict` による検証を通過していること。
    unsafe fn fetch_mut_ptrs(store: *mut Store) -> Self::MutPtrs;
}

// () 空タプル用
impl<Store> FetchRef<Store, ()> for () {
    const RANGES: &'static [RangeNode] = &[];
    #[inline(always)]
    unsafe fn fetch_ref_ptrs(_: *const Store) -> Self::ConstPtrs {}
}

impl<Store> FetchMut<Store, ()> for () {
    const RANGES: &'static [RangeNode] = &[];
    #[inline(always)]
    unsafe fn fetch_mut_ptrs(_: *mut Store) -> Self::MutPtrs {}
}

// ============================================================================
// run() / borrow() 用タスク・出力トレイト（複数 ViewMut / ViewRef / View 同時受け取り）
// ============================================================================

/// `Store` から 1〜6 個の `ViewMut` / `ViewRef` / `View` を切り出して実行できる関数・クロージャのトレイト。
pub trait Task<Store, Marker, Paths, Out> {
    /// コンパイル時競合チェックに使うアクセス仕様型。
    type Spec: BorrowAccessSpec<Store>;

    /// `store` から必要なポインタを切り出して `self` を実行する。
    ///
    /// # Safety
    /// 呼び出し元（[`ViewStoreExt::run`]）で `AssertNoConflict::<Store, Self::Spec>::OK` が評価されていること。。
    unsafe fn execute(&mut self, store: &mut Store) -> Out;
}

/// `Store::borrow()` の戻り値型（`ViewMut` / `ViewRef` / `View` またはそのタプル）を表すトレイト。
pub trait BorrowOutput<'a, Store, Paths>: Sized {
    /// コンパイル時競合チェックに使うアクセス仕様型。
    type Spec: BorrowAccessSpec<Store>;

    /// `store` ポインタから出力タプルを構築する。
    ///
    /// # Safety
    /// 呼び出し元（[`ViewStoreExt::borrow`]）で `AssertNoConflict::<Store, Self::Spec>::OK` が評価されていること。
    unsafe fn fetch_output(store: *mut Store) -> Self;
}

// ============================================================================
// ユーザー向け ViewStoreExt トレイト
// ============================================================================

/// [`ViewStore`] を実装した構造体に対して、`run` / `borrow` / `borrow_ref` / `borrow_mut` を提供する拡張トレイト。
pub trait ViewStoreExt: ViewStore {
    /// クロージャや関数に分割借用した View 群（1〜6個、`ViewMut`/`ViewRef`/`View` 混在可）を渡して実行する。
    ///
    /// 競合する可変借用やサブ Store との親子衝突がある場合はコンパイルエラーになる。
    #[inline(always)]
    fn run<F, Marker, Paths, Out>(&mut self, mut f: F) -> Out
    where
        F: Task<Self, Marker, Paths, Out>,
    {
        let () = AssertNoConflict::<Self, F::Spec>::OK;
        unsafe { f.execute(self) }
    }

    /// 戻り値の型推論を使って、分割借用した View（`ViewMut` / `ViewRef` / `View` またはそのタプル）を直接取り出す。
    ///
    /// 競合する可変借用やサブ Store との親子衝突がある場合はコンパイルエラーになる。
    #[inline(always)]
    #[must_use]
    fn borrow<'a, Out, Paths>(&'a mut self) -> Out
    where
        Out: BorrowOutput<'a, Self, Paths>,
    {
        let () = AssertNoConflict::<Self, Out::Spec>::OK;
        unsafe { Out::fetch_output(core::ptr::from_mut(self)) }
    }

    /// 単体カラム（またはタプル）を [`ViewRef`] として直接取得する。
    ///
    /// 読み取り専用のため `&self`（不変参照）のまま呼び出せ、同じカラムを複数回指定しても許可される。
    #[inline(always)]
    #[must_use]
    fn borrow_ref<R, Path>(&self) -> ViewRef<'_, R>
    where
        R: FetchRef<Self, Path>,
    {
        unsafe { ViewRef::from_ptrs(R::fetch_ref_ptrs(core::ptr::from_ref(self))) }
    }

    /// 単体カラム（またはタプル）を [`ViewMut`] として直接取得する。
    ///
    /// タプル内に重複やサブ Store 間の親子競合がある場合はコンパイルエラーになる。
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
