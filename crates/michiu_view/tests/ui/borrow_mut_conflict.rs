#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

fn test_borrow_mut_conflict_must_fail() {
    let mut cx = DeriveRootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: DeriveMidStore::default(),
        flag: PlainBoolFlag(false),
        debug: DeriveDebugStore {
            frame: 10,
            enabled: true,
        },
    };
    let _ = cx.borrow_mut::<(DeriveMidStore, TestSecondaryMap), _>();
}
fn main() {
    test_borrow_mut_conflict_must_fail();
}
