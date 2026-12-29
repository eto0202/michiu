#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use michiu_view::{view_split, view_struct};
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// view_split! での Mut/Ref 競合
fn err_view_split_conflict() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut parent = View::from((&mut vec, &mut sec));
    view_split!(parent => {
        sub_m: mut TestVec,
        sub_r: ref TestVec,
    });
    let _ = (sub_m.len(), sub_r.len());
}

// view_split! で Ref のみの親から mut を切り出す
fn err_view_split_mut_from_ref_parent() {
    let vec = TestVec(Vec::new());
    let sec = TestSecondaryMap(SecondaryMap::new());
    let parent = ViewRef::from((&vec, &sec));
    view_split!(parent => {
        sub_m: mut TestVec,
    });
    let _ = sub_m.len();
}

// view_struct! でのフィールド名衝突（as 別名なし）と Ref 書き換え
fn err_view_struct_duplicate_name() {
    let mut a = mod_a::Dirty(false);
    let b = mod_b::Dirty(false);
    let v = View::from((&mut a, &b));
    view_struct!(v: view (Mut<mod_a::Dirty>, Ref<mod_b::Dirty>));
    let _ = v.dirty;
}

fn main() {
    err_view_split_conflict();
    err_view_split_mut_from_ref_parent();
    err_view_struct_duplicate_name();
}
