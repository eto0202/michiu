use crate::__private::{
    FetchMut, FetchRef, HasColMut, HasColRef, Idx, MutTarget, RangeNode, RefTarget, Sealed,
    TryVisitMutPtrs, TryVisitRefPtrs, ViewMut, ViewRef, VisitMutPtrs, VisitRefPtrs,
};
use core::{
    marker::PhantomData,
    ops::{ControlFlow, Deref, DerefMut},
};

// ============================================================================
// 1. マーカー型 & ViewTarget トレイト
// ============================================================================

/// 可変借用を表すラッパーマーカー。`View<'a, (Mut<A>, Ref<B>)>` のように使用する。
pub struct Mut<T>(PhantomData<T>);

/// 不変借用を表すラッパーマーカー。`View<'a, (Mut<A>, Ref<B>)>` のように使用する。
pub struct Ref<T>(PhantomData<T>);

unsafe impl<T: Send> Send for Mut<T> {}
unsafe impl<T: Sync> Sync for Mut<T> {}
unsafe impl<T: Sync> Send for Ref<T> {}
unsafe impl<T: Sync> Sync for Ref<T> {}

impl<T> Sealed for Mut<T> {}
impl<T> Sealed for Ref<T> {}

/// `View<'a, T>` の型パラメータとして指定可能なターゲット。
///
/// # Safety
/// ポインタ変換が有効であり、各要素の借用規約（`Mut` は排他、`Ref` は共有）を破らないこと。
pub unsafe trait ViewTarget: Sized + Sealed {
    type Ptrs: Copy;
    type Refs<'a>
    where
        Self: 'a;

    /// # Safety
    /// 渡されるポインタ群が有効であり、`'a` の期間中それぞれの借用規約を満たすこと。
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::Ptrs) -> Self::Refs<'a>;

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
#[must_use]
pub struct View<'a, T: ViewTarget> {
    pub(crate) ptrs: T::Ptrs,
    _marker: PhantomData<&'a mut T>,
}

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
    #[inline(always)]
    pub fn reborrow(&mut self) -> View<'_, T> {
        View {
            ptrs: self.ptrs,
            _marker: PhantomData,
        }
    }
}

// --- 単体ラップ時の Deref / DerefMut & From ---

impl<T: MutTarget<MutPtrs = *mut T>> Deref for View<'_, Mut<T>> {
    type Target = T;
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.ptrs.cast_const() }
    }
}

impl<T: MutTarget<MutPtrs = *mut T>> DerefMut for View<'_, Mut<T>> {
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.ptrs }
    }
}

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
// 3. ViewMut / ViewRef と View の相互変換
// ============================================================================

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// `ViewMut` を消費して `View<'a, Mut<T>>` へ変換する。
    #[inline(always)]
    pub fn into_view(self) -> View<'a, Mut<T>> {
        unsafe { View::from_ptrs(self.ptrs) }
    }

    /// `ViewMut` を一時的に `View<'_, Mut<T>>` として再借用する。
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

    /// `ViewRef` を `View<'a, Ref<T>>` としてコピー変換する。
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

    /// `View<'_, Mut<T>>` を一時的に `ViewMut<'_, T>` として再借用する。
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

    /// `View<'a, Ref<T>>` を `ViewRef<'a, T>` として借用する。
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
// 4. Visitor 連携（View 上での一括処理）
// ============================================================================

impl<T: ViewTarget> View<'_, T> {
    /// `View` 内の全要素（`Mut`・`Ref` 問わず）に対して読み取りビジターを適用する。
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

    /// `View` 内の全要素（すべて `Mut` 要素である場合のみコンパイル通過）に対して可変ビジターを適用する。
    #[inline(always)]
    pub fn visit_mut<V>(&mut self, visitor: &mut V)
    where
        T::Ptrs: VisitMutPtrs<V>,
        V: ?Sized,
    {
        unsafe { T::Ptrs::visit_mut_ptrs(self.ptrs, visitor) }
    }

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
// 5. Store からの FetchView & AccessNode 競合チェック
// ============================================================================

