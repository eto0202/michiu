#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

//  ViewMut::run() 内の 1つの ViewMut で重複
fn test_view_run_internal_conflict_must_fail() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut view = ViewMut::from((&mut vec, &mut sec));
    view.run(|_: ViewMut<'_, (TestVec, TestVec)>| {});
}

// ビルド時にコンパイルエラーになれば成功
fn test_conflict_substore_and_leaf_must_fail() {
    let mut cx = RootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: MidStore {
            leaf: LeafStore {
                vec: TestVec(Vec::new()),
                fx: TestFxHashMap(FxHashMap::default()),
            },
            sec: TestSecondaryMap(SecondaryMap::new()),
        },
    };
    // MidStore を Mut で借りつつ、配下の TestFxHashMap を Ref で借りようとすると弾かれる
    cx.run(|_: ViewMut<'_, MidStore>, _: ViewRef<'_, TestFxHashMap>| {});
}

fn main() {
    test_view_run_internal_conflict_must_fail();
    test_conflict_substore_and_leaf_must_fail();
}
