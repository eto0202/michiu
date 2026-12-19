mod common;

use common::*;

use michiu_view::prelude::*;
use rustc_hash::FxHashMap;
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap};
use std::{collections::HashSet, ops::ControlFlow};

#[michiu_view::view_fn]
fn cleanup_and_check(
    mut target: ViewMut<
        '_,
        (
            TestSecondaryMap,
            TestSparseSecondaryMap,
            TestFxHashMap,
            TestHashSet,
        ),
    >,
    k: Key,
) {
    // #[view_fn] 内から一斉削除
    target.visit_mut(&mut Despawn(k));
    assert!(!target.test_secondary_map.contains_key(k));
    assert!(!target.test_fx_hash_map.contains_key(&k));
}

#[test]
fn test_visitor_and_try_visitor() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut sparse = TestSparseSecondaryMap(SparseSecondaryMap::new());
    let mut fx = TestFxHashMap(FxHashMap::default());
    let mut hset = TestHashSet(HashSet::new());

    let k1 = slots.insert(());
    let k2 = slots.insert(());
    sec.insert(k1, 1.0);
    sparse.insert(k1, 2.0);
    fx.insert(k1, 3.0);
    fx.insert(k2, 4.0);
    hset.insert(k1);

    let mut view = ViewMut::from((&mut sec, &mut sparse, &mut fx, &mut hset));

    // try_visit で k2 を持っている最初のマップ型名を取得
    // sec にはなく fx で Break
    let found = view
        .narrow_ref::<(TestSecondaryMap, TestFxHashMap), _>()
        .try_visit(&mut FindFirstHolder(k2));
    assert!(matches!(found, ControlFlow::Break(name) if name.contains("TestFxHashMap")));

    // #[view_fn] の中で一斉削除を実行
    cleanup_and_check(view.reborrow(), k1);
    assert_eq!(fx.len(), 1); // k2 だけ残る
}
