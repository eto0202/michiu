#![expect(clippy::panic, clippy::unwrap_used, clippy::expect_used)]

use super::*;
use crate::{
    DebugStore, MichiuInspector, MichiuTrace, MichiuTraceRecord, MichiuTraceVec, MichiuUiError,
    MichiuUiResult, OptionTraceExt, ResultTraceExt, TaffyResultTraceExt, TimeStamp,
    WindowsResultTraceExt, caller_location,
};

#[cfg(feature = "trace-error")]
fn create_dummy_record(debug: &DebugStore) -> MichiuTraceRecord {
    MichiuTraceRecord {
        e: None,
        frame: debug.frame.0,
        time: debug.since_boot(),
        func: "test_fn",
        loc: caller_location(),
        trace: MichiuTrace::None,
        #[cfg(feature = "snapshot")]
        cx: None,
    }
}

// 1. 初期状態の検証
// `test_debug_store_new_and_default`
//  - `DebugStore::new()` および `DebugStore::default()` で初期化。
//  - `frame` が 0、`dbg_root` が `None`、`dbg_tx` が `None`、`dbg_trace_queue` が空であることを確認。
//
// 2. インスペクター連携
// `test_debug_store_with_inspector`
//  - `MichiuInspector::new()` を生成し、`DebugStore::with_inspector(&inspector)` で構築。
//  - `dbg_tx` が `Some` に設定されることを確認。
//
// `test_debug_store_set_inspector`
//  - デフォルトの `DebugStore` に対し `DebugStore::set_inspector(&mut store, &inspector)` を呼び出す。
//  - `dbg_tx` が `None` から `Some` に更新されることを確認。
//
// 3. トレースキューの取り出し（`take_trace_queue`）
// `test_take_trace_queue_when_empty`
//  - キューが空の状態で `take_trace_queue()` を呼び出した場合、`None` が返ることを確認。
//
// `test_take_trace_queue_with_elements`
//  - キューにダミーのレコードを追加した状態で `take_trace_queue()` を呼び出す。
//  - `Some(batch)` が返り、元の `dbg_trace_queue` が空になることを確認。
//
// `test_take_trace_queue_capacity_retention`
//  - キューをクリアした後の `dbg_trace_queue` の capacity が、直前の容量と 512 の大きい方にリセットされる仕様（`max(512)`）の検証。
//    - レコード数 1 の場合：取り出し後の capacity >= 512
//    - レコード数 1000 の場合：取り出し後の capacity >= 1000
//
// 4. 起動経過時間（`since_boot`）
// `test_debug_store_since_boot`
//  - `store.since_boot()` の戻り値が `TimeStamp::SinceBoot(duration)` であることを確認。
//  - 微小なスリープを挟んで取得した値が単調増加していることを確認。
//
// 5. 可変アクセサ（`_mut`）経由での更新
// `test_debug_store_mut_accessors`
//  - `frame_mut()`: 値のインクリメントおよび更新確認。
//  - `dbg_root_mut()`: `Entity` のセット・リセット確認。
//  - `trace_queue_mut()`: 外部からの直接 push / clear 操作の反映確認。
//  - `boot_time_mut()`: `Instant` の書き換え確認。
//  - `tx_mut()`: 送信チャンネルの直接クリア・設定確認。

#[test]
#[cfg(feature = "trace-error")]
fn test_debug_store_new_and_default() {
    let store1 = DebugStore::new();
    assert_eq!(store1.frame.0, 0);
    assert!(store1.dbg_root.is_none());
    assert!(store1.dbg_tx.is_none());
    assert!(store1.dbg_trace_queue.borrow().is_empty());

    let store2 = DebugStore::default();
    assert_eq!(store2.frame.0, 0);
    assert!(store2.dbg_root.is_none());
    assert!(store2.dbg_tx.is_none());
    assert!(store2.dbg_trace_queue.borrow().is_empty());
}

#[test]
#[cfg(feature = "trace-error")]
fn test_debug_store_with_inspector() {
    let inspector = MichiuInspector::new();
    let store = DebugStore::with_inspector(&inspector);
    assert!(store.dbg_tx.is_some());
    assert_eq!(store.frame.0, 0);
    assert!(store.dbg_trace_queue.borrow().is_empty());
}

#[test]
#[cfg(feature = "trace-error")]
fn test_debug_store_set_inspector() {
    let inspector = MichiuInspector::new();
    let mut store = DebugStore::new();
    assert!(store.dbg_tx.is_none());

    DebugStore::set_inspector(&mut store, &inspector);
    assert!(store.dbg_tx.is_some());
}

