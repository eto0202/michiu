use crate::__private::{AssertUnique, FieldIdxList, MutTarget, RefTarget, ViewMut, ViewRef};

// ============================================================================
// 要素抽出・サブビュー構築トレイト
//
// `View`（`Mut<T>`/`Ref<T>` 混在・ネスト階層貫通）向けのパス抽出は
// `mixed_view.rs`（`HasView*Col` / `Extract*FromView` / `ExtractView`）が担当。
//
// - `HasColRef<Col, Idx>` / `HasColMut<Col, Idx>`:1要素を取り出す
//   - 主語 (Self) = 親 (タプル全体)
//   - 意味: 親 Self は、Idx 番目にカラム Col を持っている
//   - 例: `(Pos, Vel, Hp)` は `Idx<1>` 番目に `Vel` を持っているので、`HasColRef<Vel, Idx<1>>` を実装する
//   - 実装は親のタプルサイズ N ごと
//
// - `ExtractRef<From, Indices>` / `ExtractMut<From, Indices>`: サブビュー全体を組み立てる
//   - 主語 (Self) = 子 (抜き出したい Sub)
//   - 意味: 子 Self は親 From から Indices を使って丸ごと抜き出せる
//   - 実装は子のタプルサイズ M ごと
//   - 3パターン:
//     - Sub = ()（空） -> Indices = ()
//     - Sub = Pos（単体） -> Indices = Idx<0>: 親が `HasColRef<Pos, Idx<0>>` なら抜き出せる
//     - Sub = (Hp, Pos)（タプル） -> Indices = (Idx<2>, Idx<0>): 親からそれぞれを抜き出してタプルに束ねる
//
// もし ExtractRef まで親 From を主語にしてしまうと、親30要素から子10要素を抜くなどの組み合わせを全て実装する必要がでてくる。
// 1個だけ抜く（親側: N 個）と、抜いたものを束ねる（子側: M 個）に分解することで、実装量を O(N + M) に圧縮する。
//
// HasColRef / HasColMut の Idx はコヒーレンス回避用。
//
// `HasColRef<Col, Idx>` の第2型パラメータに `Idx<0>`, `Idx<1>`, ... を入れることで、
// `(Pos, Pos)` のように同じ型が並ぶタプルでもトレイト実装自体が衝突しないようにしている。
// 実際に `(Pos, Pos)` から `Pos` を抜こうとすると候補が複数見つかって曖昧エラーとなり弾かれる。
//
// ```
// // これはコンパイルエラー。
// // T0 と T1 が同じ型の可能性がある。
// impl<T0, T1> HasColRef<T0> for (T0, T1) { ... }
// impl<T0, T1> HasColRef<T1> for (T0, T1) { ... }
// ```
//
// ```
// // これは問題ない。
// // Idx<0> と Idx<1> は別の型なので (Pos, Pos) に対しても両立する。
// impl<T0, T1> HasColRef<T0, Idx<0>> for (T0, T1) { ... }
// impl<T0, T1> HasColRef<T1, Idx<1>> for (T0, T1) { ... }
// ```
//
// もし親が (Pos, Pos) なのに narrow::<Pos, _>() を呼ぶと、
// コンパイラは HasColRef<Pos, I0> に対して I0 = Idx<0> と I0 = Idx<1> の 2つの候補を見つけて一意に決められずコンパイルエラーで弾いてくれる。
//
// コンパイラの推論イメージ (`view.narrow::<(Hp, Pos), _>()`):
// 1. 親は `(Pos, Vel, Hp)`、欲しい Sub は `(Hp, Pos)`
// 2. `Hp` は 2番目 `Idx<2>`、`Pos` は 0番目 `Idx<0>`
// 3. `Indices` は `(Idx<2>, Idx<0>)` に決定し、`AssertUnique::<Indices>::OK` で重複検証
// ============================================================================

/// 親ターゲット `Self` のポインタ群の `Idx` 番目から、カラム `Col` のポインタを取り出す
pub trait HasColRef<Col: RefTarget, Idx>: RefTarget {
    /// # Safety
    /// 渡された `ptrs` が有効であること。
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs;
}

/// 親ターゲット `Self` のポインタ群の `Idx` 番目から、カラム `Col` の可変ポインタを取り出す。
pub trait HasColMut<Col: MutTarget, Idx>: MutTarget + HasColRef<Col, Idx> {
    /// # Safety
    /// 渡された `ptrs` が有効であること。
    unsafe fn get_mut_ptrs(ptrs: Self::MutPtrs) -> Col::MutPtrs;
}

/// `From` ビューからサブビュー `Self` を読み取り専用として抜き出す。
pub trait ExtractRef<From: RefTarget, Indices>: RefTarget {
    /// # Safety
    /// 渡された `ptrs` が有効であること。
    unsafe fn extract_ref_ptrs(ptrs: From::ConstPtrs) -> Self::ConstPtrs;
}

