use crate::__private::{AssertUnique, FieldIdxList, MutTarget, RefTarget, ViewMut, ViewRef};

// ============================================================================
// ViewRef / ViewMut への narrow メソッド実装
// ============================================================================
impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// 親 `ViewRef` から、必要な部分だけの `ViewRef` を切り出す（元の寿命 `'a` を維持）。
    #[inline(always)]
    #[must_use]
    pub fn narrow<Sub, Indices>(self) -> ViewRef<'a, Sub>
    where
        Sub: ExtractRef<T, Indices>,
    {
        unsafe { ViewRef::from_ptrs(Sub::extract_ref_ptrs(self.ptrs)) }
    }
}

impl<T: MutTarget> ViewMut<'_, T> {
    /// 親 `ViewMut` から、必要な部分だけの `ViewMut` を一時的に切り出す。
    /// 同じ要素を2回指定するとコンパイルエラーになる。
    #[inline(always)]
    #[must_use]
    pub fn narrow<Sub, Indices>(&mut self) -> ViewMut<'_, Sub>
    where
        Indices: FieldIdxList,
        Sub: ExtractMut<T, Indices>,
    {
        let () = AssertUnique::<Indices>::OK;
        unsafe { ViewMut::from_ptrs(Sub::extract_mut_ptrs(self.ptrs)) }
    }

    /// 親 `ViewMut` から、必要な部分だけの読み取り専用 `ViewRef` を一時的に切り出す。
    #[inline(always)]
    #[must_use]
    pub fn narrow_ref<Sub, Indices>(&self) -> ViewRef<'_, Sub>
    where
        Sub: ExtractRef<T, Indices>,
    {
        unsafe { ViewRef::from_ptrs(Sub::extract_ref_ptrs(T::mut_to_const_ptrs(self.ptrs))) }
    }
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
// 要素抽出・サブビュー構築トレイト
// ============================================================================
/// `Self`（単体カラム）のポインタを、親ターゲットのポインタ群の `Idx` 番目から取り出す。
pub trait HasColRef<Col: RefTarget, Idx>: RefTarget {
    /// # Safety
    /// 渡された `ptrs` が有効であること。
    unsafe fn get_ref_ptrs(ptrs: Self::ConstPtrs) -> Col::ConstPtrs;
}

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
