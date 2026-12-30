#![allow(dead_code)]

use michiu_view::{ViewCol, ViewStore, prelude::*};
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::{
    collections::{HashMap, HashSet},
    ops::ControlFlow,
};

new_key_type! {
    pub struct Key;
}

view_cols! {
    /// エンティティ生存管理マップ
    #[derive(Debug, Default)]
    pub TestSlotMap(pub SlotMap<Key, ()>);

    #[derive(Debug, Default)]
    pub TestSecondaryMap(pub SecondaryMap<Key, f32>);

    #[derive(Debug, Default)]
    pub TestSparseSecondaryMap(pub SparseSecondaryMap<Key, f32>);

    #[derive(Debug, Default)]
    pub TestVec(pub Vec<Key>);

    #[derive(Debug, Default)]
    pub TestSmallVec(pub SmallVec<[Key; 4]>);

    // プリミティブフラグ
    #[derive(Debug, Clone, Copy, Default)]
    pub(crate) IsDirty(bool);
}

// ====================================================================
// proc-macro 版
// ====================================================================

/// ドキュメント
#[derive(Debug, Default, derive_more::Deref, derive_more::DerefMut, ViewCol)]
pub struct TestHashMap(pub HashMap<Key, f32>);

/// ドキュメント
#[derive(Debug, Default, derive_more::Deref, derive_more::DerefMut, ViewCol)]
pub struct TestHashSet(pub HashSet<Key>);

/// ドキュメント
#[derive(Debug, Default, derive_more::Deref, derive_more::DerefMut, ViewCol)]
pub struct TestFxHashMap(pub FxHashMap<Key, f32>);

/// ドキュメント
#[derive(Debug, Default, derive_more::Deref, derive_more::DerefMut, ViewCol)]
pub struct TestFxHashSet(pub FxHashSet<Key>);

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

impl_view_target!(LeafStore, MidStore);

// LeafStore の ViewStore 実装
impl ViewStore for LeafStore {
    const SLOT_COUNT: usize = 2;
}
unsafe impl BorrowStoreCol<LeafStore, Leaf> for LeafStore {
    const BIT_OFFSET: usize = 0;
    const BIT_LEN: usize = Self::SLOT_COUNT;
    unsafe fn col_ptr(store: *mut Self) -> *mut LeafStore {
        store
    }
    unsafe fn col_const_ptr(store: *const Self) -> *const LeafStore {
        store
    }
}
unsafe impl BorrowStoreCol<TestVec, Leaf> for LeafStore {
    const BIT_OFFSET: usize = 0;
    const BIT_LEN: usize = 1;
    unsafe fn col_ptr(store: *mut Self) -> *mut TestVec {
        unsafe { core::ptr::addr_of_mut!((*store).vec) }
    }
    unsafe fn col_const_ptr(store: *const Self) -> *const TestVec {
        unsafe { core::ptr::addr_of!((*store).vec) }
    }
}
unsafe impl BorrowStoreCol<TestFxHashMap, Leaf> for LeafStore {
    const BIT_OFFSET: usize = 1;
    const BIT_LEN: usize = 1;
    unsafe fn col_ptr(store: *mut Self) -> *mut TestFxHashMap {
        unsafe { core::ptr::addr_of_mut!((*store).fx) }
    }
    unsafe fn col_const_ptr(store: *const Self) -> *const TestFxHashMap {
        unsafe { core::ptr::addr_of!((*store).fx) }
    }
}

