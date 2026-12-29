#![expect(clippy::cast_precision_loss)]

mod common;

use common::*;

use michiu_view::{prelude::*, view_borrow, view_split, view_struct};
use rustc_hash::{FxHashMap, FxHashSet};
use slotmap::{SecondaryMap, SlotMap, SparseSecondaryMap};
use smallvec::SmallVec;
use std::collections::{HashMap, HashSet};

fn spawn_entity(
    target: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap, TestFxHashMap)>,
    val: f32,
) -> Key {
    let (slots, vec, sec, fx) = target.unpack();
    let k = slots.insert(());
    vec.push(k);
    sec.insert(k, val);
    fx.insert(k, val * 2.0);
    k
}

fn read_single(deps: ViewRef<'_, TestSecondaryMap>, k: Key) -> f32 {
    let sec = deps.unpack();
    sec[k] // deps[k]
}

fn update_reversed(target: ViewMut<'_, (TestFxHashMap, TestSecondaryMap)>, k: Key) {
    let (fx, sec) = target.unpack();
    if let Some(v) = fx.get_mut(&k) {
        *v += sec[k];
    }
}

#[test]
fn test_view_and_narrow() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut sparse = TestSparseSecondaryMap(SparseSecondaryMap::new());
    let mut vec = TestVec(Vec::new());
    let mut small = TestSmallVec(SmallVec::new());
    let mut hash = TestHashMap(HashMap::new());
    let mut hset = TestHashSet(HashSet::new());
    let mut fx = TestFxHashMap(FxHashMap::default());
    let mut fxset = TestFxHashSet(FxHashSet::default());

    // 9個まとめた大きな ViewMut を構築
    let mut big_mut = ViewMut::from((
        &mut slots,
        &mut sec,
        &mut sparse,
        &mut vec,
        &mut small,
        &mut hash,
        &mut hset,
        &mut fx,
        &mut fxset,
    ));

    // narrow() + reborrow() 感覚で順番違いのサブセットを渡す
    let k1 = spawn_entity(big_mut.narrow(), 10.0);
    let k2 = spawn_entity(big_mut.narrow(), 20.0);

    // 逆順の narrow()
    update_reversed(big_mut.narrow(), k1);

    // narrow_ref() で単体（タプルなし）の読み取りビューとして渡す
    assert_eq!(read_single(big_mut.narrow_ref(), k1), 10.0);
    assert_eq!(read_single(big_mut.narrow_ref(), k2), 20.0);

    // () 空タプルへの narrow
    let _: ViewMut<'_, ()> = big_mut.narrow();

    // unpack して最終値確認
    let (_, _, _, vec_ref, _, _, _, fx_ref, _) = big_mut.unpack();
    assert_eq!(vec_ref.len(), 2);
    assert_eq!(fx_ref[&k1], 30.0); // 10*2 + 10 = 30
}

// ============================================================================
// ============================================================================

fn sub_mut_and_ref(
    target: ViewMut<'_, (TestFxHashMap, TestSecondaryMap)>,
    deps: ViewRef<'_, (TestVec, TestSlotMap)>,
    bonus: f32,
) -> usize {
    let (fx, sec) = target.unpack();
    let (vec, slots) = deps.unpack();

    for &k in vec.iter() {
        if let Some(&val) = sec.get(k) {
            fx.insert(k, val + bonus);
        }
    }
    slots.len()
}

fn sub_two_muts(mut m1: ViewMut<'_, TestVec>, mut m2: ViewMut<'_, TestSmallVec>, k: Key) {
    m1.push(k); // m1.unpack().push(k);
    m2.push(k); // m2.unpack().push(k);
}

