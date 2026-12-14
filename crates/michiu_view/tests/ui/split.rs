#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// ViewMut と ViewRef の間で同じカラム (TestVec) が衝突
fn test_split_mut_ref_conflict_must_fail() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut view = ViewMut::from((&mut vec, &mut sec));
    let _: (
        ViewMut<'_, TestVec>,
        ViewRef<'_, (TestVec, TestSecondaryMap)>,
    ) = view.split_view();
}

//  2つの ViewMut の間で同じカラム (TestSec) が衝突
fn test_split_mut_mut_conflict_must_fail() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut view = ViewMut::from((&mut vec, &mut sec));
    let _: (
        ViewMut<'_, (TestVec, TestSecondaryMap)>,
        ViewMut<'_, TestSecondaryMap>,
    ) = view.split_view();
}

//  ViewMut::run() 内の 1つの ViewMut で重複
fn test_view_run_internal_conflict_must_fail() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut view = ViewMut::from((&mut vec, &mut sec));
    view.run(|_: ViewMut<'_, (TestVec, TestVec)>| {});
}

fn main() {
    test_split_mut_ref_conflict_must_fail();
    test_split_mut_mut_conflict_must_fail();
    test_view_run_internal_conflict_must_fail();
}
