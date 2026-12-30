use crate::{
    __private::{
        FetchMut, FetchRef, HasColMut, HasColRef, Idx, MutTarget, RangeNode, RefTarget, Sealed,
        ViewMut, ViewPair, ViewRef,
    },
    split::{AssertSplitValid, ViewSplitOutput, ViewTask},
};
use core::{
    marker::PhantomData,
    ops::{Deref, DerefMut},
};

#[cfg(feature = "visitor")]
use crate::__private::{TryVisitMutPtrs, TryVisitRefPtrs, VisitMutPtrs, VisitRefPtrs};
#[cfg(feature = "visitor")]
use core::ops::ControlFlow;

// ============================================================================
// マーカー型 & ViewTarget トレイト
//
// `ViewMut`（全部可変）と `ViewRef`（全部不変）を統一し、
// 1つの `View<'a, T>` 内に `Mut<T>` と `Ref<T>` を任意に混在・ネストさせるための基盤。
// ============================================================================

/// 可変借用を表すラッパーマーカー。`View<'a, (Mut<A>, Ref<B>)>` のように使用する。
///
/// 値を持たないマーカー型だが、`&mut T` と同じ `Send` / `Sync` 条件を持つため、
/// タプルで `Ref<U>` 等と組み合わせた際に `View` 全体のスレッド安全性が自動合成される。
pub struct Mut<T>(PhantomData<T>);

/// 不変借用を表すラッパーマーカー。`View<'a, (Mut<A>, Ref<B>)>` のように使用する。
///
/// 値を持たないマーカー型だが、`&T` と同じ `Send` / `Sync` 条件（`T: Sync`）を持つため、
/// タプルで `Mut<U>` 等と組み合わせた際に `View` 全体のスレッド安全性が自動合成される。
pub struct Ref<T>(PhantomData<T>);

// Mut<T> は &mut T と同じ条件（T: Send → Send, T: Sync -> Sync）。
// Ref<T> は &T と同じ条件（T: Sync → Send + Sync）。
//
// T = (Mut<A>, Ref<B>) のようなタプルを組んだとき、トレイト推論がタプル全体を A: Send && B: Sync のときだけ Send と合成してくれる。
// View 側は単に T: Send / T: Sync を要求するだけで、混在ビューのスレッド安全性が正しく導出される。
unsafe impl<T: Send> Send for Mut<T> {}
unsafe impl<T: Sync> Sync for Mut<T> {}
unsafe impl<T: Sync> Send for Ref<T> {}
unsafe impl<T: Sync> Sync for Ref<T> {}

impl<T> Sealed for Mut<T> {}
impl<T> Sealed for Ref<T> {}

/// `View<'a, T>` の型パラメータとして指定可能なターゲット。
///
/// `Mut<T>`・`Ref<T>`・`()`・タプル・[`ViewPair`] に対して実装される。
///
/// | `T`（論理上の型） | `T::Ptrs`（内部ポインタ） | `T::Refs<'a>`（表に出る参照） |
/// | :---: | :---: | :---: |
/// | `Mut<Pos>` | `*mut Pos` | `&'a mut Pos` |
/// | `Ref<Vel>` | `*const Vel` | `&'a Vel` |
/// | `(Mut<Pos>, Ref<Vel>)` | `(*mut Pos, *const Vel)` | `(&'a mut Pos, &'a Vel)` |
/// | `()`（空タプル） | `()` | `()` |
///
/// # Safety
/// ポインタ変換が有効であり、各要素の借用規約（`Mut` は排他、`Ref` は共有）を破らないこと。
pub unsafe trait ViewTarget: Sized + Sealed {
    /// 内部で保持する生ポインタ（またはその入れ子タプル）。ライフタイムを持たない。
    type Ptrs: Copy;
    /// `unpack()` で返される実際の参照（またはそのタプル）。
    type Refs<'a>
    where
        Self: 'a;

    /// 内部ポインタ群を実際の参照群へ変換する。
    ///
    /// # Safety
    /// 渡されるポインタ群が有効であり、`'a` の期間中それぞれの借用規約を満たすこと。
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::Ptrs) -> Self::Refs<'a>;

    /// 参照群を内部ポインタ群へ変換する。
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::Ptrs;
}

unsafe impl ViewTarget for () {
    type Ptrs = ();
    type Refs<'a>
        = ()
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>((): Self::Ptrs) -> Self::Refs<'a> {}
    #[inline(always)]
    fn refs_to_ptrs((): Self::Refs<'_>) -> Self::Ptrs {}
}

unsafe impl<T: MutTarget> ViewTarget for Mut<T> {
    type Ptrs = T::MutPtrs;
    type Refs<'a>
        = T::MutRefs<'a>
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::Ptrs) -> Self::Refs<'a> {
        unsafe { T::ptrs_to_mut_refs(ptrs) }
    }

    #[inline(always)]
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::Ptrs {
        T::mut_refs_to_ptrs(refs)
    }
}

unsafe impl<T: RefTarget> ViewTarget for Ref<T> {
    type Ptrs = T::ConstPtrs;
    type Refs<'a>
        = T::Refs<'a>
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::Ptrs) -> Self::Refs<'a> {
        unsafe { T::ptrs_to_refs(ptrs) }
    }

    #[inline(always)]
    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::Ptrs {
        T::refs_to_ptrs(refs)
    }
}

// ============================================================================
// 2. View<'a, T> 本体 & 基本メソッド
// ============================================================================

/// 可変（`Mut<T>`）と読み取り専用（`Ref<T>`）を混在させられる複合ビュー。
///
/// 中身はライフタイムを持たない生ポインタのタプル `T::Ptrs` として保持し、
/// ライフタイム `'a` と型 `T` の変性管理は `PhantomData<&'a mut T>` に委ねている
/// （`'a` に対して共変、`T` に対して不変、かつ非 `Copy`）。
///
/// `T` がネストしたタプルや [`ViewPair`] であっても、コンパイル時のパス解決（[`ViewStep`]）と
/// アクセスツリー検証（[`PathAccessNode`]）によって安全に絞り込み・分割・結合が行える。
#[must_use]
pub struct View<'a, T: ViewTarget> {
    pub(crate) ptrs: T::Ptrs,
    // T の中に Mut<...> が混ざり得るため、
    // View は Copy にできず、かつ型 T に対して不変（T 内のライフタイムが勝手に縮まないようにするため）。
    //
    // T = Ref<A> 単体のときは実質 &'a A だけど、
    // ViewRef<'a, A> との相互変換（into_view_ref / as_view_ref）が用意されているため問題なし。
    _marker: PhantomData<&'a mut T>,
}