#[test]
fn test_view_split_and_run() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut vec = TestVec(Vec::new());
    let mut fx = TestFxHashMap(FxHashMap::default());
    let mut small = TestSmallVec(SmallVec::new());

    let k1 = slots.insert(());
    let k2 = slots.insert(());
    vec.push(k1);
    vec.push(k2);
    sec.insert(k1, 10.0);
    sec.insert(k2, 20.0);

    let mut big_mut = ViewMut::from((&mut slots, &mut sec, &mut vec, &mut fx, &mut small));

    // split() で (ViewMut, ViewRef) に分割（型注釈なし・子関数の引数から型推論）
    {
        let (sub_mut, sub_ref) = big_mut.split_view();
        let count = sub_mut_and_ref(sub_mut, sub_ref, 5.0);
        assert_eq!(count, 2);
    }
    assert_eq!(big_mut.narrow_ref::<TestFxHashMap, _>().unpack()[&k1], 15.0);
    assert_eq!(big_mut.narrow_ref::<TestFxHashMap, _>().unpack()[&k2], 25.0);

    // ViewMut::run() でクロージャを直接実行（戻り値あり）
    let total = big_mut.run(
        |m: ViewMut<'_, (TestFxHashMap, TestSecondaryMap)>,
         r: ViewRef<'_, (TestVec, TestSlotMap)>| { sub_mut_and_ref(m, r, 100.0) },
    );
    assert_eq!(total, 2);
    assert_eq!(
        // big_mut.narrow_ref::<TestFxHashMap, _>().unpack()[&k1]
        big_mut.narrow_ref::<TestFxHashMap, _>()[&k1],
        110.0
    );

    // split() で (ViewMut, ViewMut) に互いに素な分割
    {
        // let k3 = big_mut.narrow::<TestSlotMap, _>().unpack().insert(());
        let k3 = big_mut.narrow::<TestSlotMap, _>().insert(());
        let (m1, m2) = big_mut.split_view();
        sub_two_muts(m1, m2, k3);
    }
    // big_mut.narrow_ref::<TestVec, _>().unpack().len()
    assert_eq!(big_mut.narrow_ref::<TestVec, _>().len(), 3);
    assert_eq!(big_mut.narrow_ref::<TestSmallVec, _>().len(), 1);

    // 3引数 split() & ViewRef 同士の重複
    // TestVec が outer_ref と inner_deps の両方に存在
    big_mut.run(
        |outer_ref: ViewRef<'_, TestVec>,
         mut inner_mut: ViewMut<'_, TestFxHashMap>,
         inner_deps: ViewRef<'_, (TestVec, TestSecondaryMap)>| {
            let (vec_ref, sec_ref) = inner_deps.unpack();
            for &id in outer_ref.iter() {
                // outer_ref.unpack().iter()
                if let Some(&v) = sec_ref.get(id) {
                    // inner_mut.reborrow().unpack().insert()
                    inner_mut.insert(id, v * (vec_ref.len() as f32));
                }
            }
        },
    );
    // big_mut.narrow_ref::<TestFxHashMap, _>().unpack()[&k1]
    assert_eq!(big_mut.narrow_ref::<TestFxHashMap, _>()[&k1], 30.0); // 10.0 * 3

    // 単体カラムや空タプル () を含む split()
    let (single_mut, empty_ref): (ViewMut<'_, TestVec>, ViewRef<'_, ()>) = big_mut.split_view();
    assert_eq!(single_mut.len(), 3); // single_mut.unpack().len()
    let () = empty_ref.unpack();
}

// ============================================================================
// ============================================================================

fn inner_update(
    k: Key,
    target: ViewMut<'_, TestFxHashMap>,
    deps: ViewRef<'_, (TestVec, TestSecondaryMap)>,
) {
    let fx = target.unpack();
    let (vec, sec) = deps.unpack();
    if !vec.is_empty() {
        fx.insert(k, sec[k] * 10.0);
    }
}

#[test]
fn test_nested_context_run() {
    let mut cx = RootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: MidStore {
            leaf: LeafStore {
                vec: TestVec(Vec::new()),
                fx: TestFxHashMap(FxHashMap::default()),
            },
            sec: TestSecondaryMap(SecondaryMap::new()),
        },
    };

    // 3階層下まで貫通して初期化
    let k = cx.run(
        |target: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap)>| {
            let (slots, vec, sec) = target.unpack();
            let k = slots.insert(());
            vec.push(k);
            sec.insert(k, 5.0);
            k
        },
    );

    // for_each_visibility パターン（3引数 + ViewRef同士の TestVec 重複許可）
    cx.run(
        |outer_ref: ViewRef<'_, TestVec>,
         mut inner_mut: ViewMut<'_, TestFxHashMap>,
         inner_ref: ViewRef<'_, (TestVec, TestSecondaryMap)>| {
            for &_id in outer_ref.iter() {
                // outer_ref.unpack().iter()
                inner_update(k, inner_mut.reborrow(), inner_ref);
            }
        },
    );

    // サブStore (LeafStore) ごと借用
    cx.run(|leaf_ref: ViewRef<'_, LeafStore>| {
        // let leaf = leaf_ref.unpack();
        // assert_eq!(leaf.fx[&k], 50.0);
        assert_eq!(leaf_ref.fx[&k], 50.0);
    });
}

