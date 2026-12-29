#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// View::narrow() で Mut と Ref が重複
fn err_view_narrow_mut_ref_conflict() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut v = View::from((&mut vec, &mut sec));
    let _sub = v.narrow::<(Mut<TestVec>, Ref<TestVec>), _>();
}

// View::narrow_mut() で同じ要素を2回指定
fn err_view_narrow_mut_duplicate() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut v = View::from((&mut vec, &mut sec));
    let _sub = v.narrow_mut::<(TestVec, TestVec), _>();
}

fn main() {
    err_view_narrow_mut_ref_conflict();
    err_view_narrow_mut_duplicate();
}
