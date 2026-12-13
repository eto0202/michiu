#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// 全フィールド opaque の Store でも SLOT_COUNT = 1 なので衝突は検出される
fn test_opaque_store_conflict_must_fail() {
    let mut cx = AutoRootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: AutoMidStore::default(),
        is_dirty: root_cols::IsDirty(false),
        debug: OpaqueDebugStore {
            frame: 1,
            enabled: true,
        },
    };

    cx.run(|_: ViewMut<'_, OpaqueDebugStore>, _: ViewRef<'_, OpaqueDebugStore>| {});
}

fn main() {
    test_opaque_store_conflict_must_fail();
}
