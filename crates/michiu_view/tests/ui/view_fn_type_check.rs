#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// ViewRef で渡された TestSmallVec を ViewMut で取り出そうとしたためエラー
fn sub_step_2(
    target: ViewMut<'_, (TestSmallVec, TestVec)>,
    deps: ViewRef<'_, (TestSlotMap, TestSecondaryMap)>,
) {
    let _ = target.unpack();
    let _ = deps.unpack();
}
#[michiu_view::view_fn]
fn test_view_fn_mut_and_ref_pair_must_fai(
    mut target: ViewMut<'_, (TestFxHashMap, TestVec, TestSecondaryMap)>,
    deps: ViewRef<'_, (TestSlotMap, TestSmallVec)>,
) {
    let (m2, r2) = target.with_ref(deps.as_view()).into_split_view();
    sub_step_2(m2, r2);

    (&mut target.as_view(), deps.as_view()).run(sub_step_2);
}

fn main() {
    test_view_fn_mut_and_ref_pair_must_fai();
}
