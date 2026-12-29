#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// 同一 View 内で Mut 同士が重複
fn err_view_internal_mut_mut_conflict() {
    let mut cx = DeriveRootContext::default();
    let _v: View<'_, (Mut<TestVec>, Mut<TestVec>)> = cx.borrow();
}

// 同一 View 内で Mut と Ref が重複
fn err_view_internal_mut_ref_conflict() {
    let mut cx = DeriveRootContext::default();
    cx.run(|_v: View<'_, (Mut<TestVec>, Ref<TestVec>)>| {});
}

// View 内で親Store丸ごと (Mut) と配下カラム (Ref) が重複
fn err_view_substore_and_leaf_conflict() {
    let mut cx = DeriveRootContext::default();
    let _v: View<'_, (Mut<DeriveMidStore>, Ref<TestSecondaryMap>)> = cx.borrow();
}

fn main() {
    err_view_internal_mut_mut_conflict();
    err_view_internal_mut_ref_conflict();
    err_view_substore_and_leaf_conflict();
}