// ============================================================================
// ============================================================================

fn direct_read(deps: ViewRef<'_, TestSecondaryMap>, k: Key) -> f32 {
    deps[k] // deps.unpack()[k]
}

#[test]
fn test_direct_borrow() {
    let mut cx = RootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: MidStore {
            leaf: LeafStore {
                vec: TestVec(Vec::new()),
                fx: TestFxHashMap(FxHashMap::default()),
            },
            sec: TestSecondaryMap(SecondaryMap::new()),
        },
    };

    // 返り値型注釈だけで直接取り出し
    let init_view: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap)> = cx.borrow();
    let (slots, vec, sec) = init_view.unpack();
    let k = slots.insert(());
    vec.push(k);
    sec.insert(k, 42.0);
    // init_view の最後の使用が終わると NLL で cx の借用が即解除される

    // 関数引数に直接 cx.borrow() を渡す
    assert_eq!(direct_read(cx.borrow(), k), 42.0);

    // 3引数タプルで同時取り出し
    // 外側ループ内で早期returnや?も自由に書ける
    let (outer, mut fx_mut, sec_ref): (
        ViewRef<'_, TestVec>,
        ViewMut<'_, TestFxHashMap>,
        ViewRef<'_, TestSecondaryMap>,
    ) = cx.borrow();

    for &id in outer.unpack().iter() {
        // fx_mut.reborrow().unpack().insert(id, sec_ref.unpack()[id] * 2.0);
        fx_mut.insert(id, sec_ref[id] * 2.0);
    }

    let leaf: ViewRef<'_, LeafStore> = cx.borrow();
    assert_eq!(leaf.fx[&k], 84.0); // assert_eq!(leaf.unpack().fx[&k], 84.0);
}

// ============================================================================
// ============================================================================

// 1: TestVec と TestSecondaryMap を書き換え、TestSlotMap を読む
fn step1_write(
    target: ViewMut<'_, (TestVec, TestSecondaryMap)>,
    deps: ViewRef<'_, TestSlotMap>,
    k: Key,
) {
    let (vec, sec) = target.unpack();
    // let slots = deps.unpack();
    // if slots.contains_key(k) {
    if deps.contains_key(k) {
        vec.push(k);
        sec.insert(k, 100.0);
    }
}

// 2: 1で書き換えた TestSecondaryMap を今度はRef側に混ぜて読み、TestFxHashMap を更新
fn step2_read_and_write(
    target: ViewMut<'_, TestFxHashMap>,
    deps: ViewRef<'_, (TestSecondaryMap, TestSlotMap, TestSmallVec)>,
    k: Key,
) {
    let fx = target.unpack();
    let (sec, slots, small) = deps.unpack();
    if slots.contains_key(k) {
        fx.insert(k, sec[k] + (small.len() as f32));
    }
}

fn parent_pipeline(
    mut m: ViewMut<'_, (TestVec, TestSecondaryMap, TestFxHashMap)>,
    r: ViewRef<'_, (TestSlotMap, TestSmallVec)>,
    k: Key,
) {
    // split_view() なら型注釈ゼロで step1_write の引数から自動推論
    {
        let (sub_mut, sub_ref) = (&mut m, r).split_view();
        step1_write(sub_mut, sub_ref, k);
    }

    // 続けてフェーズ2もそのまま呼べる
    // ブロック不要、NLLで即解放される
    let (fx_mut, mixed_ref) = (&mut m, r).split_view();
    step2_read_and_write(fx_mut, mixed_ref, k);

    // もし run() のクロージャで書く場合は、ViewMut / ViewRef だけ明示する
    (&mut m, r).run(|sub_mut: ViewMut<'_, _>, sub_ref: ViewRef<'_, _>| {
        step2_read_and_write(sub_mut, sub_ref, k);
    });
}

