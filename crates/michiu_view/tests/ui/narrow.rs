#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

fn test_duplicate_narrow_must_fail() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut view = ViewMut::from((&mut vec, &mut sec));
    let _: ViewMut<'_, (TestVec, TestVec)> = view.narrow();
}

fn main() {
    test_duplicate_narrow_must_fail();
}
