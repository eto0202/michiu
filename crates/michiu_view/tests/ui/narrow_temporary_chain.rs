#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// narrow() は一時値 ViewMut<'_, C> を返すため、チェーンした参照を変数に持ち出せない
fn err_narrow_mut_temporary_chain() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut vec = TestVec(Vec::new());
    let k = slots.insert(());
    sec.insert(k, 10.0);
    let mut target = ViewMut::from((&mut sec, &mut vec));
    let val_mut = target.narrow::<TestSecondaryMap, _>().get_mut(k);
    assert_eq!(val_mut, Some(&mut 10.0));
}

// ViewMut::narrow_ref() も一時値 ViewRef<'_, C> を返すため同様にエラーになる
fn err_narrow_ref_temporary_chain() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut vec = TestVec(Vec::new());
    let k = slots.insert(());
    sec.insert(k, 10.0);
    let target = ViewMut::from((&mut sec, &mut vec));
    let val_ref = target.narrow_ref::<TestSecondaryMap, _>().get(k);
    assert_eq!(val_ref, Some(&10.0));
}
fn main() {
    err_narrow_mut_temporary_chain();
    err_narrow_ref_temporary_chain();
}