#[test]
fn test_pair_reorganize() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut fx = TestFxHashMap(FxHashMap::default());
    let mut small = TestSmallVec(SmallVec::new());

    let k = slots.insert(());
    small.push(k);

    let m = ViewMut::from((&mut vec, &mut sec, &mut fx));
    let r = ViewRef::from((&slots, &small));

    parent_pipeline(m, r, k);
    assert_eq!(fx[&k], 101.0);
}

#[test]
fn test_macro_generated_stores() {
    let mut cx = AutoRootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: AutoMidStore::default(),
        is_dirty: root_cols::IsDirty(false),
        debug: OpaqueDebugStore {
            frame: 1,
            enabled: true,
        },
    };

    let k = cx.run(
        |target: ViewMut<
            '_,
            (
                TestSlotMap,
                leaf_cols::VecCol,
                TestSecondaryMap,
                root_cols::IsDirty,
            ),
        >,
         deps: ViewRef<'_, OpaqueDebugStore>| {
            let (slots, vec, sec, is_dirty) = target.unpack();

            let k = slots.insert(());
            // let debug = deps.unpack();
            if deps.enabled {
                // debug.enabled
                vec.push(k);
                sec.insert(k, deps.frame as f32 * 10.0); // debug.frame
                is_dirty.0 = true;
            }
            k
        },
    );

    cx.run(
        |mut fx: ViewMut<'_, leaf_cols::FxCol>, sec: ViewRef<'_, TestSecondaryMap>| {
            // fx.unpack().insert(k, sec.unpack()[k] + 5.0);
            fx.insert(k, sec[k] + 5.0);
        },
    );

    let leaf_ref: ViewRef<'_, AutoLeafStore> = cx.borrow();
    // assert_eq!(leaf_ref.unpack().fx[&k], 15.0);
    assert_eq!(leaf_ref.fx[&k], 15.0);
}

#[test]
fn test_derive_store_hierarchy() {
    let mut cx = DeriveRootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: DeriveMidStore::default(),
        flag: PlainBoolFlag(false),
        debug: DeriveDebugStore {
            frame: 7,
            enabled: true,
        },
    };

    let k = cx.run(
        |target: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap, PlainBoolFlag)>,
         deps: ViewRef<'_, DeriveDebugStore>| {
            let (slots, vec, sec, flag) = target.unpack();
            let k = slots.insert(());
            // let debug = deps.unpack();
            if deps.enabled {
                // debug.enabled
                vec.push(k);
                sec.insert(k, deps.frame as f32); // debug.frame
                flag.0 = true;
            }
            k
        },
    );

    let leaf: ViewRef<'_, DeriveLeafStore> = cx.borrow();
    assert_eq!(leaf.vec.len(), 1); // assert_eq!(leaf.unpack().vec.len(), 1);
    let flag_ref: ViewRef<'_, PlainBoolFlag> = cx.borrow();
    assert!(flag_ref.0); // assert!(flag_ref.unpack().0);
    let sec_ref: ViewRef<'_, TestSecondaryMap> = cx.borrow();
    assert_eq!(sec_ref[k], 7.0); // assert_eq!(sec_ref.unpack()[k], 7.0);
}

// タプル(ローカル構造体) + 単体(直接展開) の基本パターン
#[michiu_view::view_fn]
fn spawn_and_loop(
    mut target: ViewMut<'_, (TestSlotMap, TestVec, TestSecondaryMap)>,
    deps: ViewRef<'_, DeriveDebugStore>,
) -> Key {
    let k = target.test_slot_map.insert(());
    target.test_vec.push(k);

    // フィールド分割借用なので、vec をイテレートしながら sec を書き換えても完全に通る
    for &id in target.test_vec.iter() {
        if deps.enabled {
            target.test_secondary_map.insert(id, deps.frame as f32);
        }
    }
    k
}

// 子関数呼び出し
// 手元のフィールドからそのまま ViewMut / ViewRef を組み立て
#[michiu_view::view_fn]
fn sub_step(
    mut target: ViewMut<'_, TestFxHashMap>,
    deps: ViewRef<'_, (TestVec, TestSecondaryMap)>,
) {
    for &id in deps.test_vec.iter() {
        if let Some(&v) = deps.test_secondary_map.get(id) {
            target.insert(id, v * 10.0);
        }
    }
}
fn dummy_sub_step_1(
    target: ViewMut<'_, TestFxHashMap>,
    deps: ViewRef<'_, (TestVec, TestSecondaryMap)>,
) {
    let _ = target.unpack();
    let _ = deps.unpack();
}
fn dummy_sub_step_2(
    target: ViewMut<'_, (TestFxHashMap, TestVec)>,
    deps: ViewRef<'_, (TestSlotMap, TestSecondaryMap)>,
) {
    let _ = target.unpack();
    let _ = deps.unpack();
}