// `Mut<T>` / `Ref<T>` / `ViewPair` 側でそれぞれ適切な Send / Sync ルールが定義されているため、
// タプルを含めた複合ターゲット `T` のスレッド安全性が自動で合成される。
unsafe impl<T: ViewTarget + Send> Send for View<'_, T> {}
unsafe impl<T: ViewTarget + Sync> Sync for View<'_, T> {}

impl<'a, T: ViewTarget> View<'a, T> {
    /// 参照（または参照タプル）から `View` を構築する。
    #[inline(always)]
    pub fn new(refs: T::Refs<'a>) -> Self {
        Self {
            ptrs: T::refs_to_ptrs(refs),
            _marker: PhantomData,
        }
    }

    /// 内部ポインタ群から `View` を構築する。
    ///
    /// # Safety
    /// ポインタ群が `'a` の間有効であり、各 `Mut`/`Ref` 規約を満たしていること。
    #[inline(always)]
    pub unsafe fn from_ptrs(ptrs: T::Ptrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// 内部で保持している生ポインタ群のコピーを取り出す（内部・マクロ用）。
    #[inline(always)]
    pub fn as_ptrs(&self) -> T::Ptrs {
        self.ptrs
    }

    /// 通常の参照（または参照タプル）へ消費して展開する。
    #[inline(always)]
    pub fn unpack(self) -> T::Refs<'a> {
        unsafe { T::ptrs_to_refs(self.ptrs) }
    }

    /// 消費せずに短いライフタイムで再借用する。
    ///
    /// 返り値の `View<'_, T>` が生きている間は元の `View` が借用ロックされるため排他性が維持される。
    #[inline(always)]
    pub fn reborrow(&mut self) -> View<'_, T> {
        View {
            ptrs: self.ptrs,
            _marker: PhantomData,
        }
    }
}

// ============================================================================
// 単体ラップ時の Deref / DerefMut & From
// ============================================================================

#[cfg(feature = "from_deref")]
impl<T: MutTarget<MutPtrs = *mut T>> Deref for View<'_, Mut<T>> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.ptrs.cast_const() }
    }
}

#[cfg(feature = "from_deref_mut")]
impl<T: MutTarget<MutPtrs = *mut T>> DerefMut for View<'_, Mut<T>> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.ptrs }
    }
}

#[cfg(feature = "from_deref")]
impl<T: RefTarget<ConstPtrs = *const T>> Deref for View<'_, Ref<T>> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.ptrs }
    }
}

impl<'a, T: MutTarget<MutPtrs = *mut T>> From<&'a mut T> for View<'a, Mut<T>>
where
    T: MutTarget<MutRefs<'a> = &'a mut T>,
{
    #[inline(always)]
    fn from(r: &'a mut T) -> Self {
        Self::new(r)
    }
}

impl<'a, T: RefTarget<ConstPtrs = *const T>> From<&'a T> for View<'a, Ref<T>>
where
    T: RefTarget<Refs<'a> = &'a T>,
{
    #[inline(always)]
    fn from(r: &'a T) -> Self {
        Self::new(r)
    }
}

// ============================================================================
// ViewMut / ViewRef と View の相互変換
// ============================================================================

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// `ViewMut` を消費して `View<'a, Mut<T>>` へ変換する（元の寿命 `'a` を維持）。
    #[inline(always)]
    pub fn into_view(self) -> View<'a, Mut<T>> {
        unsafe { View::from_ptrs(self.ptrs) }
    }

    /// `ViewMut` を消費せずに一時的な `View<'_, Mut<T>>` として再借用する。
    #[inline(always)]
    pub fn as_view(&mut self) -> View<'_, Mut<T>> {
        unsafe { View::from_ptrs(self.ptrs) }
    }
}

impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// `ViewRef` を `View<'a, Ref<T>>` へ変換する。
    #[inline(always)]
    pub fn into_view(self) -> View<'a, Ref<T>> {
        unsafe { View::from_ptrs(self.ptrs) }
    }

    /// `ViewRef` を `View<'a, Ref<T>>` としてコピー変換する（`ViewRef` は `Copy` のため元変数も残る）。
    #[inline(always)]
    pub fn as_view(self) -> View<'a, Ref<T>> {
        unsafe { View::from_ptrs(self.ptrs) }
    }
}

impl<'a, T: MutTarget> View<'a, Mut<T>> {
    /// `View<'a, Mut<T>>` を消費して `ViewMut<'a, T>` へ変換する。
    #[inline(always)]
    pub fn into_view_mut(self) -> ViewMut<'a, T> {
        unsafe { ViewMut::from_ptrs(self.ptrs) }
    }

    /// `View<'_, Mut<T>>` を消費せずに一時的な `ViewMut<'_, T>` として再借用する。
    #[inline(always)]
    pub fn as_view_mut(&mut self) -> ViewMut<'_, T> {
        unsafe { ViewMut::from_ptrs(self.ptrs) }
    }

    /// `View<'_, Mut<T>>` を一時的に読み取り専用の `ViewRef<'_, T>` として借用する。
    #[inline(always)]
    pub fn as_view_ref(&self) -> ViewRef<'_, T> {
        unsafe { ViewRef::from_ptrs(T::mut_to_const_ptrs(self.ptrs)) }
    }
}

impl<'a, T: RefTarget> View<'a, Ref<T>> {
    /// `View<'a, Ref<T>>` を `ViewRef<'a, T>` へ変換する。
    #[inline(always)]
    pub fn into_view_ref(self) -> ViewRef<'a, T> {
        unsafe { ViewRef::from_ptrs(self.ptrs) }
    }

    /// `View<'a, Ref<T>>` を `ViewRef<'a, T>` として借用する（`Ref<T>` のみのため元の寿命 `'a` を維持可能）。
    #[inline(always)]
    pub fn as_view_ref(&self) -> ViewRef<'a, T> {
        unsafe { ViewRef::from_ptrs(self.ptrs) }
    }
}

