#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// View 内の Mut と ViewMut が衝突
fn err_view_mut_vs_view_mut_conflict() {
    let mut cx = DeriveRootContext::default();
    cx.run(|_v: View<'_, (Mut<TestVec>, Ref<TestSecondaryMap>)>, _m: ViewMut<'_, TestVec>| {});
}

// View 内の Ref と ViewMut が衝突
fn err_view_ref_vs_view_mut_conflict() {
    let mut cx = DeriveRootContext::default();
    cx.run(
        |_v: View<'_, (Mut<TestVec>, Ref<TestSecondaryMap>)>, _m: ViewMut<'_, TestSecondaryMap>| {},
    );
}

// cx.borrow() での (View, ViewMut) 競合
fn err_borrow_view_and_view_mut_conflict() {
    let mut cx = DeriveRootContext::default();
    let (_v, _m): (
        View<'_, (Mut<(TestVec, TestFxHashMap)>, Ref<TestSecondaryMap>)>,
        ViewMut<'_, TestSecondaryMap>,
    ) = cx.borrow();
}

// View から split_view() して (ViewMut, ViewRef) に同じ要素を混ぜる
fn err_view_split_mut_ref_conflict() {
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut v = View::from((&mut vec, &mut sec));
    let (_m, _r): (
        ViewMut<'_, TestVec>,
        ViewRef<'_, (TestVec, TestSecondaryMap)>,
    ) = v.split_view();
}

fn main() {
    err_view_mut_vs_view_mut_conflict();
    err_view_ref_vs_view_mut_conflict();
    err_borrow_view_and_view_mut_conflict();
    err_view_split_mut_ref_conflict();
}
