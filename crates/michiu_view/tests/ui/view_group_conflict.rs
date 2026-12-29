#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// ViewGroupExt で (&mut m, &mut v) を束ねて同じ要素を可変借用
fn err_view_group_mut_and_view_conflict() {
    let mut vec = TestVec(Vec::new());
    let mut fx = TestFxHashMap(FxHashMap::default());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut m = ViewMut::from(&mut vec);
    let mut v = View::from((&mut fx, &sec));
    let (_m1, _m2): (ViewMut<'_, TestVec>, ViewMut<'_, TestVec>) = (&mut m, &mut v).split_view();
}

fn main() {
    err_view_group_mut_and_view_conflict();
}
