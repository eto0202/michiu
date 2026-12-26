#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// #[view_fn] が生成したメソッドでも Mut/Ref 競合が弾かれるか
fn sub_step_1(
    target: ViewMut<'_, (TestFxHashMap, TestVec)>,
    deps: ViewRef<'_, (TestSlotMap, TestFxHashMap, TestSecondaryMap)>,
) {
    let _ = target.unpack();
    let _ = deps.unpack();
}
#[michiu_view::view_fn]
fn test_view_fn_macro_conflict_must_fail(
    mut target: ViewMut<'_, (TestFxHashMap, TestVec, TestSecondaryMap)>,
    deps: ViewRef<'_, (TestSlotMap, TestSmallVec)>,
) {
    let (m2, r2) = target.with_ref(deps.as_view()).into_split_view();
    sub_step_1(m2, r2);
}

// ローカル構造体の narrow() での重複禁止
#[michiu_view::view_fn]
fn test_view_fn_local_narrow_conflict_must_fail(
    mut target: ViewMut<'_, (TestFxHashMap, TestVec, TestSecondaryMap)>,
) {
    let _: ViewMut<'_, (TestVec, TestVec)> = target.narrow();
}

fn main() {
    test_view_fn_macro_conflict_must_fail();
    test_view_fn_local_narrow_conflict_must_fail();
}
