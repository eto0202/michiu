#![allow(
    clippy::inline_always,
    clippy::doc_markdown,
    clippy::elidable_lifetime_names,
    clippy::too_many_lines
)]

#[macro_use]
mod inner_macros;

mod dod_macros;
mod index;
mod narrow;
mod pair_split;
mod split;
mod store;
mod store_macros;
mod visit;

// cargo xtask codegen で全ファイルを生成
// cargo xtask codegen --check で差分がないかのチェック
/// ## `view_target_*.rs`
///
/// - タプルへの [`RefTarget`], [`MutTarget`] の実装。
/// - [`RefTarget`], [`MutTarget`] は入れ子可。
/// - [`ViewRef::new`], [`ViewMut::new`] は逆推論が失敗しやすいため `From` を実装する。ただし、`From` は入れ子は許可せず、フラットなタプルから作る専用ルートとする。
/// - `unsafe { Self::from_ptrs(...) }`
///   - トレイト境界で `ConstPtrs = *const P0` とは縛っているものの、`P0::Refs<'a> が &'a P0` であることまではトレイト境界で縛っていない。もし `new` を呼ぶと型が一致するか保証できないと怒られる。
///   - [`ViewMut`] の方で `From<(&'a mut P0, &'a mut P1)>` を受け取るとき、`refs.0` と `refs.1` が同じ変数への可変参照ではないことは、関数に渡される時点で借用チェッカーがすでに保証済みなので、この unsafe は安全が保証されている。
///
/// ---
///
/// ## `narrow_*.rs`
///
/// 親の可変ビューが `ViewMut<'a, (Pos, Vel, Hp)>` だとして、そこから `narrow::<(Hp, Pos), _>()` を呼んだとする。
///
/// 1: `(Hp, Pos)` は2要素タプル。
///
/// `ExtractMut<From, Indices> for (S0, S1)` の実装にマッチする。
///
/// ```ignore
/// impl<From, S0, S1, I0, I1> ExtractMut<From, (I0, I1)> for (S0, S1)
/// where
///     From: MutTarget + HasColMut<S0, I0> + HasColMut<S1, I1>,
///     ...
/// ```
///
/// これにより当てはめるべき変数が決まる。
/// - `From` = `(Pos, Vel, Hp)`
/// - `S0` = `Hp`
/// - `S1` = `Pos`
/// - `Indices` = `(I0, I1)`
///
/// 2: 親 `(Pos, Vel, Hp)` の中で `Hp` と `Pos` は何番目か。
///
/// `where` 句の `From: HasColMut<Hp, I0> + HasColMut<Pos, I1>` を解くために、3要素タプル用の `HasColMut` を探す。
/// - `(Pos, Vel, Hp)` は `Idx<2>` に `Hp` を持っている -> `I0` = `Idx<2>`
/// - `(Pos, Vel, Hp)` は `Idx<0>` に `Pos` を持っている -> `I1` = `Idx<0>`
///
/// **Note**: もし親に `Pos` が含まれていなければ、該当する `HasColMut` が見つからずコンパイルエラー。
/// また、親が `(Pos, Pos, Hp)` のように同じ型が2個あると、`Idx<0>` か `Idx<1>` か一意に決まらないためコンパイルエラー。
///
/// 3: インデックスに重複はないか。
///
/// `Indices` が `(Idx<2>, Idx<0>)` と確定したので次にこの実装が呼ばれる。
///
/// ```ignore
/// impl<I0: FieldIdx, I1: FieldIdx> FieldIdxList for (I0, I1) {
///     const POSITIONS: &'static [usize] = &[I0::POS, I1::POS];
/// }
/// ```
///
/// `POSITIONS` = `&[2, 0]` が出来上がり、
/// [`AssertUnique`](crate::index::AssertUnique) がコンパイル時に走って重複をチェック。
///
/// 4: ポインタを取り出して合体
///
/// 最後に `extract_mut_ptrs` が呼ばれる。
///
/// ```ignore
/// (
///     <From as HasColMut<Hp, Idx<2>>>::get_mut_ptrs(ptrs),  // -> ptrs.2
///     <From as HasColMut<Pos, Idx<0>>>::get_mut_ptrs(ptrs), // -> ptrs.0
/// )
/// ```
///
/// 結果、`(ptrs.2, ptrs.0)` だけが入った新しい `ViewMut<'_, (Hp, Pos)>` が完成する。
///
/// **Note**: `From::get_ref_ptrs(ptrs)`
///
/// 将来、`From` が別のトレイトで同名のメソッドを持っていても衝突しないようにするため、完全修飾構文で `<From as HasColRef<S0, I0>>::get_ref_ptrs(ptrs)` と書く。
///
/// **Note**: 入れ子タプルが入っていても安全が保たれる理由
///
/// `HasColMut<P0, Idx<0>>` は、親タプルの1階層目の要素だけを見ている (`P0` の内側までは潜らない) 。
///
/// `((A, B), C)` のような入れ子から `A` 単体を抜き出すことはできず、抜き出せるのはトップレベルの `(A, B)` 塊か `C` だけ。
///
/// これにより、外側の `(A, B)` と内側の `A` を同時に抜き出してしまい、 `usize` の位置比較をすり抜けるといった抜け道も構造上防がれている。
///
/// ---
///
/// `view_split.rs`
///
/// `dod_task.rs`
///
/// `fetch_*.rs`
///
/// `view_groups.rs`
///
/// `view_ref_split.rs`
///
///
/// `visit_*.rs`
mod generated;