impl<'a, T: MutTarget> From<ViewMut<'a, T>> for View<'a, Mut<T>> {
    #[inline(always)]
    fn from(v: ViewMut<'a, T>) -> Self {
        v.into_view()
    }
}

impl<'a, T: RefTarget> From<ViewRef<'a, T>> for View<'a, Ref<T>> {
    #[inline(always)]
    fn from(v: ViewRef<'a, T>) -> Self {
        v.into_view()
    }
}

impl<'a, T: MutTarget> From<View<'a, Mut<T>>> for ViewMut<'a, T> {
    #[inline(always)]
    fn from(v: View<'a, Mut<T>>) -> Self {
        v.into_view_mut()
    }
}

impl<'a, T: RefTarget> From<View<'a, Ref<T>>> for ViewRef<'a, T> {
    #[inline(always)]
    fn from(v: View<'a, Ref<T>>) -> Self {
        v.into_view_ref()
    }
}

// ============================================================================
// タプルの要素数が何個でも View::from((&mut a, &b)) の型推論が効くようにするためのトレイト
// ============================================================================

/// 混在参照タプル `(&mut a, &b, ...)` から `View::from(...)` を型推論させるための要素変換トレイト。
///
/// 要素ごとに `&'a mut T` -> `Mut<T>`、`&'a T` -> `Ref<T>` へ正規化することで、
/// タプルの各サイズにつき 2のN乗通りの `From` を生成せず1パターンの実装で済むようにしている。
pub trait IntoViewElem<'a> {
    /// 変換後の `ViewTarget`（`Mut<T>` または `Ref<T>`）。
    type Target: ViewTarget;
    /// 参照を生ポインタへ変換する。
    fn into_view_ptr(self) -> <Self::Target as ViewTarget>::Ptrs;
}

impl<'a, T: MutTarget<MutPtrs = *mut T>> IntoViewElem<'a> for &'a mut T {
    type Target = Mut<T>;
    #[inline(always)]
    fn into_view_ptr(self) -> *mut T {
        ::core::ptr::from_mut(self)
    }
}

impl<'a, T: RefTarget<ConstPtrs = *const T>> IntoViewElem<'a> for &'a T {
    type Target = Ref<T>;
    #[inline(always)]
    fn into_view_ptr(self) -> *const T {
        ::core::ptr::from_ref(self)
    }
}

// ============================================================================
// Visitor 連携（View 上での一括処理）
// ============================================================================

#[cfg(feature = "visitor")]
impl<T: ViewTarget> View<'_, T> {
    /// `View` 内の全要素（`Mut`・`Ref` 問わず）に対して読み取りビジターを適用する。
    ///
    /// `*mut` と `*const` の両方に `VisitRefPtrs` が実装されているため混在時でも走査可能。
    #[inline(always)]
    pub fn visit<V>(&self, visitor: &mut V)
    where
        T::Ptrs: VisitRefPtrs<V>,
        V: ?Sized,
    {
        unsafe { T::Ptrs::visit_ref_ptrs(self.ptrs, visitor) }
    }

    /// `View` 内の全要素に対して早期中断ありの読み取りビジターを適用する。
    #[inline(always)]
    pub fn try_visit<V, B>(&self, visitor: &mut V) -> ControlFlow<B>
    where
        T::Ptrs: TryVisitRefPtrs<V, B>,
        V: ?Sized,
    {
        unsafe { T::Ptrs::try_visit_ref_ptrs(self.ptrs, visitor) }
    }

    // Mut<A> の Ptrs は *mut A、Ref<B> の Ptrs は *const B 。
    //
    // VisitRefPtrs は *mut と *const の両方に実装されるのに対し、VisitMutPtrs は *mut にしか実装されない。
    //
    // 結果として、View 内に Ref<...> が1つでも含まれていると、
    // T::Ptrs: VisitMutPtrs<V> を満たさなくなり、コンパイル時に visit_mut を呼べなくなる。
    /// `View` 内の全要素（すべて `Mut` 要素である場合のみコンパイル通過）に対して可変ビジターを適用する。
    ///
    /// `*const` には `VisitMutPtrs` が実装されていないため、`Ref` が1つでも混ざっているとコンパイルエラーになる。
    #[inline(always)]
    pub fn visit_mut<V>(&mut self, visitor: &mut V)
    where
        T::Ptrs: VisitMutPtrs<V>,
        V: ?Sized,
    {
        unsafe { T::Ptrs::visit_mut_ptrs(self.ptrs, visitor) }
    }

    // visit_mut 同様
    /// `View` 内の全要素（すべて `Mut` である場合のみ）に対して早期中断ありの可変ビジターを適用する。
    #[inline(always)]
    pub fn try_visit_mut<V, B>(&mut self, visitor: &mut V) -> ControlFlow<B>
    where
        T::Ptrs: TryVisitMutPtrs<V, B>,
        V: ?Sized,
    {
        unsafe { T::Ptrs::try_visit_mut_ptrs(self.ptrs, visitor) }
    }
}

// ============================================================================
// Store からの FetchView & AccessNode 競合チェック
//
// assert_no_access_conflicts の流れ
//
// 1. 単体ノードの自己衝突チェック（`assert_access_node_internal`）
//
// Group(ranges, true)（つまり Mut<...>）のときだけ、assert_group_internal_disjoint(ranges) を走らせる。
// 例えば Mut<(Pos, SubStore)> のような1つの Mut の中での親子衝突や重複を弾く。
// Group(_, false)（Ref<...>）のときは内部チェックをスキップするため、Ref<(Pos, Pos)> のような不変重複は許可。
//
// 2. 別ノード間の衝突チェック（`assert_access_nodes_disjoint`）
//
// List がネストしていても再帰で展開し、すべての Group 同士のペアを比較。
// `if m1 || m2` -> どちらか一方でも Mut (true) なら区間交差をチェックし、両方 Ref (false) ならスキップする。
// ============================================================================

