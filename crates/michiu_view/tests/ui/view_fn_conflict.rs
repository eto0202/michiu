#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// #[view_fn] 付きの関数を store.run() した際も Mut/Ref 競合が弾かれるか
#[michiu_view::view_fn]
fn err_conflict_fn(
    mut target: ViewMut<'_, (TestVec, TestSecondaryMap)>,
    deps: ViewRef<'_, (TestVec, TestSlotMap)>,
) {
    let _ = (target.test_vec.len(), deps.test_slot_map.len());
}
fn test_view_fn_run_conflict_must_fail() {
    let mut store = FnTestStore::default();
    store.run(err_conflict_fn);
}

fn main() {
    test_view_fn_run_conflict_must_fail();
}