#[michiu_view::view_fn]
fn parent_with_subcall(
    mut target: ViewMut<'_, (TestFxHashMap, TestVec, TestSecondaryMap)>,
    deps: ViewRef<'_, (TestSlotMap, TestSmallVec)>,
) {
    // target 単体内で閉じた呼び出し
    // そのまま 1行で何回でも呼べる
    target.run(sub_step);
    target.run(sub_step);

    // split_view() で分けて渡すこともできる
    // 追加引数があってもOK
    let (sub_m, sub_r) = target.split_view();
    sub_step(sub_m, sub_r);

    // 手元のフィールドから直接 ViewMut / ViewRef を渡す
    dummy_sub_step_1(
        (&mut *target.test_fx_hash_map).into(),
        (&*target.test_vec, &*target.test_secondary_map).into(),
    );

    // target と deps の両方を混ぜて渡したいとき
    let (m2, r2) = target.with_ref(deps.as_view()).into_split_view();
    dummy_sub_step_2(m2, r2);

    // run() で1発呼び出し
    (&mut target.as_view(), deps.as_view()).run(dummy_sub_step_2);
}

// 別モジュールの同名型衝突を alias(...) で解決
#[michiu_view::view_fn(alias(mod_a::Dirty = dirty_a, mod_b::Dirty = dirty_b))]
fn toggle_dirties(mut target: ViewMut<'_, (mod_a::Dirty, mod_b::Dirty)>) {
    target.dirty_a.0 = true;
    target.dirty_b.0 = true;
}

#[test]
fn test_view_fn_macro() {
    let mut store = FnTestStore {
        slots: TestSlotMap(SlotMap::with_key()),
        vec: TestVec(Vec::new()),
        sec: TestSecondaryMap(SecondaryMap::new()),
        fx: TestFxHashMap(FxHashMap::default()),
        small: TestSmallVec(SmallVec::new()),
        debug: DeriveDebugStore {
            frame: 3,
            enabled: true,
        },
        dirty_a: mod_a::Dirty(false),
        dirty_b: mod_b::Dirty(false),
    };

    let k = store.run(spawn_and_loop);
    store.run(parent_with_subcall);
    store.run(toggle_dirties);

    let (fx_ref, da, db): (
        ViewRef<'_, TestFxHashMap>,
        ViewRef<'_, mod_a::Dirty>,
        ViewRef<'_, mod_b::Dirty>,
    ) = store.borrow();

    assert_eq!(fx_ref[&k], 30.0); // assert_eq!(fx_ref.unpack()[&k], 30.0);
    assert!(da.0 && db.0); // assert!(da.unpack().0 && db.unpack().0);
}

// ============================================================================
// ViewRef と ViewMut の 結合
// 入力: 4個まで
// 出力: 4個まで
// 1つの ViewRef/ViewMut の中に入れられるカラム数: view-* feature の上限まで
// たとえば 15カラム持つ r1 と 15カラム持つ r2 を結合して 30カラムの ViewRef を作ることも可能
// ============================================================================

fn sum_merged(deps: ViewRef<'_, (TestVec, TestSecondaryMap, TestSmallVec)>) -> f32 {
    let (vec, sec, small) = deps.unpack();
    let mut sum = small.len() as f32;
    for &k in vec.iter() {
        if let Some(&v) = sec.get(k) {
            sum += v;
        }
    }
    sum
}

