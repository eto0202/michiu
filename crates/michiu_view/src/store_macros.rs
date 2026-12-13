/// 既存のStore構造体に `DodStore` / `BorrowStoreCol` / `impl_dod_target!` を実装するマクロ。
#[macro_export]
macro_rules! impl_dod_store {
    (
        $Store:ty {
            $($body:tt)*
        }
    ) => {
        $crate::__private::impl_dod_store!(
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
        $crate::__private::impl_dod_store!(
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
        $crate::__private::impl_dod_store!(
            @acc
            store: $Store,
            step: [$($step)* + 1usize],
            offset: [$($offset)* + <$SubTy as $crate::__private::DodStore>::SLOT_COUNT],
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
        $crate::__private::impl_dod_store!(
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
        $crate::__private::impl_dod_store!(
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
        impl $crate::__private::DodStore for $Store {
            const SLOT_COUNT: usize = {
                const SUM: usize = $($offset)*;
                if SUM == 0 { 1 } else { SUM }
            };
        }

        unsafe impl $crate::__private::BorrowStoreCol<$Store, $crate::__private::Leaf> for $Store {
            const BIT_OFFSET: usize = 0;
            const BIT_LEN: usize = <$Store as $crate::__private::DodStore>::SLOT_COUNT;

            #[inline(always)]
            unsafe fn col_ptr(store: *mut Self) -> *mut $Store {
                store
            }
        }

        $crate::__private::impl_dod_target!($Store);
        $($impls)*
    };
}

/// 第2段階（既存型を束ねる）
/// 第3段階（NewType生成まで一貫して行う）統合Store定義マクロ。
/// `#[derive(Debug, Default)]` がNewTypeの方につく `: new` パターンでは、
/// `$(#[$fmeta:meta])*` は構造体のフィールドではなく `dod_cols!` 側にだけ渡しているので、
/// #[derive(...)] を付けてもコンパイルエラーにならない。
/// 一方、もし `: new` フィールドに `///` ドキュメント を書いた場合はNewType側にドキュメントが付きます
#[macro_export]
macro_rules! dod_store {
    // エントリ1: `in mod <cols_mod>` あり（生成した NewType を専用モジュールに隔離）
    (
        $(#[$smeta:meta])*
        $svis:vis struct $Store:ident in mod $cols_mod:ident {
            $($body:tt)*
        }
    ) => {
        $crate::__private::dod_store!(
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
        $crate::__private::dod_store!(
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
        $crate::__private::dod_store!(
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
        $crate::__private::dod_store!(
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
        $crate::__private::dod_store!(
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
        $crate::__private::dod_store!(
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
        $crate::__private::dod_store!(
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
        $crate::__private::dod_store!(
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

            $crate::__private::dod_cols! {
                $($col_defs)*
            }
        }

        $($smeta)*
        $svis struct $Store {
            $($struct_fields)*
        }

        $crate::__private::impl_dod_store! {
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
        $crate::__private::dod_cols! {
            $($col_defs)*
        }

        $($smeta)*
        $svis struct $Store {
            $($struct_fields)*
        }

        $crate::__private::impl_dod_store! {
            $Store {
                $($impl_fields)*
            }
        }
    };
}
