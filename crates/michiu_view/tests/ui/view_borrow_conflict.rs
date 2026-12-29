#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use michiu_view::view_borrow;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// view_borrow! 内の ViewMut と View の競合
fn err_view_borrow_conflict() {
    let mut cx = DeriveRootContext::default();
    view_borrow!(cx => {
        m: mut (TestVec, TestFxHashMap),
        v: view (Mut<TestSecondaryMap>, Ref<TestVec>),
    });
    let _ = (m.test_vec.len(), v.test_secondary_map.len());
}

fn main() {
    err_view_borrow_conflict();
}