#[test]
#[cfg(feature = "trace-error")]
fn test_take_trace_queue_when_empty() {
    let store = DebugStore::new();
    assert!(store.take_trace_queue().is_none());
}

#[test]
#[cfg(feature = "trace-error")]
fn test_take_trace_queue_with_elements() {
    let store = DebugStore::new();
    let record = create_dummy_record(&store);
    store.dbg_trace_queue.borrow_mut().push(record);

    let batch = store.take_trace_queue();
    assert!(batch.is_some());
    let batch = batch.unwrap();
    assert_eq!(batch.len(), 1);
    assert!(store.dbg_trace_queue.borrow().is_empty());
}

#[test]
#[cfg(feature = "trace-error")]
fn test_take_trace_queue_capacity_retention() {
    let store = DebugStore::new();

    // 下限（1件追加時）: 新規バッファは最低 512 の capacity を確保する
    store
        .dbg_trace_queue
        .borrow_mut()
        .push(create_dummy_record(&store));
    let _ = store.take_trace_queue();
    assert!(store.dbg_trace_queue.borrow().capacity() >= 512);

    // スケーリング（1000件追加時）: 次の2のべき乗（1024）が確保される
    {
        let mut queue = store.dbg_trace_queue.borrow_mut();
        for _ in 0..1000 {
            queue.push(create_dummy_record(&store));
        }
    }
    let taken = store.take_trace_queue().unwrap();
    assert_eq!(taken.len(), 1000);
    let cap_after_1000 = store.dbg_trace_queue.borrow().capacity();
    assert!((1024..8192).contains(&cap_after_1000));

    // 上限キャップ（10000件追加時）: 8192 でキャップされる
    {
        let mut queue = store.dbg_trace_queue.borrow_mut();
        for _ in 0..10000 {
            queue.push(create_dummy_record(&store));
        }
    }
    let taken = store.take_trace_queue().unwrap();
    assert_eq!(taken.len(), 10000);
    let cap_after_spike = store.dbg_trace_queue.borrow().capacity();
    assert!((8192..10000).contains(&cap_after_spike));

    // スパイクからの回復: 次のフレームが1件だけなら 512 に戻る
    store
        .dbg_trace_queue
        .borrow_mut()
        .push(create_dummy_record(&store));
    let _ = store.take_trace_queue();
    let cap_recovered = store.dbg_trace_queue.borrow().capacity();
    assert!((512..8192).contains(&cap_recovered));
}

#[test]
#[cfg(feature = "trace-error")]
fn test_debug_store_since_boot() {
    let store = DebugStore::new();
    let time1 = store.since_boot();

    std::thread::sleep(Duration::from_millis(5));
    let time2 = store.since_boot();

    match (time1, time2) {
        (TimeStamp::SinceBoot(d1), TimeStamp::SinceBoot(d2)) => {
            assert!(d2 > d1);
        }
        _ => panic!("Expected TimeStamp::SinceBoot"),
    }
}

#[test]
#[cfg(feature = "trace-error")]
fn test_debug_store_mut_accessors() {
    let mut store = DebugStore::new();

    // frame_mut
    *store.frame_mut() = 42;
    assert_eq!(store.frame.0, 42);

    // trace_queue_mut
    let record = create_dummy_record(&store);
    store.trace_queue_mut().push(record);
    assert_eq!(store.dbg_trace_queue.borrow().len(), 1);

    // tx_mut
    let inspector = MichiuInspector::new();
    *store.tx_mut() = Some(inspector.sender());
    assert!(store.dbg_tx.is_some());
    *store.tx_mut() = None;
    assert!(store.dbg_tx.is_none());

    // boot_time_mut
    let past = Instant::now().checked_sub(Duration::from_secs(10)).unwrap();
    *store.boot_time_mut() = past;
    match store.since_boot() {
        TimeStamp::SinceBoot(d) => assert!(d >= Duration::from_secs(10)),
        _ => panic!("Expected TimeStamp::SinceBoot"),
    }
}

