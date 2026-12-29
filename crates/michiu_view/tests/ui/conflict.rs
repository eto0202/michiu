#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// 階層跨ぎ・opaque Store に対する借用競合エラー（呼び出し時のエラー）

fn make_cx() -> DeriveRootContext {
    DeriveRootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: DeriveMidStore::default(),
        flag: PlainBoolFlag(false),
        debug: DeriveDebugStore {
            frame: 0,
            enabled: true,
        },
    }
}

// 親サブStore (DeriveMidStore: Mut) と、孫のリーフ (TestVec: Ref) の同時借用
fn test_parent_substore_vs_grandchild_leaf_conflict() {
    let mut cx = make_cx();
    cx.run(|_: ViewMut<'_, DeriveMidStore>, _: ViewRef<'_, TestVec>| {});
}

// 親サブStore (DeriveMidStore: Ref) と、子サブStore (DeriveLeafStore: Mut) の同時借用
fn test_parent_substore_vs_child_substore_conflict() {
    let mut cx = make_cx();
    let _: (ViewRef<'_, DeriveMidStore>, ViewMut<'_, DeriveLeafStore>) = cx.borrow();
}

// 全フィールド #[view(opaque)] の Store (DeriveDebugStore) の二重借用
// SLOT_COUNT = 1 保証が効いていることの確認
fn test_opaque_only_store_conflict() {
    let mut cx = make_cx();
    cx.run(|_: ViewMut<'_, DeriveDebugStore>, _: ViewRef<'_, DeriveDebugStore>| {});
}

fn main() {
    test_parent_substore_vs_grandchild_leaf_conflict();
    test_parent_substore_vs_child_substore_conflict();
    test_opaque_only_store_conflict();
}
