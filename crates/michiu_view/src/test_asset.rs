#![expect(unused)]

use crate::{
    BorrowStoreCol, DodStore, ExtractMut, ExtractRef, FetchMut, FetchRef, HasColMut, HasColRef,
    Idx, Leaf, MutTarget, RangeNode, RefTarget, Step, ViewMut, ViewRef,
};
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// ====================================================
// テスト用
// ====================================================
new_key_type! {
    pub struct Key;
}

pub struct TestSlotMap(pub SlotMap<Key, ()>);
pub struct TestSecondaryMap(pub SecondaryMap<Key, f32>);
pub struct TestSparseSecondaryMap(pub SparseSecondaryMap<Key, f32>);

pub struct TestVec(pub Vec<Key>);
pub struct TestSmallVec(pub SmallVec<[Key; 4]>);

pub struct TestHashMap(pub HashMap<Key, f32>);
pub struct TestHashSet(pub HashSet<Key>);

pub struct TestFxHashMap(pub FxHashMap<Key, f32>);
pub struct TestFxHashSet(pub FxHashSet<Key>);

// テスト用の第1段階マクロ（dod_cols!）のプロトタイプ
macro_rules! impl_dod_col {
    ($($Ty:ident ($Inner:ty)),* $(,)?) => {
        $(
            impl core::ops::Deref for $Ty {
                type Target = $Inner;
                #[inline(always)]
                fn deref(&self) -> &Self::Target { &self.0 }
            }

            impl core::ops::DerefMut for $Ty {
                #[inline(always)]
                fn deref_mut(&mut self) -> &mut Self::Target { &mut self.0 }
            }

            impl RefTarget for $Ty {
                type ConstPtrs = *const $Ty;
                type Refs<'a> = &'a $Ty where Self: 'a;

                #[inline(always)]
                unsafe fn ptrs_to_refs<'a>(ptr: Self::ConstPtrs) -> Self::Refs<'a> {
                    unsafe { &*ptr }
                }
                #[inline(always)]
                fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
                    std::ptr::from_ref::<$Ty>(refs)
                }
            }

            impl MutTarget for $Ty {
                type MutPtrs = *mut $Ty;
                type MutRefs<'a> = &'a mut $Ty where Self: 'a;

                #[inline(always)]
                unsafe fn ptrs_to_mut_refs<'a>(ptr: Self::MutPtrs) -> Self::MutRefs<'a> {
                    unsafe { &mut *ptr }
                }
                #[inline(always)]
                fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
                    std::ptr::from_mut::<$Ty>(refs)
                }
                #[inline(always)]
                fn mut_to_const_ptrs(ptr: Self::MutPtrs) -> Self::ConstPtrs {
                    ptr.cast_const()
                }
            }

            impl<'a> From<&'a $Ty> for ViewRef<'a, $Ty> {
                #[inline(always)]
                fn from(r: &'a $Ty) -> Self { Self::new(r) }
            }

            impl<'a> From<&'a mut $Ty> for ViewMut<'a, $Ty> {
                #[inline(always)]
                fn from(r: &'a mut $Ty) -> Self { Self::new(r) }
            }

            impl HasColRef<$Ty, Idx<0>> for $Ty {
                #[inline(always)]
                unsafe fn get_ref_ptrs(ptr: Self::ConstPtrs) -> Self::ConstPtrs { ptr }
            }

            impl HasColMut<$Ty, Idx<0>> for $Ty {
                #[inline(always)]
                unsafe fn get_mut_ptrs(ptr: Self::MutPtrs) -> Self::MutPtrs { ptr }
            }

            impl<From: HasColRef<$Ty, I>, I> ExtractRef<From, I> for $Ty {
                #[inline(always)]
                unsafe fn extract_ref_ptrs(ptrs: From::ConstPtrs) -> Self::ConstPtrs {
                    unsafe { From::get_ref_ptrs(ptrs) }
                }
            }

            impl<From: HasColMut<$Ty, I>, I> ExtractMut<From, I> for $Ty {
                #[inline(always)]
                unsafe fn extract_mut_ptrs(ptrs: From::MutPtrs) -> Self::MutPtrs {
                    unsafe { From::get_mut_ptrs(ptrs) }
                }
            }
        )*
    };
}