// 1. `MichiuInspector` の検証
//
// `test_inspector_subscription_and_delivery`
//  - `MichiuInspector::new()` を生成し、`subscribe()` で受信ハンドルを取得。
//  - `inspector.sender().send_batch(...)` でバッチを送信。
//  - サブスクライバの `recv()` で送られたバッチが取得できること。
//
// `test_inspector_storage_and_get`
//  - `e: Some(entity)` を持つレコードを含むバッチを送信。
//  - ワーカースレッドによる処理後、`inspector.get(entity)` で該当レコードが取得できること。
//  - `e: None` のレコードは storage に影響を与えないこと。
//
// `test_inspector_subscriber_disconnect`
//  - サブスクライバを drop した後、再度バッチを送信。
//  - ワーカースレッドがパニックせず、内部の送信先リストから切断された購読者が除外されること。
//
// `test_inspector_sender_buffer_full`
//  - 受信しないサブスクライバ（小バッファ `buffer_size: Some(1)`）に対して容量を超えるバッチを送信。
//  - メイン側がブロックされずに `send_batch` を完了できること（非同期/ノンブロッキング検証）。

#[test]
#[cfg(feature = "trace-error")]
fn test_inspector_subscription_and_delivery() {
    let inspector = MichiuInspector::new();
    let sub = inspector.subscribe(Some(16));

    let store = DebugStore::new();
    let mut batch = MichiuTraceVec(Vec::new());
    batch.push(create_dummy_record(&store));

    inspector.sender().send_batch(batch);

    let received = sub.recv().expect("Failed to receive batch");
    assert_eq!(received.len(), 1);
}

#[test]
#[cfg(feature = "trace-error")]
fn test_inspector_subscriber_disconnect() {
    let inspector = MichiuInspector::new();
    {
        let _sub = inspector.subscribe(Some(16));
        // スコープ終了で sub がドロップされる
    }

    let store = DebugStore::new();
    let mut batch = MichiuTraceVec(Vec::new());
    batch.push(create_dummy_record(&store));

    // ドロップ済みでもメイン側がパニックせず送信を完了できる
    inspector.sender().send_batch(batch);
}

// 2. トレースマクロ群の検証
//
// `test_current_fn_macro`
//  - `current_fn!()` の戻り値が空でなく、実行中のテスト関数名を含む文字列であること。
//
// `test_trace_error_macro_with_and_without_tx`
//  - `dbg_tx: None` の場合：マクロを実行しても `dbg_trace_queue` が増加しないこと。
//  - `dbg_tx: Some` の場合：マクロ実行によりキューにレコードが 1 件追加されること。
//  - レコードの `func`, `loc`, `frame`, `e` が意図した値であること。
//
// `test_trace_lifecycle_and_trace_entity_macros`
//  - 有効化された feature の下で、同様に `dbg_tx` の有無に応じてキューへ追加されること。
//
// 3. `OptionTraceExt` の検証
//
// `test_option_unwrap_or_trace_some`
//  - `Some(v).unwrap_or_trace(...)` が `v` を返し、パニックしないこと。
//
// `test_option_unwrap_or_trace_none_panics`
//  - `None.unwrap_or_trace(...)` が指定エラーメッセージでパニックすること。
//  - `dbg_tx: Some` の場合、パニック直前にトレースキューがフラッシュされること。
//
// `test_option_unwrap_or_default_trace`
//  - `Some(v)` の場合は `v` を返す。
//  - `None` の場合は `T::default()` を返す（`trace-entity` 有効時はトレースが記録されること）。
//
// `test_option_unwrap_or_fallback_trace`
//  - `Some(v)` の場合は `v` を返し、`None` の場合は指定したフォールバック値を返すこと。
//
// `test_option_unwrap_or_else_trace`
//  - `Some(v)` の場合は `v` を返し、クロージャが実行されないこと。
//  - `None` の場合はクロージャを実行した値を返すこと。

#[test]
fn test_current_fn_macro() {
    let name = current_fn!();
    #[cfg(feature = "trace-error")]
    assert!(name.contains("test_current_fn_macro"));
    #[cfg(not(feature = "trace-error"))]
    assert_eq!(name, "");
}

#[test]
#[cfg(feature = "trace-error")]
fn test_trace_error_macro() {
    let mut store = DebugStore::new();

    // dbg_tx が None の場合はキューイングされない
    trace_error!(None, &store, || MichiuTrace::Error {
        detail: MichiuUiError::RootEntityNotFound,
        add: None,
    });
    assert!(store.dbg_trace_queue.borrow().is_empty());

    // dbg_tx を設定した場合はキューイングされる
    let inspector = MichiuInspector::new();
    DebugStore::set_inspector(&mut store, &inspector);

    trace_error!(None, &store, || MichiuTrace::Error {
        detail: MichiuUiError::RootEntityNotFound,
        add: None,
    });
    assert_eq!(store.dbg_trace_queue.borrow().len(), 1);
    assert!(matches!(
        store.dbg_trace_queue.borrow()[0].trace,
        MichiuTrace::Error {
            detail: MichiuUiError::RootEntityNotFound,
            add: None,
        }
    ));
}

