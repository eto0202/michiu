#![allow(unused, dead_code)]

#[path = "../common/mod.rs"]
mod common;

use common::*;
use michiu_view::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap, new_key_type};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

// #[derive(ViewStore)] マクロ自身の静的ガード

// 同一Store内で通常カラム型（bool）が重複
#[derive(michiu_view::ViewStore)]
pub struct DuplicateColStore {
    pub flag_a: bool,
    pub flag_b: bool,
}

// 同一Store内で NewType (TestVec) が重複
#[derive(michiu_view::ViewStore)]
pub struct DuplicateNewTypeStore {
    pub vec_a: TestVec,
    pub vec_b: TestVec,
}

// 同一フィールドに矛盾した #[view(...)] 属性
#[derive(michiu_view::ViewStore)]
pub struct ConflictingAttrStore {
    #[view(sub, opaque)]
    pub bad: DeriveLeafStore,
}

// ジェネリック付き構造体に #[derive(ViewStore)]
#[derive(michiu_view::ViewStore)]
pub struct GenericStore<T> {
    pub item: T,
}

// 階層跨ぎ・opaque Store に対する借用競合エラー（呼び出し時のエラー）

fn make_cx() -> DeriveRootContext {
    DeriveRootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: DeriveMidStore::default(),
        flag: PlainBoolFlag(false),
        debug: DeriveDebugStore {
            frame: 0,
            enabled: true,
        },
    }
}

fn main() {}