impl_dod_col!(
    TestSlotMap(SlotMap<Key, ()>),
    TestSecondaryMap(SecondaryMap<Key, f32>),
    TestSparseSecondaryMap(SparseSecondaryMap<Key, f32>),
    TestVec(Vec<Key>),
    TestSmallVec(SmallVec<[Key; 4]>),
    TestHashMap(HashMap<Key, f32>),
    TestHashSet(HashSet<Key>),
    TestFxHashMap(FxHashMap<Key, f32>),
    TestFxHashSet(FxHashSet<Key>),
);

// テスト用
// 第1段階マクロでカラムにも FetchRef/FetchMut を追加
macro_rules! impl_dod_col_fetch {
    ($($Ty:ident),* $(,)?) => {
        $(
            impl<Store, Path> FetchRef<Store, Path> for $Ty
            where
                Store: BorrowStoreCol<$Ty, Path>,
            {
                const RANGES: &'static [RangeNode] = &[RangeNode::Span(
                    <Store as BorrowStoreCol<$Ty, Path>>::BIT_OFFSET,
                    <Store as BorrowStoreCol<$Ty, Path>>::BIT_LEN,
                )];
                #[inline(always)]
                unsafe fn fetch_ref_ptrs(store: *mut Store) -> Self::ConstPtrs {
                    unsafe { <Store as BorrowStoreCol<$Ty, Path>>::col_ptr(store).cast_const() }
                }
            }

            impl<Store, Path> FetchMut<Store, Path> for $Ty
            where
                Store: BorrowStoreCol<$Ty, Path>,
            {
                const RANGES: &'static [RangeNode] = &[RangeNode::Span(
                    <Store as BorrowStoreCol<$Ty, Path>>::BIT_OFFSET,
                    <Store as BorrowStoreCol<$Ty, Path>>::BIT_LEN,
                )];
                #[inline(always)]
                unsafe fn fetch_mut_ptrs(store: *mut Store) -> Self::MutPtrs {
                    unsafe { <Store as BorrowStoreCol<$Ty, Path>>::col_ptr(store) }
                }
            }
        )*
    };
}

impl_dod_col_fetch!(TestSlotMap, TestSecondaryMap, TestVec, TestFxHashMap);

// 3階層ネスト構造: RootContext -> MidStore -> LeafStore
pub struct LeafStore {
    pub vec: TestVec,
    pub fx: TestFxHashMap,
}
pub struct MidStore {
    pub leaf: LeafStore,
    pub sec: TestSecondaryMap,
}
pub struct RootContext {
    pub slots: TestSlotMap,
    pub mid: MidStore,
}

// ここが将来 #[derive(DodStore)] によって自動生成される部分
// サブStore自体も ViewRef / ViewMut で丸ごと借りられるよう RefTarget/MutTarget/Fetch を実装する
impl_dod_col_fetch!(LeafStore, MidStore);
// 実際は LeafStore/MidStore 用の RefTarget/MutTarget も自動生成される
macro_rules! impl_store_as_target {
    ($($Ty:ident),*) => {
        $(
            impl RefTarget for $Ty {
                type ConstPtrs = *const $Ty;
                type Refs<'a> = &'a $Ty where Self: 'a;
                unsafe fn ptrs_to_refs<'a>(ptr: Self::ConstPtrs) -> Self::Refs<'a> { unsafe { &*ptr } }
                fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs { std::ptr::from_ref(refs) }
            }
            impl MutTarget for $Ty {
                type MutPtrs = *mut $Ty;
                type MutRefs<'a> = &'a mut $Ty where Self: 'a;
                unsafe fn ptrs_to_mut_refs<'a>(ptr: Self::MutPtrs) -> Self::MutRefs<'a> { unsafe { &mut *ptr } }
                fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs { std::ptr::from_mut(refs) }
                fn mut_to_const_ptrs(ptr: Self::MutPtrs) -> Self::ConstPtrs { ptr.cast_const() }
            }
        )*
    };
}
impl_store_as_target!(LeafStore, MidStore);

