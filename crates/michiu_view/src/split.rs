use crate::{
    __private::{
        MutPair, MutRefPair, MutTarget, PhantomData, ViewMut, ViewRef, assert_unique_positions,
    },
    RefTarget,
};

// ============================================================================
// ViewRef / ViewMut の分割借用（split / run）
//
// ```
// // 1: `split_view` で一気に分割して受け取る
// let (mut pos, vel, mut hp): (ViewMut<Pos>, ViewRef<Vel>, ViewMut<Hp>) = view_mut.split_view();
//
// // 2: `run` にクロージャや関数をそのまま渡す
// view_mut.run(|mut pos: ViewMut<Pos>, vel: ViewRef<Vel>| {
//      // ここで pos を書き換えつつ vel を読む処理
// });
// ```
//
// イメージ:
// 1. `ViewSplitOutput` (`split_view` 用) または `ViewTask` (`run` 用)が、こういう借用をしたいという申請書 `Spec` を提出する。
// 2. `AssertSplitValid` が、その申請書をコンパイル時に審査し、ルール違反ならコンパイルエラー。
// 3. 審査に通ったら、`ViewSplitOutput` (または `ViewTask`) が実際にポインタを切り出して仕事をする。
// ============================================================================

// トレイト衝突を回避するためのマーカー型
//
// たとえば `run` に渡す関数 `F` に対して、こう書こうとするとコンパイルエラーになる。
//
// - `FnMut(ViewMut<A>)` を実装している `F` 用の `ViewTask`
// - `FnMut(ViewMut<A>, ViewRef<B>)` を実装している `F` 用の `ViewTask`
//
// コンパイラは理論上、1つの型 `F` に引数が1個の `FnMut` と引数が2個の `FnMut` の両方を実装できる可能性があるとしてコンパイルエラーにする。
//
// そこで、`Marker` に `(TagMut<A>,)` や `(TagMut<A>, TagRef<B>)` のような引数のタグを推論させる。
//
// - 1引数関数の `impl` は `Marker = (TagMut<A>,)`
// - 2引数関数の `impl` は `Marker = (TagMut<A>, TagRef<B>)`
//
// となり、`Marker` が違う型になるのでコンパイルが通り、どれが可変 (TagMut) でどれが読み取り専用 (TagRef) かという情報を Spec に渡すこともできるようになる。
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
    /// 分割して作る各ビューについての (位置リスト, 可変かどうかフラグ) の一覧表
    ///
    /// たとえば `(ViewMut<(Pos, Hp)>, ViewRef<Vel>, ViewRef<Vel>)` に分割する場合。
    ///
    /// 1. `(&[0, 2], true)` <- `Pos(0)` と `Hp(2)` を可変で使う
    /// 2. `(&[1], false)` <- `Vel(1)` を読み取り専用で使う
    /// 3. `(&[1], false)` <- `Vel(1)` をもう1回読み取り専用で使う
    ///
    /// `assert_no_split_conflicts` がコンパイル時にこの表を総当たりチェック。
    ///
    /// 1. もし自分が可変 (`mut_a == true`) なら、自分の中で重複がないかチェック (`assert_unique_positions`)
    /// 2. 他の相手と比べるとき、`if mut_a || mut_b` なら、位置番号が1つでも被っていないかチェック (`assert_disjoint_positions`)
    ///
    /// - 可変と可変、可変と読み取り専用が同じ位置を指していたらコンパイルエラー
    /// - 読み取り専用同士なら `mut_a || mut_b` が偽になるので、同じ `Vel` を2箇所で借りても許可
    const ENTRIES: &'static [(&'static [usize], bool)];
}

/// 借用の衝突がないかチェックするだけの審査装置。
///
/// [`AssertUnique`](crate::index::AssertUnique) が1つのビュー内の重複チェック専用だったのに対し、`AssertSplitValid` は分割した複数ビュー間の衝突もチェックできる進化版。
#[doc(hidden)]
pub struct AssertSplitValid<Spec: ?Sized>(PhantomData<Spec>);
impl<Spec: SplitAccessSpec + ?Sized> AssertSplitValid<Spec> {
    pub const OK: () = assert_no_split_conflicts(Spec::ENTRIES);
}