/// `From` ビューからサブビュー `Self` を可変として抜き出す。
pub trait ExtractMut<From: MutTarget, Indices>: MutTarget {
    /// # Safety
    /// 渡された `ptrs` が有効かつ `Indices` 間で重複借用が起きないこと。
    unsafe fn extract_mut_ptrs(ptrs: From::MutPtrs) -> Self::MutPtrs
    where
        Indices: FieldIdxList;
}

// ============================================================================
// () 空タプル・単体カラム用の実装
// ============================================================================
impl<From: RefTarget> ExtractRef<From, ()> for () {
    #[inline(always)]
    unsafe fn extract_ref_ptrs(_: From::ConstPtrs) -> Self::ConstPtrs {}
}

impl<From: MutTarget> ExtractMut<From, ()> for () {
    #[inline(always)]
    unsafe fn extract_mut_ptrs(_: From::MutPtrs) -> Self::MutPtrs {}
}

// ============================================================================
// ViewRef / ViewMut への narrow メソッド実装
//
// `Idx<0>` から取り出す実装と `Idx<1>` から取り出す実装は別の型になるので、トレイト実装の重複エラーを回避出来る。
//
// コンパイラの推論イメージ (`view.narrow::<(Hp, Pos), _>()`):
// 1. 親は (Pos, Vel, Hp) 、欲しい Sub は (Hp, Pos)
// 2. Hp は 2番目 `Idx<2>`、Pos は 0番目 `Idx<0>`
// 3. `Indices` は `(Idx<2>, Idx<0>)` で決定
// ============================================================================

impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// 親 [`ViewRef`] から、必要な部分だけの `ViewRef` を切り出す（元の寿命 `'a` を維持）。
    ///
    /// `ViewRef` は `Copy` であり読み取り専用のため、消費しても元の変数は消えず、
    /// 同じ要素を複数回抜き出しても安全にコンパイルが通る。
    #[inline(always)]
    #[must_use]
    pub fn narrow<Sub, Indices>(self) -> ViewRef<'a, Sub>
    where
        Sub: ExtractRef<T, Indices>,
    {
        unsafe { ViewRef::from_ptrs(Sub::extract_ref_ptrs(self.ptrs)) }
    }
}

// ============================================================================
// ViewMut
// ============================================================================

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// 親 [`ViewMut`] を消費せず、必要な部分だけの `ViewMut` を一時的に切り出す。
    ///
    /// 同じ要素を2回指定すると [`AssertUnique`] のコンパイル時チェックによりエラーになる。
    ///
    /// # `narrow` vs `into_narrow`
    /// - `narrow(&mut self)`: `self` を消費せず一時的に貸し出す（戻り値の寿命は短い `'_`）。使い終わったら元の `self` がまた使える
    /// - `into_narrow(self)`: 元の `self` を消費して消滅させる代わりに、元の長いライフタイム `'a` のまま切り出して返せる
    #[inline(always)]
    #[must_use]
    pub fn narrow<Sub, Indices>(&mut self) -> ViewMut<'_, Sub>
    where
        Indices: FieldIdxList,
        Sub: ExtractMut<T, Indices>,
    {
        // `view_mut.narrow::<(Pos, Pos), _>()` と書くと、コンパイラが自動で `Indices = (Idx<0>, Idx<0>)` と推論する。
        // `let () = AssertUnique::<(Idx<0>, Idx<0>)>::OK;` がコンパイル中に評価される。
        // while ループが `0 == 0` を検知してコンパイルエラー。
        let () = AssertUnique::<Indices>::OK;
        unsafe { ViewMut::from_ptrs(Sub::extract_mut_ptrs(self.ptrs)) }
    }

    /// 親 [`ViewMut`] を消費して、元の長いライフタイム `'a` を維持したまま必要な部分だけを切り出す。
    ///
    /// 同じ要素を2回指定すると [`AssertUnique`] のコンパイル時チェックによりエラーになる。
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

    /// 親 [`ViewMut`] から、必要な部分だけの読み取り専用 [`ViewRef`] を一時的に切り出す。
    ///
    /// 読み取り専用のため同じ要素を複数回抜き出しても安全であり、戻り値が生きている間は元の `ViewMut` は操作できない。
    #[inline(always)]
    #[must_use]
    pub fn narrow_ref<Sub, Indices>(&self) -> ViewRef<'_, Sub>
    where
        Sub: ExtractRef<T, Indices>,
    {
        unsafe { ViewRef::from_ptrs(Sub::extract_ref_ptrs(T::mut_to_const_ptrs(self.ptrs))) }
    }
}