// MidStore の ViewStore 実装（LeafStore の中身を知らなくても SLOT_COUNT だけで計算できる）
impl ViewStore for MidStore {
    const SLOT_COUNT: usize = LeafStore::SLOT_COUNT + 1;
}
unsafe impl BorrowStoreCol<MidStore, Leaf> for MidStore {
    const BIT_OFFSET: usize = 0;
    const BIT_LEN: usize = Self::SLOT_COUNT;
    unsafe fn col_ptr(store: *mut Self) -> *mut MidStore {
        store
    }
    unsafe fn col_const_ptr(store: *const Self) -> *const MidStore {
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
    unsafe fn col_const_ptr(store: *const Self) -> *const Col {
        let sub = unsafe { core::ptr::addr_of!((*store).leaf) };
        unsafe { LeafStore::col_const_ptr(sub) }
    }
}
unsafe impl BorrowStoreCol<TestSecondaryMap, Leaf> for MidStore {
    const BIT_OFFSET: usize = LeafStore::SLOT_COUNT;
    const BIT_LEN: usize = 1;
    unsafe fn col_ptr(store: *mut Self) -> *mut TestSecondaryMap {
        unsafe { core::ptr::addr_of_mut!((*store).sec) }
    }
    unsafe fn col_const_ptr(store: *const Self) -> *const TestSecondaryMap {
        unsafe { core::ptr::addr_of!((*store).sec) }
    }
}

// RootContext の ViewStore 実装（MidStore の中だけ見れば LeafStore へ自動貫通する）
impl ViewStore for RootContext {
    const SLOT_COUNT: usize = 1 + MidStore::SLOT_COUNT;
}
unsafe impl BorrowStoreCol<TestSlotMap, Leaf> for RootContext {
    const BIT_OFFSET: usize = 0;
    const BIT_LEN: usize = 1;
    unsafe fn col_ptr(store: *mut Self) -> *mut TestSlotMap {
        unsafe { core::ptr::addr_of_mut!((*store).slots) }
    }
    unsafe fn col_const_ptr(store: *const Self) -> *const TestSlotMap {
        unsafe { core::ptr::addr_of!((*store).slots) }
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
    unsafe fn col_const_ptr(store: *const Self) -> *const Col {
        let sub = unsafe { core::ptr::addr_of!((*store).mid) };
        unsafe { MidStore::col_const_ptr(sub) }
    }
}

// ===========================================================================
// Store マクロ
// ===========================================================================

// NewType生成 + Store定義を一貫して記述（in mod 隔離あり）
view_store! {
    /// ドキュメント0-1
    #[derive(Debug, Default)]
    pub struct AutoLeafStore in mod leaf_cols {
        /// ドキュメント0-1 (`VecCol`に付く)
        #[derive(Debug, Default)]
        pub vec: new VecCol(Vec<Key>),
        /// ドキュメント0-1
        #[derive(Debug, Default)]
        pub fx: new FxCol(FxHashMap<Key, f32>),
    }
}

// opaque のみを持つ Store（DebugStore 相当）
view_store! {
    /// ドキュメント1-1
    #[derive(Debug, Default)]
    pub struct OpaqueDebugStore {
        /// ドキュメント1-2
        pub frame: opaque u64,
        pub enabled: opaque bool,
    }
}

// 既存の型（TestSecondaryMap）とサブStoreをまとめる
view_store! {
    /// ドキュメント2-1
    #[derive(Default)]
    pub struct AutoMidStore {
        /// ドキュメント2-2
        pub leaf: sub AutoLeafStore,
        /// ドキュメント2-3
        pub sec: TestSecondaryMap,
    }
}

// 3階層目のルート（#[new] も混在可能）
view_store! {
    /// ドキュメント3-1
    pub struct AutoRootContext in mod root_cols {
        /// ドキュメント3-2 (slots に付く)
        pub slots: TestSlotMap,
        /// ドキュメント3-3
        pub mid: sub AutoMidStore,
        /// ドキュメント3-4 (`IsIsDirty`に付く)
        #[derive(Debug, Clone, Copy, Default)]
        pub is_dirty: new IsDirty(bool),
        /// ドキュメント3-5
        pub debug: sub OpaqueDebugStore,
    }
}

// ====================================================================
// proc-macro 版
// ====================================================================

#[derive(ViewCol, Default)]
pub struct PlainBoolFlag(pub bool);

#[derive(ViewStore, Default)]
pub struct DeriveDebugStore {
    #[view(opaque)]
    pub frame: u64,
    #[view(opaque)]
    pub enabled: bool,
}

#[derive(ViewStore, Default)]
pub struct DeriveLeafStore {
    pub vec: TestVec,
    pub fx: TestFxHashMap,
}

#[derive(ViewStore, Default)]
pub struct DeriveMidStore {
    #[view(sub)]
    pub leaf: DeriveLeafStore,
    pub sec: TestSecondaryMap,
}

#[derive(ViewStore)]
pub struct DeriveRootContext {
    pub slots: TestSlotMap,
    #[view(sub)]
    pub mid: DeriveMidStore,
    pub flag: PlainBoolFlag,
    #[view(sub)]
    pub debug: DeriveDebugStore,
}
impl Default for DeriveRootContext {
    fn default() -> Self {
        Self {
            slots: TestSlotMap::default(),
            mid: DeriveMidStore::default(),
            flag: PlainBoolFlag(false),
            debug: DeriveDebugStore::default(),
        }
    }
}

// ====================================================================
// view_fn 用
// ====================================================================

pub mod mod_a {
    #[derive(michiu_view::ViewCol, Default)]
    pub struct Dirty(pub bool);
}
pub mod mod_b {
    #[derive(michiu_view::ViewCol, Default)]
    pub struct Dirty(pub bool);
}

#[derive(ViewStore, Default)]
pub struct FnTestStore {
    pub slots: TestSlotMap,
    pub vec: TestVec,
    pub sec: TestSecondaryMap,
    pub fx: TestFxHashMap,
    pub small: TestSmallVec,
    #[view(sub)]
    pub debug: DeriveDebugStore,
    pub dirty_a: mod_a::Dirty,
    pub dirty_b: mod_b::Dirty,
}

// ====================================================================
// visit 用
// ====================================================================

// ユーザー側で定義する任意の共通トレイト1
// エンティティ削除
trait RemoveKey {
    fn remove_key(&mut self, k: Key);
}
impl RemoveKey for TestSecondaryMap {
    fn remove_key(&mut self, k: Key) {
        self.remove(k);
    }
}
impl RemoveKey for TestSparseSecondaryMap {
    fn remove_key(&mut self, k: Key) {
        self.remove(k);
    }
}
impl RemoveKey for TestFxHashMap {
    fn remove_key(&mut self, k: Key) {
        self.remove(&k);
    }
}
impl RemoveKey for TestHashSet {
    fn remove_key(&mut self, k: Key) {
        self.remove(&k);
    }
}

pub struct Despawn(pub Key);
impl<T: RemoveKey> ViewMutVisitor<T> for Despawn {
    fn visit_mut(&mut self, item: &mut T) {
        item.remove_key(self.0);
    }
}

// ユーザー側で定義する任意の共通トレイト2
// 存在チェック（早期中断）
trait ContainsKey {
    fn has_key(&self, k: Key) -> bool;
}
impl ContainsKey for TestSecondaryMap {
    fn has_key(&self, k: Key) -> bool {
        self.contains_key(k)
    }
}
impl ContainsKey for TestFxHashMap {
    fn has_key(&self, k: Key) -> bool {
        self.contains_key(&k)
    }
}

pub struct FindFirstHolder(pub Key);
impl<T: ContainsKey> TryViewRefVisitor<T, &'static str> for FindFirstHolder {
    fn try_visit(&mut self, item: &T) -> ControlFlow<&'static str> {
        if item.has_key(self.0) {
            ControlFlow::Break(core::any::type_name::<T>())
        } else {
            ControlFlow::Continue(())
        }
    }
}