extern crate self as michiu_view;

#[cfg(feature = "macros")]
pub use michiu_view_macros::*;

#[doc(hidden)]
pub mod __private {
    pub use crate::{
        index::{AssertUnique, FieldIdx, FieldIdxList, assert_unique_positions},
        pair_split::{MutRefPair, MutSource, RefSource},
        prelude::*,
        split::{
            AssertSplitValid, TagMut, TagRef, ViewRefSplitOutput, ViewRefTask, ViewSplitOutput,
            ViewTask, assert_no_split_conflicts,
        },
        store::{AssertNoConflict, assert_no_borrow_conflicts},
        visit::{TryVisitMutPtrs, TryVisitRefPtrs, VisitMutPtrs, VisitRefPtrs},
    };
    pub use std::marker::PhantomData;
}

pub mod prelude {
    pub use crate::{
        MutTarget, RefTarget, ViewMut, ViewRef, dod_cols, dod_store, impl_dod_store,
        impl_dod_target,
        index::Idx,
        narrow::{ExtractMut, ExtractRef, HasColMut, HasColRef},
        pair_split::{MutPair, RefPair, ViewGroupExt},
        store::{BorrowStoreCol, DodStore, DodStoreExt, FetchMut, FetchRef, Leaf, RangeNode, Step},
        visit::{TryViewMutVisitor, TryViewRefVisitor, ViewMutVisitor, ViewRefVisitor},
    };
}

use std::{fmt, marker::PhantomData};

/// 読み取り専用ビュー。[`RefTarget`] を実装している型しか入れられない。
/// `'a` に対して共変であり、中身に関わらず常に `Copy`
///
/// 長いライフタイムの `ViewRef<'long, T>` を、
/// 短いライフタイムの `ViewRef<'short, T>` が欲しい場所にそのまま渡せる（普通の `&'a T` と同じ）
///
///` ViewRef<'a, (A, B, C)>` ＝ 実質 `(&'a A, &'a B, &'a C)` のこと
pub struct ViewRef<'a, T: RefTarget> {
    pub(crate) ptrs: T::ConstPtrs,
    // あたかも `&'a T` を実際に持っているかのように扱う。
    // `'a` の管理は `PhantomData` に任せ、使う瞬間だけ生ポインタを本物の参照タプルに戻して取り出す。
    _marker: PhantomData<&'a T>,
}