/// `Store` からの借用範囲を表すツリー（`View` の複合構造対応）。
#[derive(Copy, Clone)]
pub enum AccessNode {
    Group(&'static [RangeNode], bool),
    List(&'static [AccessNode]),
}

/// `Store` 借用時のコンパイル時競合チェック（`Mut` 同士・`Mut` と `Ref` の交差を弾く）。
#[doc(hidden)]
#[expect(clippy::manual_assert, clippy::panic)]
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

pub trait FetchView<Store, Paths>: ViewTarget {
    const ACCESSES: &'static [AccessNode];

    /// # Safety
    /// `store` は有効な `*mut Store` であること。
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
        unsafe { T::fetch_ref_ptrs(store) }
    }
}

// ============================================================================
// 6. 階層パス解決 & View からの narrow / split_view / run
// ============================================================================

/// ネスト可能なビュー内のフィールド位置を表す単方向パス。
#[derive(Copy, Clone)]
pub enum PathNode {
    Leaf(usize),
    Step(usize, &'static PathNode),
}

#[derive(Copy, Clone)]
pub enum PathTree {
    Node(&'static PathNode),
    List(&'static [PathTree]),
}

pub trait ViewPath {
    const PATH: PathNode;
}

/// ビュータプルの `K` 番目要素の内部 `Tail` を指すパス型。
pub struct ViewStep<const K: usize, Tail>(PhantomData<Tail>);

impl<const N: usize> ViewPath for Idx<N> {
    const PATH: PathNode = PathNode::Leaf(N);
}

impl<const K: usize, Tail: ViewPath> ViewPath for ViewStep<K, Tail> {
    const PATH: PathNode = PathNode::Step(K, &Tail::PATH);
}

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

#[doc(hidden)]
pub struct AssertViewPathValid<Spec: ?Sized>(PhantomData<Spec>);

#[doc(hidden)]
pub trait ViewSplitAccessSpec {
    const ENTRIES: &'static [(&'static [PathTree], bool)];
}

impl<Spec: ViewSplitAccessSpec + ?Sized> AssertViewPathValid<Spec> {
    pub const OK: () = assert_no_path_conflicts(Spec::ENTRIES);
}

#[doc(hidden)]
pub struct AssertViewNarrowValid<Indices: ViewPathList + ?Sized>(PhantomData<Indices>);

impl<Indices: ViewPathList + ?Sized> AssertViewNarrowValid<Indices> {
    pub const OK: () = assert_path_list_internal_disjoint(Indices::TREES);
}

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

#[doc(hidden)]
pub const fn assert_no_path_conflicts(entries: &[(&'static [PathTree], bool)]) {
    let mut i = 0;
    while i < entries.len() {
        let (trees_a, mut_a) = entries[i];
        if mut_a {
            assert_path_list_internal_disjoint(trees_a);
        }
        let mut j = i + 1;
        while j < entries.len() {
            let (trees_b, mut_b) = entries[j];
            if mut_a || mut_b {
                let mut x = 0;
                while x < trees_a.len() {
                    let mut y = 0;
                    while y < trees_b.len() {
                        assert_path_trees_disjoint(trees_a[x], trees_b[y]);
                        y += 1;
                    }
                    x += 1;
                }
            }
            j += 1;
        }
        i += 1;
    }
}

// --- View ソースからのカラム抽出トレイト ---

pub trait HasViewRefCol<Col: RefTarget, Path>: ViewTarget {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn get_view_ref_ptrs(ptrs: Self::Ptrs) -> Col::ConstPtrs;
}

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

pub trait ExtractRefFromView<From: ViewTarget, Indices>: RefTarget {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn extract_ref_from_view(ptrs: From::Ptrs) -> Self::ConstPtrs;
}

pub trait ExtractMutFromView<From: ViewTarget, Indices>: MutTarget {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn extract_mut_from_view(ptrs: From::Ptrs) -> Self::MutPtrs;
}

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

// --- View 上での narrow / narrow_mut / narrow_ref / split_view / run ---

/// `View` が `Mut`（可変）の要素を含む場合の `ViewPathList` フィルタ用マーカー。
/// `View::narrow` の内部重複チェックに使用します（`Mut` 同士のみ重複禁止にしたい場合は `SplitView` と併用）。
pub trait ViewNarrowCheck<Indices> {
    const CHECK: ();
}

impl<Sub: ViewTarget, Indices: ViewPathList> ViewNarrowCheck<Indices> for Sub {
    // 簡易安全版：Mut を含む narrow では同一パスの重複を弾く（Ref のみ重複許可したい場合は split_view を使う、
    // あるいは ViewAccessSpec で Mut/Ref を分ける）
    const CHECK: () = ();
}

/// `View` からの `narrow` 用アクセス仕様（`Mut` と `Ref` を区別してチェックするため）。
pub trait ViewNarrowAccess<Indices> {
    const ACCESS_ENTRIES: &'static [(&'static [PathTree], bool)];
}

impl<Sub, Indices: ViewPathList> ViewNarrowAccess<Indices> for Mut<Sub>
where
    Sub: MutTarget,
{
    const ACCESS_ENTRIES: &'static [(&'static [PathTree], bool)] = &[(Indices::TREES, true)];
}

