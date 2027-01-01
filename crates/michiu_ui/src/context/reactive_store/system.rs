use crate::{
    Context, EffectCategory, EffectId, Effects, Entity, IntoEffectProp, MichiuSoA, Prop,
    ReactEffectToEntities, ReactEffects, ReactEntityEffects, ReactPendingEffects, ReactProviders,
    ReactSignals, ReactSubscribers, ReactiveStore, ReadSignal, TopoEntities, TopoFlatDfsSequence,
    TopoParents, TopologyStore, WriteSignal, execute_effect,
};
use michiu_view::{ViewMut, ViewRef, muts, prelude::ViewStoreExt, view_fn};
use smallvec::SmallVec;

impl ReactiveStore {
    /// 要素の階層トポロジーを親に向かって遡り、最初に見つかった型 T の `ReadSignal` を解決して返す
    #[track_caller]
    #[inline]
    pub(crate) fn use_r_provided_from<T: 'static>(
        e: Entity,
        v_ref: ViewRef<(TopoParents, ReactProviders)>,
    ) -> Option<ReadSignal<T>> {
        let (parents, providers) = v_ref.unpack();
        let type_id = std::any::TypeId::of::<T>();
        // 親要素へ遡るイテレータを生成
        std::iter::successors(Some(e), |&curr| *parents.at(curr)).find_map(|cur| {
            providers
                .find(cur)
                .and_then(|f| f.get(&type_id))
                .map(|&signal_id| ReadSignal::new(signal_id))
        })
    }

    #[track_caller]
    pub(crate) fn resolve_entity_effect(v_ref: ViewRef<ReactEffectToEntities>) -> Option<Entity> {
        // ACTIVE_EFFECT（エフェクト実行中）から解決
        if let Some(effect_id) = crate::ACTIVE_EFFECT.with(std::cell::Cell::get) {
            return v_ref.get(effect_id).copied();
        }

        // ACTIVE_EFFECT が None であれば、ACTIVE_ENTITY にフォールバック
        if let Some(entity) = crate::ACTIVE_ENTITY.with(std::cell::Cell::get) {
            return Some(entity);
        }

        None
    }

    /// 親ツリーを遡り、最初に見つかった型 T の `WriteSignal` を解決して返す
    #[track_caller]
    #[inline]
    pub(crate) fn use_w_provided_from<T: Send + 'static>(
        e: Entity,
        v_ref: ViewRef<(TopoParents, ReactProviders)>,
    ) -> Option<WriteSignal<T>> {
        let (parents, providers) = v_ref.unpack();
        let type_id = std::any::TypeId::of::<T>();
        // 親要素へ遡るイテレータを生成
        std::iter::successors(Some(e), |&curr| *parents.at(curr)).find_map(|cur| {
            providers
                .find(cur)
                .and_then(|map| map.get(&type_id))
                .map(|&signal_id| WriteSignal::new(signal_id))
        })
    }

    #[inline]
    #[view_fn]
    pub(crate) fn remove_entity_effect_by_category(
        old: EffectId,
        v_mut: ViewMut<(ReactEffects, ReactEffectToEntities, ReactPendingEffects)>,
    ) {
        v_mut.react_effects.remove(old); // エフェクト実体を削除
        v_mut.react_effect_to_entities.remove(old); // 要素との紐付けを解除
        v_mut.react_pending_effects.retain(|&x| x != old); // 実行待ちキューから排除
    }

    /// 要素にエフェクトをカテゴリ指定付きで紐づけて登録。
    /// 同一カテゴリのエフェクトが既に存在する場合、自動的に古いエフェクトを破棄してから上書き。
    /// EffectCategory::Custom の場合は、key が `None` なら古いエフェクトは破棄しない。`Some` かつ key が同じ場合にのみ古いエフェクトを破棄する。
    #[inline]
    pub(crate) fn register_entity_effect(
        e: Entity,
        category: EffectCategory,
        effect_id: EffectId,
        mut effects: ViewMut<ReactEntityEffects>,
        mut v_mut: ViewMut<(ReactEffects, ReactEffectToEntities, ReactPendingEffects)>,
    ) {
        // 既に登録済みの場合は、更新処理を行って早期リターン
        if let Some(e) = effects.find_mut(e) {
            if !matches!(category, EffectCategory::Custom(None))
                && let Some(pos) = e.iter().position(|(cat, _)| *cat == category)
            {
                let (_, old) = e.remove(pos);
                ReactiveStore::remove_entity_effect_by_category(old, v_mut.narrow());
            }
            e.push((category, effect_id));
            return;
        }
        // 未登録の場合
        effects.insert(e, smallvec::smallvec![(category, effect_id)]);
    }

    /// 要素に動的エフェクトを登録し初期評価を実行
    #[view_fn]
    pub(crate) fn create_entity_effect<F>(
        e: Entity,
        category: EffectCategory,
        v_mut: ViewMut<(
            ReactEffects,
            ReactEntityEffects,
            ReactEffectToEntities,
            ReactPendingEffects,
        )>,
        f: F,
    ) -> EffectId
    where
        F: FnMut(&mut Context) + 'static,
    {
        let effect_id = v_mut.react_effects.insert(Effects(Box::new(f)));

        // 初回評価が走る前に要素との紐付けを登録
        v_mut.react_effect_to_entities.insert(effect_id, e);

        // 要素のエフェクトリストに登録し、古い同じカテゴリのエフェクトがあれば破棄
        let (outer, sub_target) = v_mut.split_view();
        ReactiveStore::register_entity_effect(e, category, effect_id, outer, sub_target);

        // 即時実行を廃止。トポロジーが整うまで初回評価を一時保留
        v_mut.react_pending_effects.push(effect_id);

        effect_id
    }

    /// 指定された要素もしくはルート要素に対してシグナルコンテキストを提供
    #[inline]
    pub(crate) fn provide<T: Send + 'static>(
        e: Option<Entity>,
        read_signal: ReadSignal<T>,
        mut providers: ViewMut<ReactProviders>,
        v_ref: ViewRef<(TopoEntities, TopoParents, TopoFlatDfsSequence)>,
    ) {
        let e = if let Some(e) = e {
            e
        } else {
            let Some(root) = TopologyStore::find_root(v_ref) else {
                return;
            };
            root
        };
        let Some(entry) = providers.entry(e) else {
            return;
        };

        let map = entry.or_default();
        map.insert(std::any::TypeId::of::<T>(), read_signal.id);
    }

    /// Context インスタンスから直接シグナルを生成。
    /// これにより `build_ui` の外側（メインスレッド上）でもシグナルを定義できる。
    #[inline]
    pub(crate) fn create_signal<T: Send + 'static>(
        initial_value: T,
        v_mut: ViewMut<(ReactSignals, ReactSubscribers)>,
    ) -> (ReadSignal<T>, WriteSignal<T>) {
        let (sinals, subscribers) = v_mut.unpack();
        let e = sinals.insert(Box::new(initial_value));
        subscribers.insert(e, SmallVec::new());
        (ReadSignal::new(e), WriteSignal::new(e))
    }

    #[inline]
    pub(crate) fn evaluate_pending_entity_effects(
        mut v_mut: ViewMut<ReactPendingEffects>,
        v_ref: ViewRef<ReactEffects>,
    ) {
        // レイアウトが再計算される前に、溜まっているすべてのエフェクトを評価完了させる
        if v_mut.is_empty() {
            return;
        }

        let pending: Vec<EffectId> = std::mem::take(&mut v_mut.0);
        for effect_id in pending.into_iter().filter(|&id| v_ref.contains_key(id)) {
            execute_effect(effect_id);
        }
    }
}