/// 親の `ViewMut` を分割して、この型 (`Self`) のタプルとして受け取れる、ということを表すトレイト。
///
/// `split_view()` の返り値になるタプル (例: `(ViewMut<'a, Pos>, ViewRef<'a, Vel>)`) に実装される。
///
/// 1: `type Spec`: 自分がどんな借用を要求するか (例: `Pos` を可変、`Vel` を不変) という申請書を定義する。
///
/// 2: `split_output(ptrs)`: 審査が通ったあと、親のポインタ群 `ptrs` から必要な要素だけを抜いて、`(ViewMut<Pos>, ViewRef<Vel>)` を組み立てて返す。
///
/// ---
///
/// トレイトについてる型パラメータの意味
///
/// | パラメータ | 何を表すか | 具体例 |
/// | :--- | :--- | :--- |
/// | `From` | 分割元の親の型 | `(Pos, Vel, Hp)` |
/// | `Marker` | 各要素が `Mut` か `Ref` かのトレイト衝突回避用のタグ | `(TagMut<Pos>, TagRef<Vel>)` |
/// | `Indices` | 親の何番目を使うかという位置リスト | `(Idx<0>, Idx<1>)` |
pub trait ViewSplitOutput<'a, From: MutTarget, Marker, Indices>: Sized {
    type Spec: SplitAccessSpec;

    /// # Safety
    /// `AssertSplitValid::<Self::Spec>::OK` が評価済みであり、`ptrs` が `'a` の間有効であること。
    unsafe fn split_output(ptrs: From::MutPtrs) -> Self;
}

/// `run(f)` の引数 `f` として渡して実行できる関数・クロージャ (`Self`) ということを表すトレイト。
///
/// `FnMut(ViewMut<Pos>, ViewRef<Vel>) -> Out` のような関数やクロージャそのものに実装される。
///
/// 1: `type Spec`: この関数を実行するのにどの要素を可変・不変で使うかという申請書を定義する。
///
/// 2: `execute_view(&mut self, ptrs) -> Out`: 親のポインタ群 `ptrs` から `ViewMut<Pos>` や `ViewRef<Vel>` を作って、それを自分自身 (関数 `self`) の引数に渡して実行し、関数の戻り値 `Out` を返す。
///
/// **Note**: `execute_view` が `&mut self` を受け取るのは、クロージャが外側の変数を書き換える `FnMut` だった場合でも呼べるようにするため。
///
/// ---
///
/// トレイトについてる型パラメータの意味
///
/// | パラメータ | 何を表すか | 具体例 |
/// | :--- | :--- | :--- |
/// | `From` | 分割元の親の型 | `(Pos, Vel, Hp)` |
/// | `Marker` | 各要素が `Mut` か `Ref` かのトレイト衝突回避用のタグ | `(TagMut<Pos>, TagRef<Vel>)` |
/// | `Indices` | 親の何番目を使うかという位置リスト | `(Idx<0>, Idx<1>)` |
/// | `Out` | (`ViewTask` のみ) 渡した関数が返す戻り値の型 | `()` や `usize` や `bool` |
pub trait ViewTask<From: MutTarget, Marker, Indices, Out> {
    type Spec: SplitAccessSpec;

    /// # Safety
    /// `AssertSplitValid::<Self::Spec>::OK` が評価済みであり、`ptrs` が有効であること。
    unsafe fn execute_view(&mut self, ptrs: From::MutPtrs) -> Out;
}

// ============================================================================
// ViewRefSplitOutput / ViewRefTask（出力 1〜4個用）
// ============================================================================

pub trait ViewRefSplitOutput<'a, From: RefTarget, Marker, Indices>: Sized {
    /// # Safety
    /// `ptrs` が `'a` の間有効であること。
    unsafe fn split_ref_output(ptrs: From::ConstPtrs) -> Self;
}

pub trait ViewRefTask<From: RefTarget, Marker, Indices, Out> {
    /// # Safety
    /// `ptrs` が有効であること。
    unsafe fn execute_ref_view(&mut self, ptrs: From::ConstPtrs) -> Out;
}

// ============================================================================
// ViewRef
// ============================================================================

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

// ============================================================================
// ViewMut
// ============================================================================

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// `ViewMut` を、重複しない複数の `ViewMut` / `ViewRef` へ安全に分割して返す。
    ///
    /// `split_view` vs `into_split_view`
    /// - `split_view(&mut self)`: `self` を消費せず一時的に貸し出す (戻り値の寿命は短い `'_`) 。使い終わったら元の `self` がまた使える
    /// - `into_split_view(self)`: 元の `self` を消費して消滅させる代わりに、元の長いライフタイム `'a` のまま分割して返せる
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
    ///
    /// `narrow` vs `into_narrow`
    /// - `narrow(&mut self)`: `self` を消費せず一時的に貸し出す (戻り値の寿命は短い `'_`) 。使い終わったら元の `self` がまた使える
    /// - `into_narrow(self)`: 元の `self` を消費して消滅させる代わりに、元の長いライフタイム `'a` のまま分割して返せる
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
    ///
    /// `split_view` vs `into_split_view`
    /// - `split_view(&mut self)`: `self` を消費せず一時的に貸し出す (戻り値の寿命は短い `'_`) 。使い終わったら元の `self` がまた使える
    /// - `into_split_view(self)`: 元の `self` を消費して消滅させる代わりに、元の長いライフタイム `'a` のまま分割して返せる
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
    #[allow(clippy::needless_pass_by_value)]
    pub fn with_mut<M2: MutTarget>(self, other: ViewMut<'a, M2>) -> ViewMut<'a, MutPair<T, M2>> {
        unsafe { ViewMut::from_ptrs((self.ptrs, other.ptrs)) }
    }
}
