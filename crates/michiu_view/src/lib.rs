#![expect(clippy::inline_always)]
#![recursion_limit = "256"]

use std::marker::PhantomData;

mod index;
mod inner_macro;
mod narrow;
mod split;
mod store;
mod test_asset;

pub use index::*;
pub use narrow::*;
pub use split::*;
pub use store::*;

/// 読み取り専用ビュー。
/// `'a` に対して共変（Covariant）であり、中身に関わらず常に `Copy` 。
pub struct ViewRef<'a, T: RefTarget> {
    ptrs: T::ConstPtrs,
    _marker: PhantomData<&'a T>,
}

/// 可変ビュー。
/// `'a` に対して共変、`T` に対して不変（`&'a mut T` と同じ）であり、`Copy` ではない。
pub struct ViewMut<'a, T: MutTarget> {
    ptrs: T::MutPtrs,
    _marker: PhantomData<&'a mut T>,
}

// 標準の &'a T と &'a mut T と同じ Send / Sync ルール
unsafe impl<T: RefTarget + Sync> Send for ViewRef<'_, T> {}
unsafe impl<T: RefTarget + Sync> Sync for ViewRef<'_, T> {}
unsafe impl<T: MutTarget + Send> Send for ViewMut<'_, T> {}
unsafe impl<T: MutTarget + Sync> Sync for ViewMut<'_, T> {}

// ============================================================================
// ターゲットトレイト
// 単体カラム、およびタプルに対して実装される
// ============================================================================
/// `ViewRef` の型パラメータとして指定可能なターゲット。
pub trait RefTarget: Sized {
    /// 内部で保持する `*const` ポインタ（またはそのタプル）。ライフタイムを持たない。
    type ConstPtrs: Copy;
    /// `unpack()` で返される実際の参照（またはそのタプル）。
    type Refs<'a>
    where
        Self: 'a;

    /// # Safety
    /// 渡されるポインタ群が有効であり、`'a` の期間中エイリアス規約（Shared）を満たすこと。
    unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a>;

    fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs;
}

/// `ViewMut` の型パラメータとして指定可能なターゲット。
/// 可変アクセスできるものは不変アクセスも可能なため `RefTarget` を継承する。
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

    fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs;
}

// ============================================================================
// ViewRef / ViewMut のメソッド群
// ============================================================================
impl<'a, T: RefTarget> ViewRef<'a, T> {
    /// 通常の参照（または参照タプル）から `ViewRef` を構築する。
    #[inline(always)]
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
    pub unsafe fn from_ptrs(ptrs: T::ConstPtrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// 内部ポインタを取り出す（`narrow` や `#[dod_fn]` 内部用）。
    #[inline(always)]
    pub fn as_ptrs(self) -> T::ConstPtrs {
        self.ptrs
    }

    /// 参照（または参照タプル）へ展開する。
    #[inline(always)]
    pub fn unpack(self) -> T::Refs<'a> {
        unsafe { T::ptrs_to_refs(self.ptrs) }
    }
}

impl<'a, T: MutTarget> ViewMut<'a, T> {
    /// 可変参照（または可変参照タプル）から `ViewMut` を構築する。
    #[inline(always)]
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
    pub unsafe fn from_ptrs(ptrs: T::MutPtrs) -> Self {
        Self {
            ptrs,
            _marker: PhantomData,
        }
    }

    /// 可変参照（または可変参照タプル）へ消費して展開する。
    #[inline(always)]
    pub fn unpack(self) -> T::MutRefs<'a> {
        unsafe { T::ptrs_to_mut_refs(self.ptrs) }
    }

    /// ループ内やコールバック内で、消費せずに短いライフタイムで再借用する。
    #[inline(always)]
    pub fn reborrow(&mut self) -> ViewMut<'_, T> {
        // &mut self を借りている間のみ有効な短い寿命の ViewMut を返すため排他性は維持される
        ViewMut {
            ptrs: self.ptrs,
            _marker: PhantomData,
        }
    }

    /// 一時的に読み取り専用の `ViewRef` として借りる。
    #[inline(always)]
    pub fn as_ref(&self) -> ViewRef<'_, T> {
        ViewRef {
            ptrs: T::mut_to_const_ptrs(self.ptrs),
            _marker: PhantomData,
        }
    }
}

// ViewRef は参照のみを持つため無条件で Copy / Clone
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

