// 宣言マクロには変数を +1 するような計算機能は無いため、足し算の式そのものをトークン列として継ぎ足していく。
//
// ```
// step: [0usize],
// offset: [0usize],
// ```
//
// と初期状態を用意して、フィールドを1つ読むたびに後ろに + ... をくっつけていく。
//
// - 通常カラムを読んだら `offset` に `+ 1usize` を継ぎ足す
// - サブStore（sub）を読んだら `step` に `+ 1usize`、`offset` に `+ <SubTy as ViewStore>::SLOT_COUNT` を継ぎ足す
//
// 最終的に、`BIT_OFFSET` は以下のようになる。
//
// ```
// const BIT_OFFSET: usize = 0usize + 1usize + <PhysicsStore as ViewStore>::SLOT_COUNT + 1usize;
// ```
//
// `Step<{ $($step)* }, Tail>` のように囲んでいるのも Const Generics の引数に計算式をそのまま突っ込むため。
//
// 通常カラムはパスが Leaf、サブ Store の奥は Step<N, Tail> になっており、そもそもパス型の構造が衝突しないため、
// Step の番号はサブ Store 同士を区別する連番（sub のときだけ + 1usize）だけで十分。
//
/// 既存のStore構造体に `ViewStore` / `BorrowStoreCol` / `impl_view_target!` を実装するマクロ。
#[macro_export]
macro_rules! impl_view_store {
    (
        $Store:ty {
            $($body:tt)*
        }
    ) => {
        $crate::__private::impl_view_store!(
            @acc
            store: $Store,
            step: [0usize],
            offset: [0usize],
            impls: [],
            rest: [$($body)* ,]
        );
    };

    // 余分なカンマの吸収
    // 末尾カンマ有無の両対応用
    (
        @acc
        store: $Store:ty,
        step: [$($step:tt)*],
        offset: [$($offset:tt)*],
        impls: [$($impls:tt)*],
        rest: [, $($rest:tt)*]
    ) => {
        $crate::__private::impl_view_store!(
            @acc
            store: $Store,
            step: [$($step)*],
            offset: [$($offset)*],
            impls: [$($impls)*],
            rest: [$($rest)*]
        );
    };

    // サブStore (sub)
    (
        @acc
        store: $Store:ty,
        step: [$($step:tt)*],
        offset: [$($offset:tt)*],
        impls: [$($impls:tt)*],
        rest: [$fname:ident : sub $SubTy:ty , $($rest:tt)*]
    ) => {
        $crate::__private::impl_view_store!(
            @acc
            store: $Store,
            step: [$($step)* + 1usize],
            offset: [$($offset)* + <$SubTy as $crate::__private::ViewStore>::SLOT_COUNT],
            impls: [
                $($impls)*
                unsafe impl<Col, Tail> $crate::__private::BorrowStoreCol<Col, $crate::__private::Step<{ $($step)* }, Tail>> for $Store
                where
                    $SubTy: $crate::__private::BorrowStoreCol<Col, Tail>,
                {
                    const BIT_OFFSET: usize = ($($offset)*) + <$SubTy as $crate::__private::BorrowStoreCol<Col, Tail>>::BIT_OFFSET;
                    const BIT_LEN: usize = <$SubTy as $crate::__private::BorrowStoreCol<Col, Tail>>::BIT_LEN;

                    #[inline(always)]
                    unsafe fn col_ptr(store: *mut Self) -> *mut Col {
                        let sub = unsafe { ::core::ptr::addr_of_mut!((*store).$fname) };
                        unsafe { <$SubTy as $crate::__private::BorrowStoreCol<Col, Tail>>::col_ptr(sub) }
                    }

                    #[inline(always)]
                    unsafe fn col_const_ptr(store: *const Self) -> *const Col {
                        let sub = unsafe { ::core::ptr::addr_of!((*store).$fname) };
                        unsafe { <$SubTy as $crate::__private::BorrowStoreCol<Col, Tail>>::col_const_ptr(sub) }
                    }
                }
            ],
            rest: [$($rest)*]
        );
    };

    // 不透明フィールド
    // opaque: 個別借用には出さず、Store丸ごと借用時のみ触る
    (
        @acc
        store: $Store:ty,
        step: [$($step:tt)*],
        offset: [$($offset:tt)*],
        impls: [$($impls:tt)*],
        rest: [$fname:ident : opaque $OpaqueTy:ty , $($rest:tt)*]
    ) => {
        $crate::__private::impl_view_store!(
            @acc
            store: $Store,
            step: [$($step)*],
            offset: [$($offset)*],
            impls: [$($impls)*],
            rest: [$($rest)*]
        );
    };

    // 通常カラム（個別借用可能）
    (
        @acc
        store: $Store:ty,
        step: [$($step:tt)*],
        offset: [$($offset:tt)*],
        impls: [$($impls:tt)*],
        rest: [$fname:ident : $ColTy:ty , $($rest:tt)*]
    ) => {
        $crate::__private::impl_view_store!(
            @acc
            store: $Store,
            step: [$($step)*],
            offset: [$($offset)* + 1usize],
            impls: [
                $($impls)*
                unsafe impl $crate::__private::BorrowStoreCol<$ColTy, $crate::__private::Leaf> for $Store {
                    const BIT_OFFSET: usize = $($offset)*;
                    const BIT_LEN: usize = 1;

                    #[inline(always)]
                    unsafe fn col_ptr(store: *mut Self) -> *mut $ColTy {
                        unsafe { ::core::ptr::addr_of_mut!((*store).$fname) }
                    }

                    #[inline(always)]
                    unsafe fn col_const_ptr(store: *const Self) -> *const $ColTy {
                        unsafe { ::core::ptr::addr_of!((*store).$fname) }
                    }
                }
            ],
            rest: [$($rest)*]
        );
    };

    // 終端
    (
        @acc
        store: $Store:ty,
        step: [$($step:tt)*],
        offset: [$($offset:tt)*],
        impls: [$($impls:tt)*],
        rest: []
    ) => {
        impl $crate::__private::ViewStore for $Store {
            const SLOT_COUNT: usize = {
                const SUM: usize = $($offset)*;
                if SUM == 0 { 1 } else { SUM }
            };
        }

        unsafe impl $crate::__private::BorrowStoreCol<$Store, $crate::__private::Leaf> for $Store {
            const BIT_OFFSET: usize = 0;
            const BIT_LEN: usize = <$Store as $crate::__private::ViewStore>::SLOT_COUNT;

            #[inline(always)]
            unsafe fn col_ptr(store: *mut Self) -> *mut $Store {
                store
            }

            #[inline(always)]
            unsafe fn col_const_ptr(store: *const Self) -> *const $Store {
                store
            }
        }

        $crate::__private::impl_view_target!($Store);
        $($impls)*
    };
}

