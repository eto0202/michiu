#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// #[view_fn] の View 内に Mut<>/Ref<> ラッパーなし
#[michiu_view::view_fn]
fn err_view_fn_view_missing_wrapper(_v: View<'_, (Mut<TestVec>, TestSecondaryMap)>) {}

// #[view_fn] の View で Ref 側フィールドを書き換えようとする
#[michiu_view::view_fn]
fn err_view_fn_view_mutate_ref_field(
    mut v: View<'_, (Mut<TestVec>, Ref<TestSecondaryMap>)>,
    k: Key,
) {
    v.test_secondary_map.insert(k, 1.0);
}

// #[view_fn] の View でネストを跨いだフィールド名衝突（alias なし）
#[michiu_view::view_fn]
fn err_view_fn_view_nested_duplicate_name(
    _v: View<'_, (Mut<(mod_a::Dirty, TestVec)>, Ref<mod_b::Dirty>)>,
) {
}

fn main() {
    err_view_fn_view_missing_wrapper();
    err_view_fn_view_mutate_ref_field();
    err_view_fn_view_nested_duplicate_name();
}
