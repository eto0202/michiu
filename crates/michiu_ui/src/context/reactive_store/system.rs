use crate::{
    Context, EffectCategory, EffectId, Effects, Entity, IntoEffectProp, MichiuSoA, Prop,
    ReactEffectToEntitySecondary, ReactEffectsSlot, ReactEntityEffectsSecondary,
    ReactPendingEffectsVec, ReactProvidersSparse, ReactSignalsSlot, ReactSubscribersSecondary,
    ReactiveStore, ReadSignal, TopoEntitiesSlot, TopoFlatDfsSequence, TopoParentsSecondary,
    TopologyStore, WriteSignal, execute_effect,
};
use smallvec::SmallVec;

impl ReactiveStore {
    /// 要素の階層トポロジーを親に向かって遡り、最初に見つかった型 T の `ReadSignal` を解決して返す
    #[track_caller]
    #[inline]
    pub(crate) fn use_r_provided_from<T: 'static>(
        id: Entity,
        react_providers: &ReactProvidersSparse,
        topo_parents: &TopoParentsSecondary,
    ) -> Option<ReadSignal<T>> {
        let type_id = std::any::TypeId::of::<T>();

        // 親要素へ遡るイテレータを生成
        std::iter::successors(Some(id), |&curr_id| *topo_parents.at(curr_id)).find_map(|curr_id| {
            react_providers
                .find(curr_id)
                .and_then(|map| map.get(&type_id))
                .map(|&signal_id| ReadSignal::new(signal_id))
        })
    }

    #[track_caller]
    pub(crate) fn resolve_entity_effect(
        react_effect_to_entity: &ReactEffectToEntitySecondary,
    ) -> Option<Entity> {
        // ACTIVE_EFFECT（エフェクト実行中）から解決
        if let Some(effect_id) = crate::ACTIVE_EFFECT.with(std::cell::Cell::get) {
            return react_effect_to_entity.get(effect_id).copied();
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
        react_providers: &ReactProvidersSparse,
        topo_parents: &TopoParentsSecondary,
    ) -> Option<WriteSignal<T>> {
        let type_id = std::any::TypeId::of::<T>();

        // 親要素へ遡るイテレータを生成
        std::iter::successors(Some(e), |&curr_e| *topo_parents.at(curr_e)).find_map(|curr_e| {
            react_providers
                .find(curr_e)
                .and_then(|map| map.get(&type_id))
                .map(|&signal_id| WriteSignal::new(signal_id))
        })
    }

    #[inline]
    pub(crate) fn remove_entity_effect_by_category(
        old_id: EffectId,
        react_effects: &mut ReactEffectsSlot,
        react_effect_to_entity: &mut ReactEffectToEntitySecondary,
        react_pending_entity_effects: &mut ReactPendingEffectsVec,
    ) {
        react_effects.remove(old_id); // エフェクト実体を削除
        react_effect_to_entity.remove(old_id); // 要素との紐付けを解除
        react_pending_entity_effects.retain(|&x| x != old_id); // 実行待ちキューから排除
    }

    /// 要素にエフェクトをカテゴリ指定付きで紐づけて登録。
    /// 同一カテゴリのエフェクトが既に存在する場合、自動的に古いエフェクトを破棄してから上書き。
    /// EffectCategory::Custom の場合は、key が `None` なら古いエフェクトは破棄しない。`Some` かつ key が同じ場合にのみ古いエフェクトを破棄する。
    #[inline]
    pub(crate) fn register_entity_effect(
        entity: Entity,
        category: EffectCategory,
        effect_id: EffectId,
        react_effects: &mut ReactEffectsSlot,
        react_entity_effects: &mut ReactEntityEffectsSecondary,
        react_effect_to_entity: &mut ReactEffectToEntitySecondary,
        react_pending_entity_effects: &mut ReactPendingEffectsVec,
    ) {
        // 既に登録済みの場合は、更新処理を行って早期リターン
        if let Some(e) = react_entity_effects.find_mut(entity) {
            if !matches!(category, EffectCategory::Custom(None))
                && let Some(pos) = e.iter().position(|(cat, _)| *cat == category)
            {
                let (_, old_id) = e.remove(pos);
                ReactiveStore::remove_entity_effect_by_category(
                    old_id,
                    react_effects,
                    react_effect_to_entity,
                    react_pending_entity_effects,
                );
            }
            e.push((category, effect_id));
            return;
        }
        // 未登録の場合
        react_entity_effects.insert(entity, smallvec::smallvec![(category, effect_id)]);
    }

    /// 要素に動的エフェクトを登録し初期評価を実行
    pub(crate) fn create_entity_effect<F>(
        entity: Entity,
        category: EffectCategory,
        react_effects: &mut ReactEffectsSlot,
        react_entity_effects: &mut ReactEntityEffectsSecondary,
        react_effect_to_entity: &mut ReactEffectToEntitySecondary,
        react_pending_entity_effects: &mut ReactPendingEffectsVec,
        f: F,
    ) -> EffectId
    where
        F: FnMut(&mut Context) + 'static,
    {
        let effect_id = react_effects.insert(Effects(Box::new(f)));

        // 初回評価が走る前に要素との紐付けを登録
        react_effect_to_entity.insert(effect_id, entity);

        // 要素のエフェクトリストに登録し、古い同じカテゴリのエフェクトがあれば破棄
        ReactiveStore::register_entity_effect(
            entity,
            category,
            effect_id,
            react_effects,
            react_entity_effects,
            react_effect_to_entity,
            react_pending_entity_effects,
        );

        // 即時実行を廃止。トポロジーが整うまで初回評価を一時保留
        react_pending_entity_effects.push(effect_id);

        effect_id
    }

    /// 指定された要素もしくはルート要素に対してシグナルコンテキストを提供
    #[inline]
    pub(crate) fn provide<T: Send + 'static>(
        id: Option<Entity>,
        read_signal: ReadSignal<T>,
        react_providers: &mut ReactProvidersSparse,
        topo_entities: &TopoEntitiesSlot,
        topo_parents: &TopoParentsSecondary,
        topo_flat_dfs_sequence: &TopoFlatDfsSequence,
    ) {
        let id = if let Some(i) = id {
            i
        } else {
            let Some(i) =
                TopologyStore::find_root(topo_entities, topo_parents, topo_flat_dfs_sequence)
            else {
                return;
            };
            i
        };
        let Some(entry) = react_providers.entry(id) else {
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
        react_signals: &mut ReactSignalsSlot,
        react_subscribers: &mut ReactSubscribersSecondary,
    ) -> (ReadSignal<T>, WriteSignal<T>) {
        let id = react_signals.insert(Box::new(initial_value));

        react_subscribers.insert(id, SmallVec::new());

        (ReadSignal::new(id), WriteSignal::new(id))
    }

    #[inline]
    pub(crate) fn evaluate_pending_entity_effects(
        react_pending_entity_effects: &mut ReactPendingEffectsVec,
        react_effects: &ReactEffectsSlot,
    ) {
        // レイアウトが再計算される前に、溜まっているすべてのエフェクトを評価完了させる
        if react_pending_entity_effects.is_empty() {
            return;
        }

        let pending: Vec<EffectId> = std::mem::take(react_pending_entity_effects);
        for effect_id in pending
            .into_iter()
            .filter(|&id| react_effects.contains_key(id))
        {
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
        ReactiveStore::create_entity_effect(
            entity,
            category,
            &mut self.reactive.react_effects,
            &mut self.reactive.react_entity_effects,
            &mut self.reactive.react_effect_to_entity,
            &mut self.reactive.react_pending_entity_effects,
            f,
        )
    }

    #[inline]
    pub(crate) fn remove_entity_effect_by_category(&mut self, old_id: EffectId) {
        ReactiveStore::remove_entity_effect_by_category(
            old_id,
            &mut self.reactive.react_effects,
            &mut self.reactive.react_effect_to_entity,
            &mut self.reactive.react_pending_entity_effects,
        );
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
                if let Some(effects) = self.reactive.react_entity_effects.find_mut(e)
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

    #[inline]
    pub(crate) fn evaluate_pending_entity_effects(&mut self) {
        ReactiveStore::evaluate_pending_entity_effects(
            &mut self.reactive.react_pending_entity_effects,
            &self.reactive.react_effects,
        );
    }
}