#[test]
fn test_deref_ergonomics_and_ref_pair() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut fx = TestFxHashMap(FxHashMap::default());
    let mut small = TestSmallVec(SmallVec::new());
    let mut hs = TestHashMap(HashMap::new());

    let k = slots.insert(());
    sec.insert(k, 10.0);
    small.push(k);

    let mut big = ViewMut::from((&mut vec, &mut fx, &mut sec, &mut small, &mut hs));

    // 単体 ViewMut / ViewRef に対して unpack() も reborrow() も不要で直接メソッドを呼べる
    big.run(
        |mut vec_mut: ViewMut<'_, TestVec>,
         mut fx_mut: ViewMut<'_, TestFxHashMap>,
         sec_ref: ViewRef<'_, TestSecondaryMap>| {
            vec_mut.push(k); // unpack() 不要
            for &id in vec_mut.iter() {
                // unpack() 不要
                if let Some(&v) = sec_ref.get(id) {
                    // unpack() 不要
                    fx_mut.insert(id, v * (vec_mut.len() as f32)); // reborrow().unpack() 不要
                }
            }
        },
    );

    assert_eq!(fx[&k], 10.0);

    // 独立した4つの ViewRef を合体して子関数へ渡す
    let r1 = ViewRef::from((&vec, &fx));
    let r2 = ViewRef::from((&sec, &small));
    let r3 = ViewRef::from(&slots);
    let r4 = ViewRef::from(&hs);

    // 引数位置で直接 split_view() して渡せる
    assert_eq!(sum_merged((r1, r2, r3, r4).split_view()), 11.0);
    // run() でもOK
    assert_eq!((r1, r2).run(sum_merged), 11.0);
}

fn mut_and_ref_pair(
    target: ViewMut<'_, (TestVec, TestFxHashMap)>,
    r1: ViewRef<'_, TestSlotMap>,
    r2: ViewRef<'_, (TestSecondaryMap, TestSmallVec)>,
) -> usize {
    let _ = target.unpack();
    let _ = r2.unpack();
    r1.len()
}

#[test]
fn test_unordered_4_views_split() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut fx = TestFxHashMap(FxHashMap::default());
    let mut small = TestSmallVec(SmallVec::new());

    let k = slots.insert(());
    sec.insert(k, 10.0);
    small.push(k);

    // 独立した4つの View（順不同で Mut / Ref を用意）
    let r1 = ViewRef::from((&sec, &small));
    let mut m1 = ViewMut::from(&mut vec);
    let r2 = ViewRef::from(&slots);
    let mut m2 = ViewMut::from(&mut fx);

    // 順不同の4入力（Ref -> Mut -> Ref -> Mut）から組み替え
    let (m_out, r_out1, r_out2) = (r1, &mut m1, r2, &mut m2).split_view();
    assert_eq!(mut_and_ref_pair(m_out, r_out1, r_out2), 1);
}

fn read_only_helper(cx: &DeriveRootContext, k: Key) -> (bool, f32) {
    // &Context のまま、Deref 経由で unpack() なしにそのまま読める
    let flag = cx.borrow_ref::<PlainBoolFlag, _>().0;
    let val = borrow_ref!(cx, TestSecondaryMap)[k];
    (flag, val)
}

#[test]
fn test_borrow_ref_and_mut() {
    let mut cx = DeriveRootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: DeriveMidStore::default(),
        flag: PlainBoolFlag(false),
        debug: DeriveDebugStore {
            frame: 10,
            enabled: true,
        },
    };

    let k = cx.borrow_mut::<TestSlotMap, _>().insert(());
    cx.borrow_mut::<TestSecondaryMap, _>().insert(k, 123.0);
    borrow_mut!(&mut cx, PlainBoolFlag).0 = true;

    assert_eq!(read_only_helper(&cx, k), (true, 123.0));

    // 複数同時に borrow_ref しても衝突しない（&self 同士）
    let r1 = cx.borrow_ref::<TestSecondaryMap, _>();
    let r2 = borrow_ref!(&cx, PlainBoolFlag);
    assert_eq!((r1[k], r2.0), (123.0, true));
}

fn inner_process(target: ViewMut<'_, (TestSecondaryMap, TestVec)>, k: Key) {
    let (sec, vec) = target.unpack();
    if let Some(v) = sec.get_mut(k) {
        *v += vec.len() as f32;
    }
}

// ViewRef::view() は元の寿命 'a を保ったまま直接 &'a を返せる
// （narrow() で同じことをするには .unpack() が必要になる）
fn get_sec_value(deps: ViewRef<'_, (TestVec, TestSecondaryMap)>, k: Key) -> Option<&f32> {
    deps.view::<TestSecondaryMap, _>().get(k)
}