impl Context {
    /// 要素に動的エフェクト（Style、Text等のリアクティブクロージャ）を安全に登録し、初期評価を実行します。
    #[inline]
    pub(crate) fn create_entity_effect<F>(
        &mut self,
        entity: Entity,
        category: EffectCategory,
        f: F,
    ) -> EffectId
    where
        F: FnMut(&mut Context) + 'static,
    {
        ReactiveStore::create_entity_effect(entity, category, self.borrow(), f)
    }

    #[inline]
    pub(crate) fn remove_entity_effect_by_category(&mut self, old: EffectId) {
        ReactiveStore::remove_entity_effect_by_category(old, self.borrow());
    }

    #[inline]
    pub(crate) fn bind_prop_with<T: 'static, M>(
        &mut self,
        e: Entity,
        prop: impl IntoEffectProp<T, M>,
        category: EffectCategory,
        mut f: impl FnMut(&mut Context, T) + 'static,
    ) {
        match prop.into_effect_prop() {
            Prop::None => {}
            Prop::Static(val) => {
                if let Some(effects) = muts!(self, ReactEntityEffects).find_mut(e)
                    && !matches!(category, EffectCategory::Custom(None))
                    && let Some(pos) = effects.iter().position(|(cat, _)| *cat == category)
                {
                    let (_, old_id) = effects.remove(pos);
                    self.remove_entity_effect_by_category(old_id);
                }
                f(self, val);
            }
            Prop::Dynamic(df) => {
                self.create_entity_effect(e, category, move |cx| {
                    let val = df();
                    f(cx, val);
                });
            }
        }
    }
}