/// 可変ビュー。[`MutTarget`] を実装している型しか入れられない。
/// `'a` に対して共変、`T` に対して不変（`&'a mut T` と同じ）であり、`Copy` ではない。もし `T` の中にライフタイムが含まれていても勝手な伸縮を許さない。
///
/// `ViewMut<'a, (A, B)>` ＝ 実質 `(&'a mut A, &'a mut B)` のこと
pub struct ViewMut<'a, T: MutTarget> {
    pub(crate) ptrs: T::MutPtrs,
    // あたかも `&'a mut T` を実際に持っているかのように扱う
    // `'a` の管理は `PhantomData` に任せ、使う瞬間だけ生ポインタを本物の可変参照タプルに戻して取り出す。
    _marker: PhantomData<&'a mut T>,
}

// 標準の &'a T と &'a mut T と同じ Send / Sync ルール
// 中身の `T` がスレッドセーフなら、`&T` や `&mut T` と同じルールでスレッドを跨げる
unsafe impl<T: RefTarget + Sync> Send for ViewRef<'_, T> {}
unsafe impl<T: RefTarget + Sync> Sync for ViewRef<'_, T> {}
unsafe impl<T: MutTarget + Send> Send for ViewMut<'_, T> {}
unsafe impl<T: MutTarget + Sync> Sync for ViewMut<'_, T> {}

// ============================================================================
// ターゲットトレイト
// 単体カラム、およびタプルに対して実装される
// ============================================================================

/// `ViewRef` の型パラメータとして指定可能なターゲット。
///
/// | `T`（論理上の型） | `T::ConstPtrs`（内部ポインタ） | `T::Refs<'a>`（表に出る参照） |
/// | :---: | :---: | :---: |
/// | `Position`（単体） | `*const Position` | `&'a Position` |
/// | `(Position, Velocity)` | `(*const Position, *const Velocity)` | `(&'a Position, &'a Velocity)` |
/// | `()`（空タプル） | `()` | `()` |
pub trait RefTarget: Sized {
    /// 内部で保持する `*const` ポインタ（またはそのタプル）。ライフタイムを持たない。
    type ConstPtrs: Copy;
    /// `unpack()` で返される実際の参照（またはそのタプル）。
    type Refs<'a>
    where
        Self: 'a; // 元の型 `T` 自身が `'a` より長生きでないとダメ

    /// # Safety
    /// 渡されるポインタ群が有効であり、`'a` の期間中エイリアス規約（Shared）を満たすこと。
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a>;

    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs;
}

/// `ViewMut` の型パラメータとして指定可能なターゲット。
/// 可変アクセスできるものは不変アクセスも可能なため `RefTarget` を継承する。
///
/// | `T`（論理上の型） | `T::MutPtrs`（内部ポインタ） | `T::MutRefs<'a>`（表に出る可変参照） |
/// | :---: | :---: | :---: |
/// | `Position`（単体） | `*mut Position` | `&'a mut Position` |
/// | `(Position, Velocity)` | `(*mut Position, *mut Velocity)` | `(&'a mut Position, &'a mut Velocity)` |
/// | `()`（空タプル） | `()` | `()` |
pub trait MutTarget: RefTarget {
    /// 内部で保持する `*mut` ポインタ（またはそのタプル）。ライフタイムを持たない。
    type MutPtrs: Copy;
    /// `unpack()` で返される実際の可変参照（またはそのタプル）。
    type MutRefs<'a>
    where
        Self: 'a;

    /// # Safety
    /// 渡されるポインタ群が有効であり、互いに重複せず、`'a` の期間中排他（Exclusive）であること。
    unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a>;

    fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs;

    // `(*mut A, *mut B)` を `(*const A, *const B)` に変換する
    fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs;
}

