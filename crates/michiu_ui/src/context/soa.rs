use crate::{DebugStore, Entity, MichiuUiError, MichiuUiResult, OptionTraceExt};

pub trait MichiuSoA {
    type Item;

    fn find(&self, e: Entity) -> Option<&Self::Item>;

    fn find_mut(&mut self, e: Entity) -> Option<&mut Self::Item>;

    /// # Errors
    ///
    /// Returns [`MichiuUiError::ComponentNotFound`] If `Entity` is not found.
    #[inline]
    fn require(&self, e: Entity) -> MichiuUiResult<&Self::Item> {
        self.find(e)
            .ok_or_else(|| MichiuUiError::ComponentNotFound {
                e,
                component: std::any::type_name::<Self>(),
            })
    }

    /// # Errors
    ///
    /// Returns [`MichiuUiError::ComponentNotFound`] If `Entity` is not found.
    #[inline]
    fn require_mut(&mut self, e: Entity) -> MichiuUiResult<&mut Self::Item> {
        let component = std::any::type_name::<Self>();
        self.find_mut(e)
            .ok_or(MichiuUiError::ComponentNotFound { e, component })
    }

    /// Panic-Prone Immutable Reference Accessors
    #[inline]
    #[track_caller]
    #[expect(clippy::panic)]
    fn at(&self, e: Entity) -> &Self::Item {
        self.find(e).unwrap_or_else(|| {
            let type_name = std::any::type_name::<Self>();
            let caller = std::panic::Location::caller();

            panic!(
                "[Michiu UI] SoA Component Access Failed\n\
                    Caller Loc    : {caller}\n\
                    Target Entity : {e:?}\n\
                    SoA Container : {type_name}\n\
                    Possible causes :\n\
                        - The entity was already despawned (dangling Entity).\n\
                        - The component was not attached to this entity during spawn.\n\
                        - The component was removed before this access.\n\
                "
            )
        })
    }

    #[inline]
    #[track_caller]
    #[expect(clippy::panic)]
    fn at_mut(&mut self, e: Entity) -> &mut Self::Item {
        self.find_mut(e).unwrap_or_else(|| {
            let type_name = std::any::type_name::<Self>();
            let caller = std::panic::Location::caller();

            panic!(
                "[Michiu UI] SoA Component Mutable Access Failed\n\
                    Caller Loc    : {caller}\n\
                    Target Entity : {e:?}\n\
                    SoA Container : {type_name}\n\
                    Possible causes :\n\
                        - The entity was already despawned (dangling Entity).\n\
                        - The component was not attached to this entity during spawn.\n\
                        - The component was removed before this access.\n\
                "
            )
        })
    }

    /// Fallback to the default value
    #[inline]
    #[track_caller]
    fn find_or_default(&self, e: Entity, debug: &DebugStore) -> Self::Item
    where
        Self::Item: Default + Clone + std::fmt::Debug + Send + Sync + 'static,
    {
        self.find(e)
            .cloned()
            .unwrap_or_default_trace(Some(e), debug)
    }

    /// Fallback to the specified value
    #[inline]
    #[track_caller]
    fn find_or<'a>(
        &'a self,
        e: Entity,
        fallback: &'a Self::Item,
        debug: &DebugStore,
    ) -> &'a Self::Item
    where
        Self::Item: Default + Clone + std::fmt::Debug + Send + Sync + 'static,
    {
        #[cfg(not(feature = "trace-entity"))]
        {
            let _ = debug;
            self.find(e).unwrap_or(fallback)
        }

        #[cfg(feature = "trace-entity")]
        if let Some(val) = self.find(e) {
            val
        } else {
            use crate::{MichiuInfo, MichiuTrace, trace_entity};
            use std::sync::Arc;

            trace_entity!(Some(e), debug, || MichiuTrace::EntityInfo {
                detail: MichiuInfo::ValueNotFound,
                fallback: Some(Arc::new(fallback.clone())),
                add: Some(std::any::type_name::<Self::Item>()),
            });
            fallback
        }
    }

    #[inline]
    fn contains(&self, e: Entity) -> bool {
        self.find(e).is_some()
    }
}

