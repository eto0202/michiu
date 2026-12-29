#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// 同名型のフィールド名衝突（alias なし）
#[michiu_view::view_fn]
fn err_duplicate_field_name(_target: ViewMut<'_, (mod_a::Dirty, mod_b::Dirty)>) {}

// 未知の属性オプション
#[michiu_view::view_fn(foo(TestVec = v))]
fn err_unknown_attr(_target: ViewMut<'_, (TestVec, TestSlotMap)>) {}

// パス型以外（非パス型）を alias なしで指定
#[michiu_view::view_fn]
fn err_non_path_type(_target: ViewMut<'_, ((TestVec,), TestSlotMap)>) {}

// View引数が識別子パターンでない（タプル分解や _ ワイルドカード）
#[michiu_view::view_fn]
fn err_non_ident_pat(_: ViewMut<'_, (TestVec, TestSlotMap)>) {}

// 展開後の ViewRef に対する変更がちゃんと弾かれるか
#[michiu_view::view_fn]
fn err_mutate_via_view_ref(deps: ViewRef<'_, (TestVec, TestSecondaryMap)>, k: Key) {
    deps.test_vec.push(k);
}
fn test_mutate_via_view_ref() {
    let mut store = FnTestStore::default();
    let k = store.slots.insert(());

    let deps = store.borrow();
    err_mutate_via_view_ref(deps, k)
}

fn main() {
    err_duplicate_field_name();
    err_unknown_attr();
    err_non_path_type();
    err_non_ident_pat();
    test_mutate_via_view_ref();
}