// ============================================================================
// ViewRef / ViewMut のメソッド群
// ============================================================================
impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// 通常の参照（または参照タプル）からポインタに変換して `ViewRef` を構築する。
    #[inline(always)]
    #[must_use]
    pub fn new(refs: T::Refs<'a>) -> Self {
        Self {
            ptrs: T::refs_to_ptrs(refs),
            _marker: PhantomData,
        }
    }

    /// 内部用コンストラクタ（`SplitBorrow` や `#[derive(DodStore)]` から呼ばれる）。
    ///
    /// # Safety
    /// ポインタ群が `'a` の間有効かつ不変借用ルールを満たしていること。
    #[inline(always)]
    #[must_use]
    pub unsafe fn from_ptrs(ptrs: T::ConstPtrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// 内部ポインタを取り出す（`narrow` や `#[dod_fn]` 内部用）。
    #[inline(always)]
    #[must_use]
    pub fn as_ptrs(self) -> T::ConstPtrs {
        self.ptrs
    }

    /// ポインタを参照 `(&a, &b)`（または参照タプル） へ展開する。
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let vec = TestVec(Vec::new());
    /// let hset = TestHashSet(HashSet::new());
    ///
    /// let ref = ViewRef::from((&vec, &hset));
    ///
    /// let (vec_ref, hset_ref) = ref.unpack();
    /// ```
    #[inline(always)]
    #[must_use]
    pub fn unpack(self) -> T::Refs<'a> {
        unsafe { T::ptrs_to_refs(self.ptrs) }
    }
}

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// 通常の可変参照（または可変参照タプル）からポインタに変換して `ViewMut` を構築する。
    #[inline(always)]
    #[must_use]
    pub fn new(refs: T::MutRefs<'a>) -> Self {
        Self {
            ptrs: T::mut_refs_to_ptrs(refs),
            _marker: PhantomData,
        }
    }

    /// 内部用コンストラクタ（`SplitBorrow` や `#[derive(DodStore)]` から呼ばれる）。
    ///
    /// # Safety
    /// ポインタ群が `'a` の間有効かつ互いに重複しない排他借用ルールを満たしていること。
    #[inline(always)]
    #[must_use]
    pub unsafe fn from_ptrs(ptrs: T::MutPtrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// ポインタを可変参照 `(&mut a, &mut b)`（または可変参照タプル） へ消費して展開する。
    ///
    /// # Examples
    ///
    /// ```ignore
    /// let mut vec = TestVec(Vec::new());
    /// let mut hset = TestHashSet(HashSet::new());
    ///
    /// let target = ViewMut::from((&mut vec, &mut hset));
    ///
    /// let (vec_mut, hset_mut) = target.unpack();
    #[inline(always)]
    #[must_use]
    pub fn unpack(self) -> T::MutRefs<'a> {
        unsafe { T::ptrs_to_mut_refs(self.ptrs) }
    }

    /// ループ内やコールバック内で、消費せずに短いライフタイムで再借用する。
    ///
    /// `&mut self` を受け取り、その借用が続いている短い期間（`'_`）だけ有効な新しい `ViewMut` を作る。
    ///
    /// 元の `ViewMut` は `&mut self` でロックされているので、新しい `ViewMut` が使い終わるまで元の `ViewMut` には触れない。
    #[inline(always)]
    #[must_use]
    pub fn reborrow(&mut self) -> ViewMut<'_, T> {
        // &mut self を借りている間のみ有効な短い寿命の ViewMut を返すため排他性は維持される
        ViewMut {
            ptrs: self.ptrs,
            _marker: PhantomData,
        }
    }

    /// `&self` で借りている間だけ読み取り専用の `ViewRef` に変換する。
    #[inline(always)]
    #[must_use]
    pub fn as_view_ref(&self) -> ViewRef<'_, T> {
        ViewRef {
            ptrs: T::mut_to_const_ptrs(self.ptrs),
            _marker: PhantomData,
        }
    }
}

// ViewRef は参照（ポインタ）のみを持つため無条件で Copy / Clone
impl<T: RefTarget> Copy for ViewRef<'_, T> {}
impl<T: RefTarget> Clone for ViewRef<'_, T> {
    #[inline(always)]
    fn clone(&self) -> Self {
        *self
    }
}