#[test]
fn test_option_unwrap_or_trace_ok() {
    let store = DebugStore::new();
    let opt = Some(100);
    let val = opt.unwrap_or_trace(None, &store, || MichiuUiError::RootEntityNotFound);
    assert_eq!(val, 100);
}

#[test]
#[cfg(feature = "trace-error")]
fn test_option_unwrap_or_trace_panic_and_record() {
    let inspector = MichiuInspector::new();
    let sub = inspector.subscribe(Some(16));
    let store = DebugStore::with_inspector(&inspector);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let opt: Option<i32> = None;
        opt.unwrap_or_trace(None, &store, || MichiuUiError::RootEntityNotFound);
    }));

    assert!(result.is_err());
    let received = sub.recv().expect("Failed to receive flushed error batch");
    assert_eq!(received.len(), 1);
    assert!(matches!(
        received[0].trace,
        MichiuTrace::Error {
            detail: MichiuUiError::RootEntityNotFound,
            add: None,
        }
    ));
}

#[test]
fn test_option_unwrap_or_default_trace() {
    let store = DebugStore::new();
    let opt_some = Some(42);
    assert_eq!(opt_some.unwrap_or_default_trace(None, &store), 42);

    let opt_none: Option<i32> = None;
    assert_eq!(opt_none.unwrap_or_default_trace(None, &store), 0);
}

#[test]
fn test_option_unwrap_or_fallback_trace() {
    let store = DebugStore::new();
    let opt_some = Some("exists");
    assert_eq!(
        opt_some.unwrap_or_fallback_trace(None, "fallback", &store),
        "exists"
    );

    let opt_none: Option<&str> = None;
    assert_eq!(
        opt_none.unwrap_or_fallback_trace(None, "fallback", &store),
        "fallback"
    );
}

#[test]
fn test_option_unwrap_or_else_trace() {
    let store = DebugStore::new();
    let mut fallback_called = false;

    let opt_some = Some(10);
    let val1 = opt_some.unwrap_or_else_trace(None, &store, || {
        fallback_called = true;
        99
    });
    assert_eq!(val1, 10);
    assert!(!fallback_called);

    let opt_none: Option<i32> = None;
    let val2 = opt_none.unwrap_or_else_trace(None, &store, || {
        fallback_called = true;
        99
    });
    assert_eq!(val2, 99);
    assert!(fallback_called);
}

// 4. `Result` 系拡張トレイトの検証
//
// `test_result_unwrap_or_trace` (`michiu_ui::Result`)
//  - `Ok(val)`: `val` をそのまま返すこと。
//  - `Err(MichiuError)`: パニックし、`dbg_tx` が設定されている場合はエラーレコードが送信されること。
//
// `test_taffy_result_unwrap_or_trace`
//  - `Ok(val)`: `val` をそのまま返すこと。
//  - `Err(taffy::TaffyError)`: パニックすること。
//
// `test_windows_result_unwrap_or_trace`
//  - `Ok(val)`: `val` をそのまま返すこと。
//  - `Err(windows_core::Error)`: パニックすること。

#[test]
fn test_result_unwrap_or_trace() {
    let store = DebugStore::new();

    let ok_res: MichiuUiResult<i32> = Ok(123);
    assert_eq!(ok_res.unwrap_or_trace(None, &store), 123);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let err_res: MichiuUiResult<i32> = Err(MichiuUiError::RootEntityNotFound);
        err_res.unwrap_or_trace(None, &store);
    }));
    assert!(result.is_err());
}

#[test]
fn test_taffy_result_unwrap_or_trace() {
    let store = DebugStore::new();

    let ok_res: taffy::TaffyResult<i32> = Ok(10);
    assert_eq!(ok_res.unwrap_or_trace(None, &store), 10);

    let mut tree = taffy::TaffyTree::<()>::new();
    let leaf = tree.new_leaf(taffy::Style::default()).unwrap();
    // 子を持たないノードから0番目の子を取得しようとして TaffyError を発生させる
    let err_res = tree.child_at_index(leaf, 0);

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        err_res.unwrap_or_trace(None, &store);
    }));
    assert!(result.is_err());
}