// Store から View<'a, (Mut<(A, B)>, (Ref<B>, Ref<C>))> のような複合ビューを借りるためのコンパイル時検証ツリー。
/// `Store` からの借用範囲を表すツリー（`View` の `Mut`/`Ref` 混在およびネスト構造対応）。
///
/// - `Group(ranges, true)`: 可変借用（`Mut`）。内部の `ranges` 同士、および他の全ノードとの交差を禁止する。
/// - `Group(ranges, false)`: 共有借用（`Ref`）。内部重複は許可し、`Mut` ノードとの交差のみを禁止する。
/// - `List(children)`: ネストしたタプル等を束ねる中間ノード。
#[derive(Copy, Clone)]
pub enum AccessNode {
    Group(&'static [RangeNode], bool), // (Store上の区間リスト, is_mut)
    List(&'static [AccessNode]),       // タプル等の再帰的な束
}

/// `Store` 借用時のコンパイル時競合チェック（`Mut` 同士・`Mut` と `Ref` の区間交差を弾く）。
#[doc(hidden)]
pub const fn assert_no_access_conflicts(entries: &[AccessNode]) {
    let mut i = 0;
    while i < entries.len() {
        assert_access_node_internal(entries[i]);
        let mut j = i + 1;
        while j < entries.len() {
            assert_access_nodes_disjoint(entries[i], entries[j]);
            j += 1;
        }
        i += 1;
    }
}

#[doc(hidden)]
const fn assert_access_node_internal(node: AccessNode) {
    match node {
        AccessNode::Group(ranges, is_mut) => {
            if is_mut {
                crate::store::assert_group_internal_disjoint(ranges);
            }
        }
        AccessNode::List(list) => {
            assert_no_access_conflicts(list);
        }
    }
}

#[doc(hidden)]
const fn assert_access_nodes_disjoint(a: AccessNode, b: AccessNode) {
    match (a, b) {
        (AccessNode::Group(r1, m1), AccessNode::Group(r2, m2)) => {
            // 少なくとも一方が Mut (true) の場合のみ範囲の交差をチェックする
            if m1 || m2 {
                crate::store::assert_groups_disjoint(r1, r2);
            }
        }
        (AccessNode::List(list), other) | (other, AccessNode::List(list)) => {
            let mut i = 0;
            while i < list.len() {
                assert_access_nodes_disjoint(list[i], other);
                i += 1;
            }
        }
    }
}

// ============================================================================
// Store から Mut/Ref 混在 View を引き抜く
//
// - AccessNode::Group(T::RANGES, true) <- Mut<T> 用（FetchMut に委譲して is_mut = true を付ける）
// - AccessNode::Group(T::RANGES, false) <- Ref<T> 用（FetchRef に委譲して is_mut = false を付ける）
// - AccessNode::List(&[...]) <- タプル用（generated 側で各要素の ACCESSES を束ねる）
//
// 1. コンパイル時に ACCESSES ツリーを assert_no_access_conflicts へ流し、
//    Mut（true）が絡む範囲交差だけを弾き、Ref（false）同士の重複は通す。
//
// 2. 実行時には fetch_view_ptrs(store) で各要素の fetch_mut_ptrs / fetch_ref_ptrs を呼び出してポインタタプルを組み立てる。
// ============================================================================

/// `Store` から `View<'_, Self>` を直接取り出すためのトレイト。
///
/// 単体の `Mut<T>` / `Ref<T>` は `FetchMut` / `FetchRef` に委譲し、
/// タプル実装（`generated/fetch_*.rs`）は `AccessNode::List` でツリーを組み立てる。
pub trait FetchView<Store, Paths>: ViewTarget {
    /// コンパイル時競合チェック用のアクセスツリー。
    const ACCESSES: &'static [AccessNode];

    /// `store` から `Self` に対応する生ポインタ群を取り出す。
    ///
    /// # Safety
    /// `store` は有効な `*mut Store` であり、`AssertNoConflict` による検証を通過していること。
    unsafe fn fetch_view_ptrs(store: *mut Store) -> Self::Ptrs;
}

impl<Store> FetchView<Store, ()> for () {
    const ACCESSES: &'static [AccessNode] = &[];
    #[inline(always)]
    unsafe fn fetch_view_ptrs(_: *mut Store) -> Self::Ptrs {}
}

impl<Store, T, P> FetchView<Store, P> for Mut<T>
where
    T: FetchMut<Store, P>,
{
    const ACCESSES: &'static [AccessNode] = &[AccessNode::Group(T::RANGES, true)];

    #[inline(always)]
    unsafe fn fetch_view_ptrs(store: *mut Store) -> Self::Ptrs {
        unsafe { T::fetch_mut_ptrs(store) }
    }
}

impl<Store, T, P> FetchView<Store, P> for Ref<T>
where
    T: FetchRef<Store, P>,
{
    const ACCESSES: &'static [AccessNode] = &[AccessNode::Group(T::RANGES, false)];

    #[inline(always)]
    unsafe fn fetch_view_ptrs(store: *mut Store) -> Self::Ptrs {
        unsafe { T::fetch_ref_ptrs(store.cast_const()) }
    }
}

// ============================================================================
// 階層パス解決 & View からの narrow / split_view / run
//
// - Idx<N> -> PathNode::Leaf(N)
// - ViewStep<0, Idx<1>> -> PathNode::Step(0, &PathNode::Leaf(1))（0番目の要素の中にある1番目）
// - ViewStep<1, ViewStep<0, Idx<2>>> → Step(1, &Step(0, &Leaf(2)))
//
// 大前提として、Store からの抽出と親 View からの抽出では住所の表現が異なる。
//
// - Store 内: フィールドのメモリ配置区間（RangeNode）
// - View 内: タプルや ViewPair がネストした木構造における、何番目の枝の奥かという経路（PathNode）
// ============================================================================

/// ネスト可能なビュー内のフィールド位置を表す単方向パス（コンパイル時リンクリスト）。
///
/// - `Leaf(N)`: 現在の階層（または `Mut<T>`/`Ref<T>` 内）の `N` 番目
/// - `Step(K, tail)`: `K` 番目の要素の内部 `tail` へ潜る（定数プロモーションにより `'static` 参照で連鎖）
#[derive(Copy, Clone)]
pub enum PathNode {
    Leaf(usize),
    Step(usize, &'static PathNode),
}

/// 抽出対象（単体パスまたはネストタプル）全体の座標を表す木構造。
#[derive(Copy, Clone)]
pub enum PathTree {
    Node(&'static PathNode),
    List(&'static [PathTree]),
}

/// ビュータプル（または [`ViewPair`]）の `K` 番目要素の内部 `Tail` を指すパス型。
pub struct ViewStep<const K: usize, Tail>(PhantomData<Tail>);

// ============================================================================
// View の木構造内の住所を解決・検証
//
// 1. ViewPath（1本の住所: 型パス -> 定数 PathNode）
//
// 型として推論された 1要素への経路（Idx<N> や ViewStep<K, Tail>） を、コンパイル時定数 const PATH: PathNode に変換。
// - Idx<2> -> PathNode::Leaf(2)（この階層の2番目）
// - ViewStep<0, Idx<2>> -> PathNode::Step(0, &PathNode::Leaf(2))（0番目の中に潜って、その2番目）
//
// 2. ViewPathList（住所の束: タプル全体のパス -> 定数 PathTree 配列）
//
// narrow::<((Pos, Vel), Hp), _>() のように複数要素（ネスト可）を抜くときの型パス群 Indices を、const TREES: &'static [PathTree] に変換。
// - PathNode ではなく PathTree
//   - 抜きたいサブビューが ((Pos, Vel), Hp) のように入れ子タプルになる場合、Indices も ((Idx<0>, Idx<1>), ViewStep<1, Idx<0>>) のように入れ子になる。
//   - 末端のパス（Idx<N> や ViewStep）-> PathTree::Node(&PATH)
//   - タプル（generated 側で実装される）-> PathTree::List(&[...])
// と木構造で包むことで、どんなにネストしたタプルでも TREES 1つにまとめられる。
//
// 3. PathAccessNode（住所の束 +可変か不変か (bool)）
//
// ViewPathList が集めた住所（PathTree）に、 Mut (true) なのか Ref (false) なのかというアクセス権の情報を合体させた検証データ。
// - ViewPathList はどこを抜くかしか知らない。
//   - view.narrow::<(Ref<Pos>, Ref<Pos>), _>() -> 合法（Ref 同士）
//   - view.narrow::<(Mut<Pos>, Ref<Pos>), _>() -> 違法（Mut と Ref の競合）
// この2つはどちらも同じ Indices（同じ ViewPathList） になる。
// そのため、Group(TREES, true/false)を持つ PathAccessNode に変換してから assert_no_path_access_conflicts に渡すことで、初めて Mut/Ref のルールを反映した判定ができるようになる。
// ============================================================================

/// 1つのパス型（[`Idx<N>`] や [`ViewStep<K, Tail>`]）をコンパイル時定数 [`PathNode`] へ変換するトレイト。
pub trait ViewPath {
    const PATH: PathNode;
}

impl<const N: usize> ViewPath for Idx<N> {
    const PATH: PathNode = PathNode::Leaf(N);
}

// Rust の定数プロモーションを利用して、const コンテキストで無制限の深さの木構造パスを構築
impl<const K: usize, Tail: ViewPath> ViewPath for ViewStep<K, Tail> {
    const PATH: PathNode = PathNode::Step(K, &Tail::PATH);
}

/// 複数のパス型（単体・タプル・ネストタプル）を [`PathTree`] の配列へ変換するトレイト。
pub trait ViewPathList {
    const TREES: &'static [PathTree];
}

impl ViewPathList for () {
    const TREES: &'static [PathTree] = &[];
}

impl<const N: usize> ViewPathList for Idx<N> {
    const TREES: &'static [PathTree] = &[PathTree::Node(&<Self as ViewPath>::PATH)];
}

impl<const K: usize, Tail: ViewPath> ViewPathList for ViewStep<K, Tail> {
    const TREES: &'static [PathTree] = &[PathTree::Node(&<Self as ViewPath>::PATH)];
}

/// ネストした `View`（タプル・`ViewPair`）での競合検証に使うアクセスツリー。
///
/// `PathTree`（どこを抜くか）に `bool`（`Mut` か `Ref` か）のアクセス種別を組み合わせたもの。
#[derive(Copy, Clone)]
pub enum PathAccessNode {
    Group(&'static [PathTree], bool),
    List(&'static [PathAccessNode]),
}

/// `View::narrow` / `View::split_view` / `View::run` 用のコンパイル時競合チェック関数。
#[doc(hidden)]
pub const fn assert_no_path_access_conflicts(entries: &[PathAccessNode]) {
    let mut i = 0;
    while i < entries.len() {
        assert_path_access_internal(entries[i]);
        let mut j = i + 1;
        while j < entries.len() {
            assert_path_access_disjoint(entries[i], entries[j]);
            j += 1;
        }
        i += 1;
    }
}

#[doc(hidden)]
const fn assert_path_access_internal(node: PathAccessNode) {
    match node {
        PathAccessNode::Group(trees, is_mut) => {
            if is_mut {
                assert_path_list_internal_disjoint(trees);
            }
        }
        PathAccessNode::List(list) => {
            assert_no_path_access_conflicts(list);
        }
    }
}

#[doc(hidden)]
const fn assert_path_access_disjoint(a: PathAccessNode, b: PathAccessNode) {
    match (a, b) {
        (PathAccessNode::Group(ta, ma), PathAccessNode::Group(tb, mb)) => {
            if ma || mb {
                let mut x = 0;
                while x < ta.len() {
                    let mut y = 0;
                    while y < tb.len() {
                        assert_path_trees_disjoint(ta[x], tb[y]);
                        y += 1;
                    }
                    x += 1;
                }
            }
        }
        (PathAccessNode::List(list), other) | (other, PathAccessNode::List(list)) => {
            let mut i = 0;
            while i < list.len() {
                assert_path_access_disjoint(list[i], other);
                i += 1;
            }
        }
    }
}

// Leaf(0) vs Leaf(0) -> 同じ要素なので衝突（true）
// Leaf(0) vs Step(0, Leaf(1)) -> 0番目の塊全体と0番目の塊の内部の1番目なので衝突（true）
// Step(0, Leaf(0)) vs Step(0, Leaf(1)) -> どちらも0番目の塊の中だが、末端が 0 と 1 で別なので非衝突（false）
/// 2つのパスが同一要素または親子包含関係で衝突するか判定する。
///
/// - `Leaf(0)` vs `Leaf(0)` -> 衝突
/// - `Leaf(0)` vs `Step(0, Leaf(1))` -> 0番目丸ごととその中身なので衝突（親子包含）
/// - `Step(0, Leaf(0))` vs `Step(0, Leaf(1))` -> 0番目内部の別要素なので非衝突
#[doc(hidden)]
const fn paths_conflict(a: &PathNode, b: &PathNode) -> bool {
    match (a, b) {
        (PathNode::Leaf(x), PathNode::Leaf(y)) => *x == *y,
        (PathNode::Leaf(x), PathNode::Step(y, _)) | (PathNode::Step(x, _), PathNode::Leaf(y)) => {
            *x == *y
        }
        (PathNode::Step(x, tx), PathNode::Step(y, ty)) => *x == *y && paths_conflict(tx, ty),
    }
}

#[doc(hidden)]
const fn assert_path_trees_disjoint(a: PathTree, b: PathTree) {
    match (a, b) {
        (PathTree::Node(pa), PathTree::Node(pb)) => {
            assert!(
                !paths_conflict(pa, pb),
                "Conflicting borrow detected in View::narrow() / View::split_view()!"
            );
        }
        (PathTree::List(list), other) | (other, PathTree::List(list)) => {
            let mut i = 0;
            while i < list.len() {
                assert_path_trees_disjoint(list[i], other);
                i += 1;
            }
        }
    }
}

#[doc(hidden)]
const fn assert_path_list_internal_disjoint(trees: &[PathTree]) {
    let mut i = 0;
    while i < trees.len() {
        if let PathTree::List(inner) = trees[i] {
            assert_path_list_internal_disjoint(inner);
        }
        let mut j = i + 1;
        while j < trees.len() {
            assert_path_trees_disjoint(trees[i], trees[j]);
            j += 1;
        }
        i += 1;
    }
}

// ============================================================================
// --- View ソースからのカラム抽出トレイト ---
// ============================================================================

/// 親ターゲット `Self`（`ViewTarget`）の `Path` の位置から、カラム `Col` への不変ポインタを取り出す。
pub trait HasViewRefCol<Col: RefTarget, Path>: ViewTarget {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn get_view_ref_ptrs(ptrs: Self::Ptrs) -> Col::ConstPtrs;
}

/// 親ターゲット `Self`（`ViewTarget`）の `Path` の位置から、カラム `Col` への可変ポインタを取り出す。
///
/// `Ref<T>` には実装されないため、読み取り専用の元ビューから可変抽出することは型レベルで禁止される。
pub trait HasViewMutCol<Col: MutTarget, Path>: ViewTarget + HasViewRefCol<Col, Path> {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn get_view_mut_ptrs(ptrs: Self::Ptrs) -> Col::MutPtrs;
}

impl<T, Col, I> HasViewRefCol<Col, I> for Mut<T>
where
    T: MutTarget + HasColRef<Col, I>,
    Col: RefTarget,
{
    #[inline(always)]
    unsafe fn get_view_ref_ptrs(ptrs: Self::Ptrs) -> Col::ConstPtrs {
        unsafe { T::get_ref_ptrs(T::mut_to_const_ptrs(ptrs)) }
    }
}

impl<T, Col, I> HasViewMutCol<Col, I> for Mut<T>
where
    T: MutTarget + HasColMut<Col, I>,
    Col: MutTarget,
{
    #[inline(always)]
    unsafe fn get_view_mut_ptrs(ptrs: Self::Ptrs) -> Col::MutPtrs {
        unsafe { T::get_mut_ptrs(ptrs) }
    }
}

impl<T, Col, I> HasViewRefCol<Col, I> for Ref<T>
where
    T: RefTarget + HasColRef<Col, I>,
    Col: RefTarget,
{
    #[inline(always)]
    unsafe fn get_view_ref_ptrs(ptrs: Self::Ptrs) -> Col::ConstPtrs {
        unsafe { T::get_ref_ptrs(ptrs) }
    }
}

/// 親 `From`（`ViewTarget`）からサブビュー `Self`（`RefTarget`）を読み取り専用として抜き出す。
pub trait ExtractRefFromView<From: ViewTarget, Indices>: RefTarget {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn extract_ref_from_view(ptrs: From::Ptrs) -> Self::ConstPtrs;
}

/// 親 `From`（`ViewTarget`）からサブビュー `Self`（`MutTarget`）を可変として抜き出す。
pub trait ExtractMutFromView<From: ViewTarget, Indices>: MutTarget {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn extract_mut_from_view(ptrs: From::Ptrs) -> Self::MutPtrs;
}

/// 親 `From`（`ViewTarget`）から複合サブビュー `Self`（`ViewTarget`）を抜き出す。
pub trait ExtractView<From: ViewTarget, Indices>: ViewTarget {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn extract_view_ptrs(ptrs: From::Ptrs) -> Self::Ptrs;
}

impl<From: ViewTarget> ExtractRefFromView<From, ()> for () {
    #[inline(always)]
    unsafe fn extract_ref_from_view(_: From::Ptrs) -> Self::ConstPtrs {}
}

impl<From: ViewTarget> ExtractMutFromView<From, ()> for () {
    #[inline(always)]
    unsafe fn extract_mut_from_view(_: From::Ptrs) -> Self::MutPtrs {}
}

impl<From: ViewTarget> ExtractView<From, ()> for () {
    #[inline(always)]
    unsafe fn extract_view_ptrs(_: From::Ptrs) -> Self::Ptrs {}
}

impl<From, Sub, I> ExtractView<From, I> for Mut<Sub>
where
    From: ViewTarget,
    Sub: ExtractMutFromView<From, I>,
{
    #[inline(always)]
    unsafe fn extract_view_ptrs(ptrs: From::Ptrs) -> Self::Ptrs {
        unsafe { Sub::extract_mut_from_view(ptrs) }
    }
}

impl<From, Sub, I> ExtractView<From, I> for Ref<Sub>
where
    From: ViewTarget,
    Sub: ExtractRefFromView<From, I>,
{
    #[inline(always)]
    unsafe fn extract_view_ptrs(ptrs: From::Ptrs) -> Self::Ptrs {
        unsafe { Sub::extract_ref_from_view(ptrs) }
    }
}

// ============================================================================
// --- View 上での narrow / narrow_mut / narrow_ref / split_view / run ---
//
// 1. ViewNarrowAccess<Indices> （narrow / into_narrow 用）
//
// View::narrow は返り値 Sub の中に Mut<A> と Ref<B> が混ざっているため、
// Sub 側の型と Indices（ViewPathList）を突き合わせて PathAccessNode を組み立てる役割を持つ。
//
// - Sub = Mut<A> なら PathAccessNode::Group(Indices::TREES, true) を生成
// - Sub = Ref<B> なら PathAccessNode::Group(Indices::TREES, false) を生成
// - Sub = (Mut<A>, Ref<B>)（generated 側のタプル実装）なら：Indices を (I0, I1) に分解し、
//   Mut<A> には I0 を、Ref<B> には I1 を割り当てて PathAccessNode::List(&[...]) に結合する。
//
// その上で、AssertViewNarrow::<Sub, Indices>::OK が assert_no_path_access_conflicts(Sub::ACCESS) を起動して検証する。
//
// 2. AssertViewNarrowValid<Indices> （narrow_mut 用）
//
// narrow_mut::<(Pos, Vel), _>() は返り値が ViewMut<'_, (Pos, Vel)> なので、ターゲット Sub に Mut/Ref の区別がない（全部可変前提）。
//
// PathAccessNode を組み立てる手間を省き、Indices（ViewPathList）から直接 Indices::TREES を取り出して
// assert_path_list_internal_disjoint でパスが1つでも重複・親子包含していたら即コンパイルエラーとチェックする。
//
// ## narrow 実行時の流れ
//
// 例えば view: View<(Mut<(Pos, Vel)>, Ref<Hp>)> から view.narrow::<(Mut<Vel>, Ref<Hp>, Ref<Hp>), _>() を呼ぶと、
// 以下のパイプラインが走る。
//
// 1. パス推論（HasViewMutCol / HasViewRefCol）
// - Mut<Vel> -> I0 = ViewStep<0, Idx<1>>
// - Ref<Hp> -> I1 = Idx<1>
// - Ref<Hp> -> I2 = Idx<1>
//
// 2. ViewPath -> ViewPathList
// - I0 が TREES = [Node(Step(0, Leaf(1)))] に
// - I1, I2 が TREES = [Node(Leaf(1))] に変換される
//
// 3. ViewNarrowAccess
// - Mut<Vel> と I0 -> Group([Step(0, Leaf(1))], true)
// - Ref<Hp> と I1 -> Group([Leaf(1)], false)
// - Ref<Hp> と I2 -> Group([Leaf(1)], false)
// - 全体 -> List([...])
//
// 4. AssertViewNarrow::OK
// - assert_no_path_access_conflicts が評価され、
//   - true 側（Step(0, Leaf(1))）と false 側（Leaf(1)）は衝突しない
//   - false 側同士の Leaf(1) と Leaf(1) は両方 false なのでスキップ
// - コンパイル通過。もし3番目が Mut<Hp> だった場合は true vs false で Leaf(1) == Leaf(1) が検知されてコンパイルエラーになる。。
// ============================================================================

/// 絞り込み先 `Self`（`Mut<Sub>`・`Ref<Sub>`・タプル）とパス群 `Indices` を結びつけて、
/// コンパイル時チェック用の [`PathAccessNode`] 配列を構築する申請書トレイト。
pub trait ViewNarrowAccess<Indices> {
    const ACCESS: &'static [PathAccessNode];
}

impl<Sub, Indices: ViewPathList> ViewNarrowAccess<Indices> for Mut<Sub>
where
    Sub: MutTarget,
{
    const ACCESS: &'static [PathAccessNode] = &[PathAccessNode::Group(Indices::TREES, true)];
}

impl<Sub, Indices: ViewPathList> ViewNarrowAccess<Indices> for Ref<Sub>
where
    Sub: RefTarget,
{
    const ACCESS: &'static [PathAccessNode] = &[PathAccessNode::Group(Indices::TREES, false)];
}

impl<Indices> ViewNarrowAccess<Indices> for () {
    const ACCESS: &'static [PathAccessNode] = &[];
}

// View::narrow / View::into_narrow 用
// 返り値は View<'_, Sub>（Mut と Ref が混在する）
// Mut 同士・Mut と Ref の衝突のみ禁止（Ref 同士はOK）
/// `View::narrow` / `View::into_narrow` 用のコンパイル時競合チェック起爆装置。
#[doc(hidden)]
pub struct AssertViewNarrow<Sub: ViewNarrowAccess<Indices>, Indices>(PhantomData<(Sub, Indices)>);

impl<Sub: ViewNarrowAccess<Indices>, Indices> AssertViewNarrow<Sub, Indices> {
    pub const OK: () = assert_no_path_access_conflicts(Sub::ACCESS);
}

// View::narrow_mut 用
// 返り値は ViewMut<'_, Sub>（100% すべて Mut）
// すべての抽出パス同士の衝突を無条件で禁止
/// `View::narrow_mut` 専用のコンパイル時競合チェック起爆装置。
///
/// 出力がすべて可変（`ViewMut`）であるため、`PathAccessNode` を経由せず
/// 直接 `Indices::TREES` 内の全パスが互いに素（重複・親子包含なし）であることを検証する。
#[doc(hidden)]
pub struct AssertViewNarrowValid<Indices: ViewPathList + ?Sized>(PhantomData<Indices>);

impl<Indices: ViewPathList + ?Sized> AssertViewNarrowValid<Indices> {
    pub const OK: () = assert_path_list_internal_disjoint(Indices::TREES);
}

// ============================================================================
// --- View<'a, T> のメソッド群（統一された ViewSplitOutput / ViewTask をそのまま呼ぶ） ---
// ============================================================================

impl<'a, T: ViewTarget> View<'a, T> {
    // 返り値も View（Mut と Ref 混在可）であるため、
    // ViewNarrowAccess により Mut 系と他すべて、 および Mut 内部の競合だけをチェック（Ref 同士は許可）。
    /// 親 `View` を消費せず、必要な部分だけの `View<'_, Sub>` を一時的に切り出す。
    ///
    /// `Mut` 同士または `Mut` と `Ref` が同じ要素（または親子包含パス）を指すとコンパイルエラーになる。
    #[inline(always)]
    pub fn narrow<Sub, Indices>(&mut self) -> View<'_, Sub>
    where
        Sub: ExtractView<T, Indices> + ViewNarrowAccess<Indices>,
    {
        let () = AssertViewNarrow::<Sub, Indices>::OK;
        unsafe { View::from_ptrs(Sub::extract_view_ptrs(self.ptrs)) }
    }

    // narrow 同様
    /// 親 `View` を消費して、元の長いライフタイム `'a` を維持したまま部分ビュー `View<'a, Sub>` を切り出す。
    #[inline(always)]
    pub fn into_narrow<Sub, Indices>(self) -> View<'a, Sub>
    where
        Sub: ExtractView<T, Indices> + ViewNarrowAccess<Indices>,
    {
        let () = AssertViewNarrow::<Sub, Indices>::OK;
        unsafe { View::from_ptrs(Sub::extract_view_ptrs(self.ptrs)) }
    }

    // 返り値が ViewMut<'_, Sub>（全部可変）なので、
    // AssertViewNarrowValid::<Indices>::OK で指定されたパス全体が互いに素であることをチェック。
    // Ref<T> には HasViewMutCol 自体が実装されていないため、読み取り専用カラムを Mut として抜こうとするとトレイト解決の段階で弾かれる。
    /// 親 `View` から必要な部分だけの可変ビュー `ViewMut<'_, Sub>` を一時的に切り出す。
    ///
    /// `Ref<...>` 要素を可変として抜き出そうとした場合や、重複・親子衝突がある場合はコンパイルエラーになる。
    #[inline(always)]
    #[must_use]
    pub fn narrow_mut<Sub, Indices>(&mut self) -> ViewMut<'_, Sub>
    where
        Sub: ExtractMutFromView<T, Indices>,
        Indices: ViewPathList,
    {
        let () = AssertViewNarrowValid::<Indices>::OK;
        unsafe { ViewMut::from_ptrs(Sub::extract_mut_from_view(self.ptrs)) }
    }

    // &self で ViewRef を返すため重複チェック不要
    /// 親 `View`（`Mut`・`Ref` どちらの要素も含む）から読み取り専用の `ViewRef<'_, Sub>` を一時的に切り出す。
    #[inline(always)]
    #[must_use]
    pub fn narrow_ref<Sub, Indices>(&self) -> ViewRef<'_, Sub>
    where
        Sub: ExtractRefFromView<T, Indices>,
    {
        unsafe { ViewRef::from_ptrs(Sub::extract_ref_from_view(self.ptrs)) }
    }

    /// 親 `View` を消費せず、一時借用（`'b`）として複数の `ViewMut` / `ViewRef` / `View` 群へ分割する。
    #[inline(always)]
    #[must_use]
    pub fn split_view<'b, Out, Indices>(&'b mut self) -> Out
    where
        Out: ViewSplitOutput<'b, T, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(self.ptrs) }
    }

    /// 親 `View` を消費して、元の長いライフタイム `'a` のまま複数の `ViewMut` / `ViewRef` / `View` 群へ分割する。
    #[inline(always)]
    #[must_use]
    pub fn into_split_view<Out, Indices>(self) -> Out
    where
        Out: ViewSplitOutput<'a, T, Indices>,
    {
        let () = AssertSplitValid::<Out::Spec>::OK;
        unsafe { Out::split_output(self.ptrs) }
    }

    /// 親 `View` からサブビュー群を切り出し、クロージャまたは関数 `f` を実行する。
    #[inline(always)]
    pub fn run<F, Marker, Indices, Out>(&mut self, mut f: F) -> Out
    where
        F: ViewTask<T, Marker, Indices, Out>,
    {
        let () = AssertSplitValid::<F::Spec>::OK;
        unsafe { f.execute_view(self.ptrs) }
    }

    /// この `View` を消費して別の `ViewRef` と合成し、`View<'a, ViewPair<T, Ref<R>>>` を返す。
    #[inline(always)]
    pub fn with_ref<R: RefTarget>(self, other: ViewRef<'a, R>) -> View<'a, ViewPair<T, Ref<R>>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }

    // other.ptrs 自体は Copy なので Clippy は参照渡しで十分と判定するが、
    // 実際には意図的に other を値でムーブして排他所有権を新しい View<'a, ...> に移すことで、
    // 元の寿命 'a を維持しつつ other の二重使用を防いでいる。
    // 参照渡しに変えるとサウンドネスと API の使い勝手（一時値チェーン）の両方が崩れてしまうため警告を抑止する。
    /// この `View` と `other`（`ViewMut`）の両方を消費して合成し、`View<'a, ViewPair<T, Mut<M>>>` を返す。
    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_mut<M: MutTarget>(self, other: ViewMut<'a, M>) -> View<'a, ViewPair<T, Mut<M>>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }

    /// この `View` と別の `View` を消費して合成し、`View<'a, ViewPair<T, V2>>` を返す。
    #[inline(always)]
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_view<V2: ViewTarget>(self, other: View<'a, V2>) -> View<'a, ViewPair<T, V2>> {
        unsafe { View::from_ptrs((self.ptrs, other.ptrs)) }
    }
}