impl<Sub, Indices: ViewPathList> ViewNarrowAccess<Indices> for Ref<Sub>
where
    Sub: RefTarget,
{
    const ACCESS_ENTRIES: &'static [(&'static [PathTree], bool)] = &[(Indices::TREES, false)];
}

impl<Indices> ViewNarrowAccess<Indices> for () {
    const ACCESS_ENTRIES: &'static [(&'static [PathTree], bool)] = &[];
}

#[doc(hidden)]
pub struct AssertViewNarrow<Sub: ViewNarrowAccess<Indices> + Sized, Indices>(
    PhantomData<(Sub, Indices)>,
);

impl<Sub: ViewNarrowAccess<Indices> + Sized, Indices> AssertViewNarrow<Sub, Indices> {
    pub const OK: () = assert_no_path_conflicts(Sub::ACCESS_ENTRIES);
}

pub trait ViewAnySplitOutput<'a, From: ViewTarget, Indices>: Sized {
    type Spec: ViewSplitAccessSpec;
    /// # Safety
    /// `ptrs` が `'a` の間有効であること。
    unsafe fn split_from_view(ptrs: From::Ptrs) -> Self;
}

pub trait ViewAnyTask<From: ViewTarget, Marker, Indices, Out> {
    type Spec: ViewSplitAccessSpec;
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn execute_from_view(&mut self, ptrs: From::Ptrs) -> Out;
}

impl<'a, T: ViewTarget> View<'a, T> {
    /// 親 `View` から別の `View`（`Mut`/`Ref` 混在可）を絞り込む。
    #[inline(always)]
    pub fn narrow<Sub, Indices>(&mut self) -> View<'_, Sub>
    where
        Sub: ExtractView<T, Indices> + ViewNarrowAccess<Indices>,
    {
        let () = AssertViewNarrow::<Sub, Indices>::OK;
        unsafe { View::from_ptrs(Sub::extract_view_ptrs(self.ptrs)) }
    }

    /// 消費して元の寿命 `'a` のまま `View` を絞り込む。
    #[inline(always)]
    pub fn into_narrow<Sub, Indices>(self) -> View<'a, Sub>
    where
        Sub: ExtractView<T, Indices> + ViewNarrowAccess<Indices>,
    {
        let () = AssertViewNarrow::<Sub, Indices>::OK;
        unsafe { View::from_ptrs(Sub::extract_view_ptrs(self.ptrs)) }
    }

    /// 親 `View` から可変要素だけの `ViewMut` を切り出す。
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

    /// 親 `View` から読み取り要素だけの `ViewRef` を切り出す。
    #[inline(always)]
    #[must_use]
    pub fn narrow_ref<Sub, Indices>(&self) -> ViewRef<'_, Sub>
    where
        Sub: ExtractRefFromView<T, Indices>,
    {
        unsafe { ViewRef::from_ptrs(Sub::extract_ref_from_view(self.ptrs)) }
    }

    /// 親 `View` を複数の `ViewMut` / `ViewRef` / `View` へ安全に分割する。
    #[inline(always)]
    #[must_use]
    pub fn split_view<'b, Out, Indices>(&'b mut self) -> Out
    where
        Out: ViewAnySplitOutput<'b, T, Indices>,
    {
        let () = AssertViewPathValid::<Out::Spec>::OK;
        unsafe { Out::split_from_view(self.ptrs) }
    }

    /// 消費して元の寿命 `'a` のまま複数の `ViewMut` / `ViewRef` / `View` へ分割する。
    #[inline(always)]
    #[must_use]
    pub fn into_split_view<Out, Indices>(self) -> Out
    where
        Out: ViewAnySplitOutput<'a, T, Indices>,
    {
        let () = AssertViewPathValid::<Out::Spec>::OK;
        unsafe { Out::split_from_view(self.ptrs) }
    }

    /// 親 `View` からサブビューを切り出してクロージャや関数を実行する。
    #[inline(always)]
    pub fn run<F, Marker, Indices, Out>(&mut self, mut f: F) -> Out
    where
        F: ViewAnyTask<T, Marker, Indices, Out>,
    {
        let () = AssertViewPathValid::<F::Spec>::OK;
        unsafe { f.execute_from_view(self.ptrs) }
    }
}