// タプル
impl RefTarget for () {
    type ConstPtrs = ();
    type Refs<'a>
        = ()
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_refs<'a>((): Self::ConstPtrs) -> Self::Refs<'a> {}

    #[inline(always)]
    fn refs_to_ptrs((): Self::Refs<'_>) -> Self::ConstPtrs {}
}
impl MutTarget for () {
    type MutPtrs = ();
    type MutRefs<'a>
        = ()
    where
        Self: 'a;

    #[inline(always)]
    unsafe fn ptrs_to_mut_refs<'a>((): Self::MutPtrs) -> Self::MutRefs<'a> {}

    #[inline(always)]
    fn mut_refs_to_ptrs((): Self::MutRefs<'_>) -> Self::MutPtrs {}

    #[inline(always)]
    fn mut_to_const_ptrs((): Self::MutPtrs) -> Self::ConstPtrs {}
}

// =======================================================================
// Deref / DerefMut
//
// `T` が 単体カラムのときだけ、`ConstPtrs` が `*const T` になって一致し `Deref` が実装される。
//
// `T` が `(A, B)` のようなタプルのとき、
// `ConstPtrs` は `(*const A, *const B)` なので `*const T` とは一致せず `Deref` は実装されない。
// =======================================================================

#[cfg(feature = "from_deref")]
impl<T> ::core::ops::Deref for ViewRef<'_, T>
where
    T: RefTarget<ConstPtrs = *const T>,
{
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.ptrs }
    }
}

#[cfg(feature = "from_deref")]
impl<T> ::core::ops::Deref for ViewMut<'_, T>
where
    T: MutTarget<MutPtrs = *mut T>,
{
    type Target = T;

    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        unsafe { &*self.ptrs.cast_const() }
    }
}

#[cfg(feature = "from_deref_mut")]
impl<T> ::core::ops::DerefMut for ViewMut<'_, T>
where
    T: MutTarget<MutPtrs = *mut T>,
{
    #[inline(always)]
    fn deref_mut(&mut self) -> &mut Self::Target {
        unsafe { &mut *self.ptrs }
    }
}

// =======================================================================
// Debug
//
// `ViewRef<'a, (Pos, Vel)>` を `{:?}` で表示したとき、
// ただ (`&Pos(.`..), &Vel(...)`) と出すのではなく、ViewRef { Pos: ..., Vel: ... }` と型名付きで綺麗に出力する。
// =======================================================================

#[inline]
pub(crate) fn short_type_name<T: ?Sized>() -> &'static str {
    let full = core::any::type_name::<T>();
    let prefix = full.split('<').next().unwrap_or(full);
    match prefix.rfind("::") {
        Some(idx) => &full[idx + 2..],
        None => full,
    }
}

#[doc(hidden)]
pub trait DumpFields {
    fn fmt_fields(&self, ds: &mut fmt::DebugStruct<'_, '_>);
}

impl DumpFields for () {
    #[inline(always)]
    fn fmt_fields(&self, _ds: &mut fmt::DebugStruct<'_, '_>) {}
}

impl<T: fmt::Debug> DumpFields for &T {
    #[inline]
    fn fmt_fields(&self, ds: &mut fmt::DebugStruct<'_, '_>) {
        ds.field(short_type_name::<T>(), self);
    }
}

impl<'a, T: RefTarget> fmt::Debug for ViewRef<'a, T>
where
    T::Refs<'a>: DumpFields,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ds = f.debug_struct("ViewRef");
        self.unpack().fmt_fields(&mut ds);
        ds.finish()
    }
}

impl<'a, T: MutTarget> fmt::Debug for ViewMut<'a, T>
where
    T::Refs<'a>: DumpFields,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut ds = f.debug_struct("ViewMut");
        let refs = unsafe { T::ptrs_to_refs(T::mut_to_const_ptrs(self.ptrs)) };
        refs.fmt_fields(&mut ds);
        ds.finish()
    }
}