// LeafStore の DodStore 実装
impl DodStore for LeafStore {
    const SLOT_COUNT: usize = 2;
}
unsafe impl BorrowStoreCol<LeafStore, Leaf> for LeafStore {
    const BIT_OFFSET: usize = 0;
    const BIT_LEN: usize = Self::SLOT_COUNT;
    unsafe fn col_ptr(store: *mut Self) -> *mut LeafStore {
        store
    }
}
unsafe impl BorrowStoreCol<TestVec, Leaf> for LeafStore {
    const BIT_OFFSET: usize = 0;
    const BIT_LEN: usize = 1;
    unsafe fn col_ptr(store: *mut Self) -> *mut TestVec {
        unsafe { core::ptr::addr_of_mut!((*store).vec) }
    }
}
unsafe impl BorrowStoreCol<TestFxHashMap, Leaf> for LeafStore {
    const BIT_OFFSET: usize = 1;
    const BIT_LEN: usize = 1;
    unsafe fn col_ptr(store: *mut Self) -> *mut TestFxHashMap {
        unsafe { core::ptr::addr_of_mut!((*store).fx) }
    }
}

// MidStore の DodStore 実装（LeafStore の中身を知らなくても SLOT_COUNT だけで計算できる）
impl DodStore for MidStore {
    const SLOT_COUNT: usize = LeafStore::SLOT_COUNT + 1;
}
unsafe impl BorrowStoreCol<MidStore, Leaf> for MidStore {
    const BIT_OFFSET: usize = 0;
    const BIT_LEN: usize = Self::SLOT_COUNT;
    unsafe fn col_ptr(store: *mut Self) -> *mut MidStore {
        store
    }
}
unsafe impl<Col, Tail> BorrowStoreCol<Col, Step<0, Tail>> for MidStore
where
    LeafStore: BorrowStoreCol<Col, Tail>,
{
    const BIT_OFFSET: usize = LeafStore::BIT_OFFSET;
    const BIT_LEN: usize = LeafStore::BIT_LEN;
    unsafe fn col_ptr(store: *mut Self) -> *mut Col {
        let sub = unsafe { core::ptr::addr_of_mut!((*store).leaf) };
        unsafe { LeafStore::col_ptr(sub) }
    }
}
unsafe impl BorrowStoreCol<TestSecondaryMap, Leaf> for MidStore {
    const BIT_OFFSET: usize = LeafStore::SLOT_COUNT;
    const BIT_LEN: usize = 1;
    unsafe fn col_ptr(store: *mut Self) -> *mut TestSecondaryMap {
        unsafe { core::ptr::addr_of_mut!((*store).sec) }
    }
}

// RootContext の DodStore 実装（MidStore の中だけ見れば LeafStore へ自動貫通する）
impl DodStore for RootContext {
    const SLOT_COUNT: usize = 1 + MidStore::SLOT_COUNT;
}
unsafe impl BorrowStoreCol<TestSlotMap, Leaf> for RootContext {
    const BIT_OFFSET: usize = 0;
    const BIT_LEN: usize = 1;
    unsafe fn col_ptr(store: *mut Self) -> *mut TestSlotMap {
        unsafe { core::ptr::addr_of_mut!((*store).slots) }
    }
}
unsafe impl<Col, Tail> BorrowStoreCol<Col, Step<0, Tail>> for RootContext
where
    MidStore: BorrowStoreCol<Col, Tail>,
{
    const BIT_OFFSET: usize = 1 + MidStore::BIT_OFFSET;
    const BIT_LEN: usize = MidStore::BIT_LEN;
    unsafe fn col_ptr(store: *mut Self) -> *mut Col {
        let sub = unsafe { core::ptr::addr_of_mut!((*store).mid) };
        unsafe { MidStore::col_ptr(sub) }
    }
}
