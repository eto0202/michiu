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

// view_borrow! で不正な種別キーワード
fn err_view_borrow_invalid_kind() {
    let mut cx = DeriveRootContext::default();
    view_borrow!(cx => {
        bad: read TestVec,
    });
}

// view_borrow! の view (...) 内で Mut/Ref 以外を指定
fn err_view_borrow_invalid_view_wrapper() {
    let mut cx = DeriveRootContext::default();
    view_borrow!(cx => {
        v: view (Own<TestVec>, Ref<TestSecondaryMap>),
    });
}

fn main() {
    err_view_borrow_invalid_kind();
    err_view_borrow_invalid_view_wrapper();
}
