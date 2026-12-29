#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// View 内の Ref 要素を narrow_mut() で可変に取り出そうとする（型レベル禁止）
fn err_view_narrow_mut_from_ref_element() {
    let mut vec = TestVec(Vec::new());
    let sec = TestSecondaryMap(SecondaryMap::new());
    let mut v = View::from((&mut vec, &sec));
    let _bad = v.narrow_mut::<TestSecondaryMap, _>();
}

fn main() {
    err_view_narrow_mut_from_ref_element();
}
