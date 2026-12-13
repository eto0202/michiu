#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// r側の TestSlotMap を Mut で借りようとしたためエラー
fn test_pair_cannot_mut_borrow_from_ref_must_fail() {
    let slots = TestSlotMap(SlotMap::with_key());
    let mut vec = TestVec(Vec::new());
    let mut m = ViewMut::from(&mut vec);
    let r = ViewRef::from(&slots);
    (&mut m, r).run(|_: ViewMut<'_, TestSlotMap>| {});
}

fn main() {
    test_pair_cannot_mut_borrow_from_ref_must_fail();
}