#[macro_export]
macro_rules! define_slotmap {
    ($(#[$meta:meta])* $vis:vis struct $name:ident($key:ty, $item:ty) $(;)?) => {
        $(#[$meta])*
        #[derive(Debug, Default, derive_more::Deref, derive_more::DerefMut, michiu_view::ViewCol)]
        $vis struct $name(pub(crate) slotmap::SlotMap<$key, $item>);
    };
}

#[macro_export]
macro_rules! define_secondary {
    ($(#[$meta:meta])* $vis:vis struct $name:ident($item:ty) $(;)?) => {
        $(#[$meta])*
        #[derive(Debug, Default, Clone, derive_more::Deref, derive_more::DerefMut, michiu_view::ViewCol)]
        $vis struct $name(pub(crate) slotmap::SecondaryMap<$crate::Entity, $item>);

        impl $crate::MichiuSoA for $name {
            type Item = $item;
            #[inline]
            fn find(&self, e: $crate::Entity) -> Option<&Self::Item> { self.0.get(e) }
            #[inline]
            fn find_mut(&mut self, e: $crate::Entity) -> Option<&mut Self::Item> { self.0.get_mut(e) }
        }
    };

    ($(#[$meta:meta])* $vis:vis struct $name:ident($key:ty, $item:ty) $(;)?) => {
        $(#[$meta])*
        #[derive(Debug, Default, Clone, derive_more::Deref, derive_more::DerefMut, michiu_view::ViewCol)]
        $vis struct $name(pub(crate) slotmap::SecondaryMap<$key, $item>);
    };
}

#[macro_export]
macro_rules! define_sparse_secondary {
    ($(#[$meta:meta])* $vis:vis struct $name:ident($item:ty) $(;)?) => {
        $(#[$meta])*
        #[derive(Debug, Default, Clone, derive_more::Deref, derive_more::DerefMut, michiu_view::ViewCol)]
        $vis struct $name(pub(crate) slotmap::SparseSecondaryMap<$crate::Entity, $item>);

        impl $crate::MichiuSoA for $name {
            type Item = $item;
            #[inline]
            fn find(&self, e: $crate::Entity) -> Option<&Self::Item> { self.0.get(e) }
            #[inline]
            fn find_mut(&mut self, e: $crate::Entity) -> Option<&mut Self::Item> { self.0.get_mut(e) }
        }
    };

    ($(#[$meta:meta])* $vis:vis struct $name:ident($key:ty, $item:ty) $(;)?) => {
        $(#[$meta])*
        #[derive(Debug, Default, Clone, derive_more::Deref, derive_more::DerefMut, michiu_view::ViewCol)]
        $vis struct $name(pub(crate) slotmap::SparseSecondaryMap<$key, $item>);
    };
}

#[macro_export]
macro_rules! define_vec {
    ($(#[$meta:meta])* $vis:vis struct $name:ident($item:ty) $(;)?) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, derive_more::Deref, derive_more::DerefMut, derive_more::IntoIterator, michiu_view::ViewCol)]
        #[into_iterator(owned, ref, ref_mut)]
        $vis struct $name(pub(crate) Vec<$item>);
    };
}

// SmallVec は 参照に対する IntoIterator を持っていない
#[macro_export]
macro_rules! define_smallvec {
    ($(#[$meta:meta])* $vis:vis struct $name:ident($item:ty, $size:expr) $(;)?) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, derive_more::Deref, derive_more::DerefMut, derive_more::IntoIterator, michiu_view::ViewCol)]
        $vis struct $name(pub(crate) smallvec::SmallVec<[$item; $size]>);
    };
}

#[cfg(test)]
#[expect(clippy::panic, clippy::unwrap_used)]
mod tests {
    use super::*;
    use slotmap::{Key, SlotMap};

    define_secondary!(struct TestSecondary(i32));
    define_sparse_secondary!(struct TestSparseSecondary(i32));
    define_slotmap!(struct TestSlotMap(Entity, u32));
    define_vec!(struct TestVec(i32));
    define_smallvec!(struct TestSmallVec(i32, 4));

    fn setup_entity() -> (SlotMap<Entity, ()>, Entity) {
        let mut sm = SlotMap::<Entity, ()>::with_key();
        let entity = sm.insert(());
        (sm, entity)
    }

    // 1. `MichiuSoA` トレイトの基本アクセス（正常系・準正常系）
    //
    // `test_soa_find_and_contains`
    //  - 存在する `Entity` に対し、`find` が `Some(&Item)` を返し、`contains` が `true` を返すこと。
    //  - 存在しない `Entity` に対し、`find` が `None` を返し、`contains` が `false` を返すこと。
    //
    // `test_soa_find_mut`**
    //  - 存在する `Entity` に対し、`find_mut` 経由で内部の値を変更でき、変更が保持されること。
    //  - 存在しない `Entity` に対し、`None` が返ること。
    //
    // `test_soa_require_and_require_mut`
    //  - 存在する `Entity` に対し、`Ok(&Item)` / `Ok(&mut Item)` が返ること。
    //  - 存在しない `Entity` に対し、`Err(MichiuError::ComponentNotFound { e, component })` が返り、`component` にコンテナの型名が含まれること。
    //
    // `test_soa_find_or_default_and_find_or`
    //  - 存在する `Entity`: 格納されている値が返ること。
    //  - 存在しない `Entity`: `Default::default()` の値が返ること。
    //  - 存在する `Entity`: 格納されている値への参照が返ること。
    //  - 存在しない `Entity`: 指定した `fallback` の参照が返ること。

    #[test]
    fn test_soa_find_and_contains() {
        let (_sm, entity) = setup_entity();
        let missing = Entity::null();

        let mut map = TestSecondary::default();
        map.insert(entity, 42);

        assert_eq!(map.find(entity), Some(&42));
        assert!(map.contains(entity));

        assert_eq!(map.find(missing), None);
        assert!(!map.contains(missing));
    }

    #[test]
    fn test_soa_find_mut() {
        let (_sm, entity) = setup_entity();
        let missing = Entity::null();

        let mut map = TestSecondary::default();
        map.insert(entity, 10);

        if let Some(val) = map.find_mut(entity) {
            *val += 5;
        }
        assert_eq!(map.find(entity), Some(&15));
        assert!(map.find_mut(missing).is_none());
    }

    #[test]
    fn test_soa_require_and_require_mut() {
        let (_sm, entity) = setup_entity();
        let missing = Entity::null();

        let mut map = TestSecondary::default();
        map.insert(entity, 100);

        // require
        assert_eq!(map.require(entity).unwrap(), &100);
        match map.require(missing) {
            Err(MichiuUiError::ComponentNotFound { e, component }) => {
                assert_eq!(e, missing);
                assert!(component.contains("TestSecondary"));
            }
            _ => panic!("Expected ComponentNotFound error"),
        }

        // require_mut
        *map.require_mut(entity).unwrap() = 200;
        assert_eq!(map.require(entity).unwrap(), &200);
        assert!(matches!(
            map.require_mut(missing),
            Err(MichiuUiError::ComponentNotFound { .. })
        ));
    }

    #[test]
    fn test_soa_find_or_default_and_find_or() {
        let (_sm, entity) = setup_entity();
        let missing = Entity::null();
        let debug = DebugStore::new();

        let mut map = TestSecondary::default();
        map.insert(entity, 77);

        // find_or_default
        assert_eq!(map.find_or_default(entity, &debug), 77);
        assert_eq!(map.find_or_default(missing, &debug), 0);

        // find_or
        let fallback = 999;
        assert_eq!(map.find_or(entity, &fallback, &debug), &77);
        assert_eq!(map.find_or(missing, &fallback, &debug), &999);
    }

    // 2. `MichiuSoA` のパニック挙動（異常系）
    //
    // `test_soa_at_and_at_mut`**
    //  - 存在する `Entity` では `&Item` を取得できること。
    //  - 存在しない `Entity` に対し `at(e)` を呼ぶと、コンテナ型名・Entity ID・発信元情報を含むメッセージでパニックすること。
    //  - 存在する `Entity` では `&mut Item` を変更できること。
    //  - 存在しない `Entity` に対し `at_mut(e)` を呼ぶとパニックすること。
    //
    // 4. マクロ群の展開と挙動検証
    //
    // `test_define_macros`**
    //  - 単一型引数の呼び出しで `MichiuSoA` が正しく実装され、`Deref`/`DerefMut` が動作すること。
    //  - 2型引数（カスタムキー）の呼び出しで型が正常に生成されること。
    //  - 単一型引数の呼び出しで `SparseSecondaryMap` に対する `MichiuSoA` が動作すること。
    //  - `SlotMap` をラップした型が生成され、挿入・取得および `Deref`/`DerefMut` が動作すること。
    //  - `define_vec!`: `Vec` の操作（push, len 等）および所有権・参照での `into_iter()` が動作すること。
    //  - `define_smallvec!`: `SmallVec` の操作および `into_iter()` が動作すること。

    #[test]
    fn test_soa_at_and_at_mut() {
        let (_sm, entity) = setup_entity();
        let missing = Entity::null();

        let mut map = TestSecondary::default();
        map.insert(entity, 50);

        assert_eq!(*map.at(entity), 50);
        *map.at_mut(entity) = 60;
        assert_eq!(*map.at(entity), 60);

        // at の panic 検証
        let res_at = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = map.at(missing);
        }));
        assert!(res_at.is_err());

        // at_mut の panic 検証
        let res_at_mut = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = map.at_mut(missing);
        }));
        assert!(res_at_mut.is_err());
    }

    #[test]
    fn test_define_macros() {
        let (_sm, entity) = setup_entity();

        // define_sparse_secondary
        let mut sparse = TestSparseSecondary::default();
        sparse.insert(entity, 12);
        assert_eq!(sparse.find(entity), Some(&12));

        // define_slotmap
        let mut slot = TestSlotMap::default();
        let k = slot.insert(100);
        assert_eq!(slot[k], 100);

        // define_vec (Deref, DerefMut, IntoIterator)
        let mut v = TestVec::default();
        v.push(1);
        v.push(2);
        assert_eq!(v.len(), 2);
        assert_eq!((&v).into_iter().copied().collect::<Vec<_>>(), vec![1, 2]);

        // define_smallvec
        let mut sv = TestSmallVec::default();
        sv.push(10);
        assert_eq!(sv.len(), 1);
        assert_eq!(sv.into_iter().collect::<Vec<_>>(), vec![10]);
    }
}
