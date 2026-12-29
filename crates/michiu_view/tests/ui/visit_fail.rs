#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// ViewRef から visit_mut() / try_visit_mut() は呼べない
fn err_visit_mut_on_view_ref() {
    let sec = TestSecondaryMap(SecondaryMap::new());
    let fx = TestFxHashMap(FxHashMap::default());
    let view = ViewRef::from((&sec, &fx));
    let mut slots = TestSlotMap(SlotMap::with_key());
    let k = slots.insert(());
    view.visit_mut(&mut Despawn(k));
}

// #[view_fn] の ViewRef ローカル構造体からも visit_mut() は呼べない
#[michiu_view::view_fn]
fn err_view_fn_visit_mut_on_view_ref(deps: ViewRef<'_, (TestSecondaryMap, TestFxHashMap)>, k: Key) {
    deps.visit_mut(&mut Despawn(k));
}

// Visitor トレイトを未実装の型（TestSlotMap）が混ざっていたら弾かれる
fn err_visit_mut_missing_trait_impl() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let k = slots.insert(());
    let mut view = ViewMut::from((&mut slots, &mut sec));
    view.visit_mut(&mut Despawn(k));
}

// #[view_fn] のローカル構造体経由でも未実装型の混入は弾かれる
#[michiu_view::view_fn]
fn err_view_fn_visit_mut_missing_trait_impl(
    mut target: ViewMut<'_, (TestSlotMap, TestSecondaryMap)>,
    k: Key,
) {
    target.visit_mut(&mut Despawn(k));
}

// ViewRef を合成した MutRefPair（with_ref）に対して visit_mut() は呼べない
fn err_visit_mut_on_mut_ref_pair() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let fx = TestFxHashMap(FxHashMap::default());
    let k = slots.insert(());
    let m = ViewMut::from(&mut sec);
    let r = ViewRef::from(&fx);
    let mut combined = m.with_ref(r);
    combined.visit_mut(&mut Despawn(k));
    // 読み取り専用の combined.visit(...) なら正常に通る
}

fn main() {}