#[test]
fn test_windows_result_unwrap_or_trace() {
    let store = DebugStore::new();

    let ok_res: windows_core::Result<i32> = Ok(20);
    assert_eq!(ok_res.unwrap_or_trace(None, &store), 20);

    let err_res: windows_core::Result<i32> =
        Err(windows_core::Error::from_hresult(windows_core::HRESULT(-1)));

    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        err_res.unwrap_or_trace(None, &store);
    }));
    assert!(result.is_err());
}

// 5. `MichiuError` の検証
// 1. `From` トレイトによる自動型変換（`?` 演算子の連携）
// `#[from]` 属性が付与されている外部ライブラリのエラーが、`Into` / `From` で正しく `MichiuError` に変換されるか。
//  * `windows_core::Error` $\to$ `MichiuError::WindowsApiError`
//  * `taffy::TaffyError` $\to$ `MichiuError::TaffyError`
//  * `wgpu::CreateSurfaceError` $\to$ `MichiuError::CreateSurfaceError`
//  * `wgpu::RequestAdapterError` $\to$ `MichiuError::RequestAdapterError`
//  * `wgpu::RequestDeviceError` $\to$ `MichiuError::RequestDeviceError`
//
// 2. エラーチェーン（`std::error::Error::source`）の検証
// `#[source]` 属性が指定されているバリアントにおいて、`.source()` から元の根本原因エラーを取り出せるか。
//  * `source()` が `Some` を返すこと。
//  * `Arc` でラップされた `ImageLoadFailed` や `CanonicalizeFailed` などで内部ソースが保持されていること。
//
// 3. 表示メッセージ（`Display` / `to_string()`）の書式検証
// バリアントごとに埋め込んだパラメータ（`Entity`, `SignalId`, `caller` 名など）が、意図通りエラー文字列に反映されているか。
//  * 代表的なバリアント（`EntityNotFound`, `ComponentNotFound`, `ScopeViolation`, `GlyphAllocationFailed` など）で文字列書式を確認。
//
// 4. トレイト境界の保証（`Send` / `Sync` / `Clone`）
// UIスレッドやワーカースレッド間を行き来するため、型がスレッドセーフ（`Send + Sync`）かつクローン可能であることを静的に保証する。
//  * コンパイル時型アサーション（関数定義による制約チェック）。

#[test]
fn test_michiu_error_traits_boundary() {
    // Send + Sync + Clone + 'static を満たしていることを静的に検証
    fn assert_traits<T: Send + Sync + Clone + std::error::Error + 'static>() {}
    assert_traits::<MichiuUiError>();
}

#[test]
fn test_michiu_error_from_conversions() {
    // windows_core::Error -> MichiuError
    let win_err = windows_core::Error::from_hresult(windows_core::HRESULT(-1));
    let err: MichiuUiError = win_err.into();
    assert!(matches!(err, MichiuUiError::WindowsApiError { .. }));

    // taffy::TaffyError -> MichiuError
    let mut tree = taffy::TaffyTree::<()>::new();
    let leaf = tree.new_leaf(taffy::Style::default()).unwrap();
    let taffy_err = tree.child_at_index(leaf, 0).unwrap_err();
    let err: MichiuUiError = taffy_err.into();
    assert!(matches!(err, MichiuUiError::TaffyError { .. }));
}

#[test]
fn test_michiu_error_source_chain() {
    use std::error::Error;

    // #[source] を持つバリアントで source() が取得できるか
    let io_err = Arc::new(std::io::Error::new(
        std::io::ErrorKind::NotFound,
        "file not found",
    ));
    let err = MichiuUiError::CanonicalizeFailed {
        path: PathBuf::from("test/path"),
        source: Arc::clone(&io_err),
    };
    assert!(err.source().is_some());

    // sourceを持たないバリアントでは None が返るか
    let err_no_source = MichiuUiError::RootEntityNotFound;
    assert!(err_no_source.source().is_none());
}

#[test]
fn test_michiu_error_display_formatting() {
    let err = MichiuUiError::ComponentNotFound {
        e: slotmap::Key::null(),
        component: "Transform",
    };
    let msg = err.to_string();
    assert!(msg.contains("Component 'Transform' not found"));

    let err = MichiuUiError::ScopeViolation {
        caller: "use_signal",
    };
    let msg = err.to_string();
    assert!(msg.contains("'use_signal' must be called inside"));

    let err = MichiuUiError::GlyphAllocationFailed {
        width: 64,
        height: 64,
        atlas_w: 1024,
        atlas_h: 1024,
    };
    let msg = err.to_string();
    assert!(msg.contains("64x64"));
    assert!(msg.contains("1024x1024"));
}