#[test]
fn test_col_vs_narrow() {
    let mut slots = TestSlotMap(SlotMap::with_key());
    let mut vec = TestVec(Vec::new());
    let mut sec = TestSecondaryMap(SecondaryMap::new());
    let mut fx = TestFxHashMap(FxHashMap::default());

    let k = slots.insert(());
    vec.push(k);
    sec.insert(k, 10.0);
    fx.insert(k, 1.0);

    let mut target = ViewMut::from((&mut sec, &mut vec, &mut fx));

    // narrow() との違いはチェーンして参照を変数に保持できる点。
    // view_mut() は `&mut target` に直結した `&mut TestSecondaryMap` を返すため、
    // セミコロンをまたいで要素への参照 `val_mut` を保持できる。
    let Some(val_mut) = target.view_mut::<TestSecondaryMap, _>().get_mut(k) else {
        return;
    };
    *val_mut += 5.0; // 10.0 -> 15.0
    // （ここで val_mut の最終使用が終わり、NLL で target の借用が解除される）

    // narrow() との使い分け。サブ関数には narrow() + reborrow() で渡す。
    // target 自体は消費されていないため、そのままサブ関数へサブViewを切り出して渡せる。
    inner_process(target.narrow(), k); // 15.0 + 1.0 (vec.len) = 16.0

    // 再度 view_mut() / view() で引き直して後半処理
    if let Some(val_mut) = target.view_mut::<TestSecondaryMap, _>().get_mut(k) {
        *val_mut *= 2.0; // 16.0 * 2.0 = 32.0
    }

    // 読み取り時も view() ならチェーンして変数束縛が可能
    let current = target.view::<TestSecondaryMap, _>().get(k).copied();
    assert_eq!(current, Some(32.0));

    // ViewRef::view() による 'a 寿命維持のテスト
    let view_ref = target.narrow_ref::<(TestVec, TestSecondaryMap), _>();
    let val_ref: Option<&f32> = get_sec_value(view_ref, k);
    assert_eq!(val_ref, Some(&32.0));
}

#[michiu_view::view_fn]
#[allow(clippy::type_complexity)]
fn mixed_update(mut v: View<'_, (Mut<(TestVec, TestFxHashMap)>, Ref<TestSecondaryMap>)>, k: Key) {
    v.test_vec.push(k);
    if let Some(&val) = v.test_secondary_map.get(k) {
        v.test_fx_hash_map.insert(k, val * 2.0);
    }
}

#[test]
fn test_view_macros_all() {
    let mut cx = DeriveRootContext {
        slots: TestSlotMap(SlotMap::with_key()),
        mid: DeriveMidStore::default(),
        flag: PlainBoolFlag(false),
        debug: DeriveDebugStore {
            frame: 10,
            enabled: true,
        },
    };
    let k = cx.borrow_mut::<TestSlotMap, _>().insert(());
    cx.borrow_mut::<TestSecondaryMap, _>().insert(k, 10.0);

    // view_borrow! で借用＋ローカル構造体展開を一発で行う
    view_borrow!(cx => {
        slots: ref TestSlotMap,
        v: view (Mut<(TestVec, TestFxHashMap)>, Ref<TestSecondaryMap>),
    });
    assert!(slots.contains_key(k));

    // view_split! で親ローカル構造体 v から分割＋展開
    view_split!(v => {
        m: mut (TestVec, TestFxHashMap),
        r: ref TestSecondaryMap,
    });
    m.test_vec.push(k);
    m.test_fx_hash_map.insert(k, r[k] * 3.0);

    // view_struct! で手元の既存変数を展開
    let raw_m: ViewMut<'_, (TestVec, TestFxHashMap)> = cx.borrow();
    view_struct!(raw_m: mut (TestVec, TestFxHashMap));
    assert_eq!(raw_m.test_fx_hash_map[&k], 30.0);

    // View<> への変換
    let (mut target, deps): (ViewMut<(TestVec, TestFxHashMap)>, ViewRef<TestSecondaryMap>) =
        cx.borrow();
    let view = (&mut target, deps).split_view();
    mixed_update(view, k); // TestSecondaryMap: 10 * 2

    // View から ViewRef / ViewMut への変換
    let mut view: View<Mut<TestFxHashMap>> = cx.borrow();
    let _view_ref: ViewRef<TestFxHashMap> = view.split_view();
    let view_mut: ViewMut<TestFxHashMap> = view.as_view_mut();
    assert_eq!(view_mut.unpack()[&k], 20.0);
}