#[rustfmt::skip]
__for_each_tuple_tiered!(
    __impl_view_target_tuple, [];
    @tier "view-10" => [
        (P0: 0), (P1: 1), (P2: 2), (P3: 3), (P4: 4),
        (P5: 5), (P6: 6), (P7: 7), (P8: 8), (P9: 9),
    ],
    @tier "view-20" => [
        (P10: 10), (P11: 11), (P12: 12), (P13: 13), (P14: 14),
        (P15: 15), (P16: 16), (P17: 17), (P18: 18), (P19: 19),
    ],
    @tier "view-30" => [
        (P20: 20), (P21: 21), (P22: 22), (P23: 23), (P24: 24),
        (P25: 25), (P26: 26), (P27: 27), (P28: 28), (P29: 29),
    ],
    @tier "view-40" => [
        (P30: 30), (P31: 31), (P32: 32), (P33: 33), (P34: 34),
        (P35: 35), (P36: 36), (P37: 37), (P38: 38), (P39: 39),
    ],
    @tier "view-50" => [
        (P40: 40), (P41: 41), (P42: 42), (P43: 43), (P44: 44),
        (P45: 45), (P46: 46), (P47: 47), (P48: 48), (P49: 49),
    ],
    @tier "view-60" => [
        (P50: 50), (P51: 51), (P52: 52), (P53: 53), (P54: 54),
        (P55: 55), (P56: 56), (P57: 57), (P58: 58), (P59: 59),
    ],
    @tier "view-70" => [
        (P60: 60), (P61: 61), (P62: 62), (P63: 63), (P64: 64),
        (P65: 65), (P66: 66), (P67: 67), (P68: 68), (P69: 69),
    ],
    @tier "view-80" => [
        (P70: 70), (P71: 71), (P72: 72), (P73: 73), (P74: 74),
        (P75: 75), (P76: 76), (P77: 77), (P78: 78), (P79: 79),
    ],
    @tier "view-90" => [
        (P80: 80), (P81: 81), (P82: 82), (P83: 83), (P84: 84),
        (P85: 85), (P86: 86), (P87: 87), (P88: 88), (P89: 89),
    ],
    @tier "view-100" => [
        (P90: 90), (P91: 91), (P92: 92), (P93: 93), (P94: 94),
        (P95: 95), (P96: 96), (P97: 97), (P98: 98), (P99: 99),
    ],
);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_asset::*;
    use rustc_hash::{FxHashMap, FxHashSet};
    use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap};
    use smallvec::SmallVec;
    use std::collections::{HashMap, HashSet};

    fn spawn_entity(
        target: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap, TestFxHashMap)>,
        val: f32,
    ) -> Key {
        let (slots, vec, sec, fx) = target.unpack();
        let k = slots.insert(());
        vec.push(k);
        sec.insert(k, val);
        fx.insert(k, val * 2.0);
        k
    }

    fn read_single(deps: ViewRef<'_, TestSecondaryMap>, k: Key) -> f32 {
        let sec = deps.unpack();
        sec[k]
    }

    fn update_reversed(target: ViewMut<'_, (TestFxHashMap, TestSecondaryMap)>, k: Key) {
        let (fx, sec) = target.unpack();
        if let Some(v) = fx.get_mut(&k) {
            *v += sec[k];
        }
    }

    #[test]
    fn test_view_and_narrow() {
        let mut slots = TestSlotMap(SlotMap::with_key());
        let mut sec = TestSecondaryMap(SecondaryMap::new());
        let mut sparse = TestSparseSecondaryMap(SparseSecondaryMap::new());
        let mut vec = TestVec(Vec::new());
        let mut small = TestSmallVec(SmallVec::new());
        let mut hash = TestHashMap(HashMap::new());
        let mut hset = TestHashSet(HashSet::new());
        let mut fx = TestFxHashMap(FxHashMap::default());
        let mut fxset = TestFxHashSet(FxHashSet::default());

        // 9個まとめた大きな ViewMut を構築
        let mut big_mut = ViewMut::from((
            &mut slots,
            &mut sec,
            &mut sparse,
            &mut vec,
            &mut small,
            &mut hash,
            &mut hset,
            &mut fx,
            &mut fxset,
        ));

        // narrow() + reborrow() 感覚で順番違いのサブセットを渡す
        let k1 = spawn_entity(big_mut.narrow(), 10.0);
        let k2 = spawn_entity(big_mut.narrow(), 20.0);

        // 逆順の narrow()
        update_reversed(big_mut.narrow(), k1);

        // narrow_ref() で単体（タプルなし）の読み取りビューとして渡す
        assert_eq!(read_single(big_mut.narrow_ref(), k1), 10.0);
        assert_eq!(read_single(big_mut.narrow_ref(), k2), 20.0);

        // () 空タプルへの narrow
        let _: ViewMut<'_, ()> = big_mut.narrow();

        // unpack して最終値確認
        let (_, _, _, vec_ref, _, _, _, fx_ref, _) = big_mut.unpack();
        assert_eq!(vec_ref.len(), 2);
        assert_eq!(fx_ref[&k1], 30.0); // 10*2 + 10 = 30
    }

    /*
    // `cargo test`（ビルド時）にコンパイルエラーになれば成功
    #[test]
    fn test_duplicate_narrow_must_fail() {
        let mut vec = TestVec(Vec::new());
        let mut sec = TestSecondaryMap(SecondaryMap::new());
        let mut view = ViewMut::from((&mut vec, &mut sec));
        let _: ViewMut<'_, (TestVec, TestVec)> = view.narrow();
    }
    */
}
