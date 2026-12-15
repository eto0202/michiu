#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// r側の TestSlotMap を Mut で借りようとしたためエラー
fn test_pair_cannot_mut_borrow_from_ref_must_fail() {
    let slots = TestSlotMap(SlotMap::with_key());
    let mut vec = TestVec(Vec::new());
    let mut m = ViewMut::from(&mut vec);
    let r = ViewRef::from(&slots);
    (&mut m, r).run(|_: ViewMut<'_, TestSlotMap>| {});
}

// r1 に入っている fx (TestFxHashMap) を ViewMut で取り出そうとしたためエラー
fn test_mut_and_ref_pair_must_fai() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut fx = TestFxHashMap(FxHashMap::default());
    let mut small = TestSmallVec(SmallVec::new());
    let mut hs = TestHashMap(HashMap::new());

    let mut m1 = ViewMut::from((&mut slots, &mut vec));
    let r1 = ViewRef::from((&sec, &fx));
    let mut m2 = ViewMut::from(&mut small);
    let r2 = ViewRef::from(&hs);

    let (m_out, r_out1, r_out2): (
        ViewMut<'_, (TestVec, TestFxHashMap)>,
        ViewRef<'_, TestSlotMap>,
        ViewRef<'_, (TestSecondaryMap, TestSmallVec)>,
    ) = (r1, &mut m1, r2, &mut m2).split_view();
}

fn main() {
    test_pair_cannot_mut_borrow_from_ref_must_fail();
    test_mut_and_ref_pair_must_fai();
}