// 第2段階（既存型を束ねる）
// 第3段階（NewType生成まで一貫して行う）統合Store定義マクロ。
// `#[derive(Debug, Default)]` がNewTypeの方につく `: new` パターンでは、
// `$(#[$fmeta:meta])*` は構造体のフィールドではなく `view_cols!` 側にだけ渡しているので、
// #[derive(...)] を付けてもコンパイルエラーにならない。
// 一方、もし `: new` フィールドに `///` ドキュメント を書いた場合はNewType側にドキュメントが付く。
//
// 1. col_defs（: new 用 → view_cols! へ）
// 2. struct_fields（struct 本体生成用）
// 3. impl_fields（impl_view_store! へ）
// 4. $(#[$fmeta:meta])* の振り分け
//   - : new のフィールドに付けた #[derive(Default)] や /// doc は col_defs 側にだけ渡される
// 5. in mod $cols_mod の use super::*;
//   - : new Positions(Vec<Pos>) のように親スコープの型 Pos を参照してもモジュール境界で名前解決が壊れないよう、#[allow(unused_imports)] use super::*; を自動挿入
// 6. 末尾カンマの吸収

/// View Store トレイト実装を一括生成するマクロ
///
/// # Examples
///
/// ```ignore
/// view_store! {
///     #[derive(Default, Debug)]
///     pub struct WorldStore in mod cols {
///         /// 位置データ（自動で cols::Positions 型が作られる）
///         #[derive(Default, Debug)]
///         pub positions: new Positions(Vec<Pos>),
///         pub physics: sub PhysicsStore,       // 入れ子のサブStore
///         pub cache: opaque HashMap<u64, u64>, // 借用チェック対象外の生データ
///         pub hp: Healths,                     // 既存のカラム型
///     }
/// }
/// ```
///
/// ## フィールド: 通常 / `sub` / `opaque`:
///
/// 1: 通常カラム (`hp: Healths`)
///   - `BorrowStoreCol<Healths, Leaf>` を実装
///   - 自分の位置 (`offset`) に 幅 1 (`BIT_LEN = 1`) の区間を確保
///   - ポインタ取得には `::core::ptr::addr_of_mut!((*store).$fname)` (`=&raw mut` と同等) を使い、
///     途中に `&mut` 参照を作らない
///
/// 2: サブStore (`physics: sub PhysicsStore`)
///   - `BorrowStoreCol<Col, Step<N, Tail>>` を実装し、探索を下位の `PhysicsStore` にバケツリレー
///   - `PhysicsStore` 自身も終端で `BorrowStoreCol<PhysicsStore, Leaf>` (幅 = `SLOT_COUNT`) を実装しているため、親の `WorldStore` からは自動的に:
///     - `WorldStore` から `PhysicsStore` 丸ごとを借りることもできる
///       (`Path = Step<0, Leaf>`、区間 `[offset, offset + SLOT_COUNT)`)
///     - `PhysicsStore` の中身のカラムをピンポイントで借りることもできる
///       (`Path = Step<0, Leaf>` や `Step<0, Step<0, Leaf>>`)
///     - 両方同時に借りようとすると、区間が被っているのをコンパイル時に検知してコンパイルエラー
///
/// 3: 不透明フィールド (`cache: opaque HashMap<...>`)
///   - 個別の `run` / `borrow` には一切公開しないフィールド用 (`step` も `offset` も増やさない)
///   - もしフィールド全部が `opaque` の Store だった場合、合計 SUM が 0 になってしまうが、終端で `if SUM == 0 { 1 } else { SUM }` として幅を最低 1 確保しているため、空の Store なのに幅 0 で衝突判定をすり抜けるという抜け道は塞いでいる。
///
/// ## 流れ:
///
/// 1: `view_cols!` で `: new ...` の NewType を一括生成 (`in mod cols` を付ければ専用モジュールに隔離)
///
/// 2: `struct $Store` の本体を生成
///
/// 3: `impl_view_store!` を呼び出してコアトレイトを実装
///
/// ## **Note**:
///
/// `: new NewTy(...)` のフィールドに `#[derive(Default)]` や `/// ドキュメント` を書いた場合、
/// それは構造体のフィールド側ではなく、生成される `NewType` (cols::NewTy) 側につく。
///
/// また、`impl_view_store!` の通常カラムは型だけをキーに `Leaf` で登録するため、
/// 同じ Store の直下に同じ型 (たとえば `a: Vec<f32>, b: Vec<f32>`) を並べることはできない。
/// そのために `: new` で別々の NewType を作る。
#[macro_export]
macro_rules! view_store {
    // エントリ1: `in mod <cols_mod>` あり（生成した NewType を専用モジュールに隔離）
    (
        $(#[$smeta:meta])*
        $svis:vis struct $Store:ident in mod $cols_mod:ident {
            $($body:tt)*
        }
    ) => {
        $crate::__private::view_store!(
            @parse
            smeta: [$(#[$smeta])*],
            svis: $svis,
            store: $Store,
            cols_mod: [$cols_mod],
            col_defs: [],
            struct_fields: [],
            impl_fields: [],
            rest: [$($body)* ,]
        );
    };

    // エントリ2: `in mod` なし（同じスコープ直下に NewType を生成、または第2段階として利用）
    (
        $(#[$smeta:meta])*
        $svis:vis struct $Store:ident {
            $($body:tt)*
        }
    ) => {
        $crate::__private::view_store!(
            @parse
            smeta: [$(#[$smeta])*],
            svis: $svis,
            store: $Store,
            cols_mod: [],
            col_defs: [],
            struct_fields: [],
            impl_fields: [],
            rest: [$($body)* ,]
        );
    };

    // 余分なカンマの吸収
    (
        @parse
        smeta: [$($smeta:tt)*],
        svis: $svis:vis,
        store: $Store:ident,
        cols_mod: [$($cols_mod:ident)?],
        col_defs: [$($col_defs:tt)*],
        struct_fields: [$($struct_fields:tt)*],
        impl_fields: [$($impl_fields:tt)*],
        rest: [, $($rest:tt)*]
    ) => {
        $crate::__private::view_store!(
            @parse
            smeta: [$($smeta)*],
            svis: $svis,
            store: $Store,
            cols_mod: [$($cols_mod)?],
            col_defs: [$($col_defs)*],
            struct_fields: [$($struct_fields)*],
            impl_fields: [$($impl_fields)*],
            rest: [$($rest)*]
        );
    };

    // パターン1: `: new NewTy(InnerTy)` （in mod あり）
    (
        @parse
        smeta: [$($smeta:tt)*],
        svis: $svis:vis,
        store: $Store:ident,
        cols_mod: [$cols_mod:ident],
        col_defs: [$($col_defs:tt)*],
        struct_fields: [$($struct_fields:tt)*],
        impl_fields: [$($impl_fields:tt)*],
        rest: [$(#[$fmeta:meta])* $fvis:vis $fname:ident : new $NewTy:ident ( $InnerTy:ty ) , $($rest:tt)*]
    ) => {
        $crate::__private::view_store!(
            @parse
            smeta: [$($smeta)*],
            svis: $svis,
            store: $Store,
            cols_mod: [$cols_mod],
            col_defs: [
                $($col_defs)*
                $(#[$fmeta])*
                $fvis $NewTy($InnerTy);
            ],
            struct_fields: [
                $($struct_fields)*
                $fvis $fname: $cols_mod::$NewTy,
            ],
            impl_fields: [
                $($impl_fields)*
                $fname: $cols_mod::$NewTy,
            ],
            rest: [$($rest)*]
        );
    };

    // パターン1': `: new NewTy(InnerTy)` （in mod なし）
    (
        @parse
        smeta: [$($smeta:tt)*],
        svis: $svis:vis,
        store: $Store:ident,
        cols_mod: [],
        col_defs: [$($col_defs:tt)*],
        struct_fields: [$($struct_fields:tt)*],
        impl_fields: [$($impl_fields:tt)*],
        rest: [$(#[$fmeta:meta])* $fvis:vis $fname:ident : new $NewTy:ident ( $InnerTy:ty ) , $($rest:tt)*]
    ) => {
        $crate::__private::view_store!(
            @parse
            smeta: [$($smeta)*],
            svis: $svis,
            store: $Store,
            cols_mod: [],
            col_defs: [
                $($col_defs)*
                $(#[$fmeta])*
                $fvis $NewTy($InnerTy);
            ],
            struct_fields: [
                $($struct_fields)*
                $fvis $fname: $NewTy,
            ],
            impl_fields: [
                $($impl_fields)*
                $fname: $NewTy,
            ],
            rest: [$($rest)*]
        );
    };

    // パターン2: `: sub SubStore`
    (
        @parse
        smeta: [$($smeta:tt)*],
        svis: $svis:vis,
        store: $Store:ident,
        cols_mod: [$($cols_mod:ident)?],
        col_defs: [$($col_defs:tt)*],
        struct_fields: [$($struct_fields:tt)*],
        impl_fields: [$($impl_fields:tt)*],
        rest: [$(#[$fmeta:meta])* $fvis:vis $fname:ident : sub $SubTy:ty , $($rest:tt)*]
    ) => {
        $crate::__private::view_store!(
            @parse
            smeta: [$($smeta)*],
            svis: $svis,
            store: $Store,
            cols_mod: [$($cols_mod)?],
            col_defs: [$($col_defs)*],
            struct_fields: [
                $($struct_fields)*
                $(#[$fmeta])*
                $fvis $fname: $SubTy,
            ],
            impl_fields: [
                $($impl_fields)*
                $fname: sub $SubTy,
            ],
            rest: [$($rest)*]
        );
    };

    // パターン3: `: opaque RawType`
    (
        @parse
        smeta: [$($smeta:tt)*],
        svis: $svis:vis,
        store: $Store:ident,
        cols_mod: [$($cols_mod:ident)?],
        col_defs: [$($col_defs:tt)*],
        struct_fields: [$($struct_fields:tt)*],
        impl_fields: [$($impl_fields:tt)*],
        rest: [$(#[$fmeta:meta])* $fvis:vis $fname:ident : opaque $OpaqueTy:ty , $($rest:tt)*]
    ) => {
        $crate::__private::view_store!(
            @parse
            smeta: [$($smeta)*],
            svis: $svis,
            store: $Store,
            cols_mod: [$($cols_mod)?],
            col_defs: [$($col_defs)*],
            struct_fields: [
                $($struct_fields)*
                $(#[$fmeta])*
                $fvis $fname: $OpaqueTy,
            ],
            impl_fields: [
                $($impl_fields)*
                $fname: opaque $OpaqueTy,
            ],
            rest: [$($rest)*]
        );
    };

    // パターン4: 既存型をそのままカラムとして埋め込む
    (
        @parse
        smeta: [$($smeta:tt)*],
        svis: $svis:vis,
        store: $Store:ident,
        cols_mod: [$($cols_mod:ident)?],
        col_defs: [$($col_defs:tt)*],
        struct_fields: [$($struct_fields:tt)*],
        impl_fields: [$($impl_fields:tt)*],
        rest: [$(#[$fmeta:meta])* $fvis:vis $fname:ident : $ColTy:ty , $($rest:tt)*]
    ) => {
        $crate::__private::view_store!(
            @parse
            smeta: [$($smeta)*],
            svis: $svis,
            store: $Store,
            cols_mod: [$($cols_mod)?],
            col_defs: [$($col_defs)*],
            struct_fields: [
                $($struct_fields)*
                $(#[$fmeta])*
                $fvis $fname: $ColTy,
            ],
            impl_fields: [
                $($impl_fields)*
                $fname: $ColTy,
            ],
            rest: [$($rest)*]
        );
    };

    // 終端（in mod あり）
    (
        @parse
        smeta: [$($smeta:tt)*],
        svis: $svis:vis,
        store: $Store:ident,
        cols_mod: [$cols_mod:ident],
        col_defs: [$($col_defs:tt)*],
        struct_fields: [$($struct_fields:tt)*],
        impl_fields: [$($impl_fields:tt)*],
        rest: []
    ) => {
        $svis mod $cols_mod {
            #[allow(unused_imports)]
            use super::*;

            $crate::__private::view_cols! {
                $($col_defs)*
            }
        }

        $($smeta)*
        $svis struct $Store {
            $($struct_fields)*
        }

        $crate::__private::impl_view_store! {
            $Store {
                $($impl_fields)*
            }
        }
    };

    // 終端（in mod なし）
    (
        @parse
        smeta: [$($smeta:tt)*],
        svis: $svis:vis,
        store: $Store:ident,
        cols_mod: [],
        col_defs: [$($col_defs:tt)*],
        struct_fields: [$($struct_fields:tt)*],
        impl_fields: [$($impl_fields:tt)*],
        rest: []
    ) => {
        $crate::__private::view_cols! {
            $($col_defs)*
        }

        $($smeta)*
        $svis struct $Store {
            $($struct_fields)*
        }

        $crate::__private::impl_view_store! {
            $Store {
                $($impl_fields)*
            }
        }
    };
}
