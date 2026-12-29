#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// ネストした Mut<(A, B)> と外側の Ref<A> が重複
fn err_view_nested_mut_vs_ref_conflict() {
    let mut cx = DeriveRootContext::default();
    let _v: View<'_, (Mut<(TestVec, TestFxHashMap)>, Ref<TestVec>)> = cx.borrow();
}

// ネストした Mut<(A, A)> 内部で重複
fn err_view_nested_internal_mut_conflict() {
    let mut cx = DeriveRootContext::default();
    let _v: View<'_, (Mut<(TestVec, TestVec)>, Ref<TestSecondaryMap>)> = cx.borrow();
}

fn main() {
    err_view_nested_mut_vs_ref_conflict();
    err_view_nested_internal_mut_conflict();
}
