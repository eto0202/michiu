use crate::{
    ActiveTransition, AnimationCurve, BasicLayout, BorderAlignment, BorderStyle, CapacityConfig,
    CaretBlinkState, CascadeInteractionState, Color, ComponentMask, ContInputSparse, Context,
    CursorIcon, DEFAULT_BASIC, DebugStore, EdgeInsets, EffectCategory, Entity,
    EventCurrentPointerPos, EventInteractionStates, FocusTrigger, Focusable, FontDate,
    GlobalCursorIcon, IDENTITY_MATRIX, InteractionScope, InteractionStyles,
    LayoutBaseBasicSecondary, LayoutBasicSecondary, LayoutDirtyEntitiesVec, LayoutStore,
    LayoutTaffyNodesSecondary, LayoutTaffyTree, MichiuSoA, ModTarget, Modifier,
    OutClipRectsSecondary, OutRectsSecondary, OutputStore, PlaybackCount, Point, PointerEvents,
    PropertyList, ReactEntityEffectsSecondary, ScrollbarDisplay, ScrollbarStylesSparse,
    SysTextBufferSparse, SystemStore, TargetStyle, TopoChildrenSecondary, TopoEntitiesSlot,
    TopoIsSortDirty, TopoMasksSecondary, TopoParentsSecondary, TopologyStore, TransitionValue,
    UserSelect, Val, VisualProperty, WindowLastSize, define_secondary, define_sparse_secondary,
    define_vec,
};
use derive_more::IntoIterator;
use michiu_view::{DodStore, dod_cols};
use rustc_hash::{FxBuildHasher, FxHashSet};
use slotmap::{SecondaryMap, SparseSecondaryMap};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};

/// CPU 側で現在再生中の動的なキーフレームアニメーションの状態
#[derive(Debug, Clone)]
pub struct ActiveAnimation {
    pub property: PropertyList,
    pub start_time: Instant,
    pub duration: Duration,
    pub iteration_count: PlaybackCount,
    pub curve: AnimationCurve,

    // 回転アニメーションなどのために、現在の周回（ループ）における開始ベース値と目標値を定義
    pub start_value: TransitionValue,
    pub end_value: TransitionValue,
}

define_secondary!(pub struct RenderVisualSecondary(VisualProperty));
define_secondary!(pub struct RenderBaseVisualSecondary(VisualProperty));
define_secondary!(pub struct RenderInteractionSecondary(InteractionStyles));

define_sparse_secondary!(pub struct RenderActiveTransitionsSparse(Vec<ActiveTransition>));
define_sparse_secondary!(pub struct RenderActiveAnimationsSparse(Vec<ActiveAnimation>));

define_vec!(pub struct RenderDirtyEntitiesVec(Entity));

impl RenderVisualSecondary {
    #[inline]
    pub(crate) fn auto_wrap(&self, id: Entity) -> bool {
        self.find(id).and_then(|v| v.auto_wrap).unwrap_or(false)
    }
    #[inline]
    pub(crate) fn font(&self, id: Entity) -> FontDate {
        self.find(id).map_or_default(|v| v.font.clone())
    }

    #[inline]
    pub(crate) fn user_select(&self, id: Entity) -> UserSelect {
        self.find(id)
            .and_then(|v| v.user_select)
            .unwrap_or_default()
    }

    #[inline]
    pub(crate) fn pointer_events(
        &self,
        id: Entity,
        rnd_base_visual: &RenderBaseVisualSecondary,
    ) -> PointerEvents {
        self.find(id)
            .and_then(|v| v.pointer_events)
            .or_else(|| rnd_base_visual.find(id).and_then(|v| v.pointer_events))
            .unwrap_or_default()
    }

    #[inline]
    pub(crate) fn focusable(&self, id: Entity) -> Focusable {
        self.find(id).and_then(|v| v.focusable).unwrap_or_default()
    }
}

dod_cols! {
    #[derive(Debug, Clone, Default, IntoIterator)]
    #[into_iterator(owned, ref, ref_mut)]
    pub RenderActiveExternalVisualHash(pub FxHashSet<Entity>);

    #[derive(Debug, Clone, Default)]
    pub RenderLastTickTime(pub Option<Instant>);
}

#[derive(DodStore)]
pub struct RenderStore {
    pub(crate) rnd_dirty_entities: RenderDirtyEntitiesVec,
    pub(crate) rnd_visual: RenderVisualSecondary,
    pub(crate) rnd_base_visual: RenderBaseVisualSecondary,
    pub(crate) rnd_interaction: RenderInteractionSecondary,
    pub(crate) rnd_active_transitions: RenderActiveTransitionsSparse,
    pub(crate) rnd_active_animations: RenderActiveAnimationsSparse,
    pub(crate) rnd_active_external_visual: RenderActiveExternalVisualHash,
    pub(crate) rnd_last_tick_time: RenderLastTickTime,
}

impl Default for RenderStore {
    fn default() -> Self {
        Self::new()
    }
}

impl RenderStore {
    #[must_use]
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            rnd_dirty_entities: RenderDirtyEntitiesVec(Vec::new()),
            rnd_visual: RenderVisualSecondary(SecondaryMap::new()),
            rnd_base_visual: RenderBaseVisualSecondary(SecondaryMap::new()),
            rnd_interaction: RenderInteractionSecondary(SecondaryMap::new()),
            rnd_active_transitions: RenderActiveTransitionsSparse(SparseSecondaryMap::new()),
            rnd_active_animations: RenderActiveAnimationsSparse(SparseSecondaryMap::new()),
            rnd_active_external_visual: FxHashSet::default().into(),
            rnd_last_tick_time: None.into(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            rnd_dirty_entities: RenderDirtyEntitiesVec(Vec::with_capacity(c.rnd_dirty_entities)),
            rnd_visual: RenderVisualSecondary(SecondaryMap::with_capacity(c.rnd_visual)),
            rnd_base_visual: RenderBaseVisualSecondary(SecondaryMap::with_capacity(
                c.rnd_base_visual,
            )),
            rnd_interaction: RenderInteractionSecondary(SecondaryMap::with_capacity(
                c.rnd_interaction,
            )),
            rnd_active_transitions: RenderActiveTransitionsSparse(
                SparseSecondaryMap::with_capacity(c.rnd_active_transitions),
            ),
            rnd_active_animations: RenderActiveAnimationsSparse(SparseSecondaryMap::with_capacity(
                c.rnd_active_animations,
            )),
            rnd_active_external_visual: FxHashSet::with_capacity_and_hasher(
                c.rnd_active_external_visual,
                FxBuildHasher,
            )
            .into(),
            ..Default::default()
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.rnd_dirty_entities.clear();
        self.rnd_visual.clear();
        self.rnd_base_visual.clear();
        self.rnd_interaction.clear();
        self.rnd_active_transitions.clear();
        self.rnd_active_animations.clear();
        self.rnd_active_external_visual.clear();
        self.rnd_last_tick_time.0 = None;
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.rnd_dirty_entities.retain(|&x| x != id);
        self.rnd_visual.remove(id);
        self.rnd_base_visual.remove(id);
        self.rnd_interaction.remove(id);
        self.rnd_active_transitions.remove(id);
        self.rnd_active_animations.remove(id);
        self.rnd_active_external_visual.remove(&id);
    }
}

impl RenderStore {
    #[inline]
    pub(crate) fn mark_render_dirty(
        id: Entity,
        topo_active_masks: &mut TopoMasksSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
    ) {
        let mask = topo_active_masks.at_mut(id);

        if mask.has(ComponentMask::STATE_QUEUED_RENDER) {
            return;
        }
        mask.set(ComponentMask::STATE_QUEUED_RENDER);
        rnd_dirty_entities.push(id);
    }

    /// 描画（レンダー）ダーティ状態として登録された要素をすべてクリアします。
    #[inline]
    pub(crate) fn clear_render_dirty(
        topo_active_masks: &mut TopoMasksSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
    ) {
        for id in rnd_dirty_entities.drain(..) {
            // 過去に詰まれたIDのため、破棄されて死んでいる可能性がある
            let Some(mask) = topo_active_masks.find_mut(id) else {
                continue;
            };
            mask.unset(ComponentMask::STATE_QUEUED_RENDER);
        }
        rnd_dirty_entities.clear();
    }

    #[inline]
    pub(crate) fn get_visual_property_mut<'a>(
        id: Entity,
        target: ModTarget,
        rnd_base_visual: &'a mut RenderBaseVisualSecondary,
        rnd_interaction: &'a mut RenderInteractionSecondary,
    ) -> &'a mut VisualProperty {
        if target == ModTarget::Base {
            rnd_base_visual.at_mut(id)
        } else {
            if !rnd_interaction.contains_key(id) {
                rnd_interaction.insert(id, InteractionStyles::default());
            }
            // 上で入れたばっかだから Some のはず
            let styles = rnd_interaction.at_mut(id);
            let style_ref = styles.get_mod_target_mut(target);
            &mut Arc::make_mut(&mut style_ref.inner).visual_property
        }
    }

    #[inline]
    pub(crate) fn has_transitions(rnd_active_transitions: &RenderActiveTransitionsSparse) -> bool {
        !rnd_active_transitions.is_empty()
            && rnd_active_transitions.values().any(|list| !list.is_empty())
    }

    #[inline]
    pub(crate) fn has_animations(rnd_active_animations: &RenderActiveAnimationsSparse) -> bool {
        !rnd_active_animations.is_empty()
            && rnd_active_animations.values().any(|list| !list.is_empty())
    }

    #[inline]
    pub(crate) fn has_blinking_caret(
        evt_interaction_states: &EventInteractionStates,
        cont_input_contents: &ContInputSparse,
    ) -> bool {
        evt_interaction_states
            .focused
            .and_then(|id| cont_input_contents.find(id))
            .and_then(|c| c.last_caret_visible)
            .is_some_and(CaretBlinkState::needs_redraw_loop)
    }

    #[inline]
    pub(crate) fn has_active_transient_scrollbar(bar_styles: &ScrollbarStylesSparse) -> bool {
        bar_styles.values().any(|sb_state| {
            sb_state.style.display == ScrollbarDisplay::Transient
                && sb_state
                    .last_scroll_time
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(1500))
        })
    }

    /// 現在、アクティブに動いているトランジションがあるか判定します
    pub(crate) fn has_active_frame(
        evt_interaction_states: &EventInteractionStates,
        evt_current_pointer_position: &EventCurrentPointerPos,
        cont_input_contents: &ContInputSparse,
        bar_styles: &ScrollbarStylesSparse,
        rnd_visual: &RenderVisualSecondary,
        rnd_active_transitions: &RenderActiveTransitionsSparse,
        rnd_active_animations: &RenderActiveAnimationsSparse,
        out_clip_rects: &OutClipRectsSecondary,
        debug: &DebugStore,
    ) -> bool {
        // ドラッグ選択中でポインタが可視境界外にある場合も継続
        let has_drag_autoscroll = OutputStore::is_drag_autoscroll_active(
            evt_interaction_states,
            evt_current_pointer_position,
            rnd_visual,
            out_clip_rects,
            debug,
        );

        // トランジションのアクティブ判定
        let has_transitions = RenderStore::has_transitions(rnd_active_transitions);

        // キーフレームアニメーションのアクティブ判定
        let has_animations = RenderStore::has_animations(rnd_active_animations);

        // フォーカスされたインプットがあり、キャレット点滅が有効な間は描画ループを駆動
        let has_blinking_input =
            RenderStore::has_blinking_caret(evt_interaction_states, cont_input_contents);

        // 一時的表示スクロールバーのフェード進行中は描画更新ループを継続
        let has_active_transient_scrollbar =
            RenderStore::has_active_transient_scrollbar(bar_styles);

        has_transitions
            || has_animations
            || has_blinking_input
            || has_active_transient_scrollbar
            || has_drag_autoscroll
    }

    /// 指定された動的状態に切り替わる際、
    /// その要素に割り当てられている状態スタイルがレイアウトの再計算を必要とするか判定。
    pub(crate) fn does_state_require_layout(
        id: Entity,
        state_flag: u128,
        rnd_interaction: &RenderInteractionSecondary,
    ) -> bool {
        let Some(interaction) = rnd_interaction.find(id) else {
            return false;
        };

        // 対象となる状態スタイルを取得
        let target_style = interaction.get_self_style(state_flag);

        // 指定された状態スタイルが存在する場合のみ、内部マスクを検証
        let Some(style) = target_style else {
            return false;
        };

        let mask = style.inner.mask;
        // 基本レイアウト、Flexレイアウト、またはGridレイアウト変更が含まれていれば true
        mask.has_basic_layout()
            || mask.has_flex_layout()
            || mask.has(ComponentMask::STYLE_FONT_SIZE)
            || mask.has(ComponentMask::STYLE_AUTO_WRAP)
    }

    #[track_caller]
    pub(crate) fn resolv_focus_style(
        id: Entity,
        active_mask: &ComponentMask,
        flag: u128,
        topo_parents: &TopoParentsSecondary,
        rnd_visual: &RenderVisualSecondary,
        rnd_interaction: &RenderInteractionSecondary,
    ) -> Option<Modifier> {
        if !active_mask.has(flag) {
            return None;
        }
        let self_style = rnd_interaction.find(id).and_then(|interaction| {
            if flag == ComponentMask::STATE_FOCUSED_VISIBLE {
                interaction.focused_visible.clone()
            } else {
                interaction.focused.clone()
            }
        });

        if let Some(style) = self_style {
            return Some(style);
        }

        let focus_mode = rnd_visual.focusable(id);

        let is_trigger_match = match (flag, focus_mode) {
            (ComponentMask::STATE_FOCUSED, Focusable::Inherit(_)) => true,
            (ComponentMask::STATE_FOCUSED_VISIBLE, Focusable::Inherit(trigger)) => {
                trigger == FocusTrigger::Keyboard || trigger == FocusTrigger::Both
            }
            _ => false,
        };

        if !is_trigger_match {
            return None;
        }

        // 親先祖を上に辿り、最初に focused 疑似スタイルを定義している要素の設定をそのまま借用する
        let mut curr = *topo_parents.at(id);
        while let Some(curr_id) = curr {
            if let Some(parent_interaction) = rnd_interaction.find(curr_id) {
                let parent_style = if flag == ComponentMask::STATE_FOCUSED_VISIBLE {
                    &parent_interaction.focused_visible
                } else {
                    &parent_interaction.focused
                };

                if let Some(p_style) = parent_style {
                    return Some(p_style.clone());
                }
            }
            curr = *topo_parents.at(curr_id);
        }
        None
    }

    #[inline]
    pub(crate) fn cascade_self_interaction(
        interaction: &InteractionStyles,
        active_mask: &ComponentMask,
        resolved_focus: Option<&Modifier>,
        resolved_focus_visible: Option<&Modifier>,
        mut apply: impl FnMut(&Modifier),
    ) {
        for state in CascadeInteractionState::ALL {
            if !active_mask.has(state.mask()) {
                continue;
            }

            let style = match state {
                CascadeInteractionState::Focused => resolved_focus.or(interaction.focused.as_ref()),
                CascadeInteractionState::FocusedVisible => {
                    resolved_focus_visible.or(interaction.focused_visible.as_ref())
                }
                _ => interaction.get_scope_style(InteractionScope::SelfTarget, state),
            };

            if let Some(style) = style {
                apply(style);
            }
        }
    }

    #[inline]
    pub(crate) fn cascade_relational_interaction(
        interaction: &InteractionStyles,
        scope: InteractionScope,
        mut has_relation_state: impl FnMut(u128) -> bool,
        mut apply: impl FnMut(&Modifier),
    ) {
        for state in CascadeInteractionState::ALL {
            let Some(style) = interaction.get_scope_style(scope, state) else {
                continue;
            };

            // スタイルが存在する場合のみツリーを走査
            if has_relation_state(state.mask()) {
                apply(style);
            }
        }

        // any の処理
        let any_style = match scope {
            InteractionScope::Parent => interaction.any_parent.as_ref(),
            InteractionScope::Within => interaction.any_within.as_ref(),
            InteractionScope::SelfTarget => None,
        };

        if let Some(style) = any_style
            && has_relation_state(ComponentMask::STYLE_ACTIVE_INTERACTION_PROPERTY)
        {
            apply(style);
        }
    }

    #[inline]
    pub(crate) fn apply_basic_layout_cascade(
        id: Entity,
        target_layout: &mut BasicLayout,
        active_mask: &ComponentMask,
        resolved_focus: Option<&Modifier>,
        resolved_focus_visible: Option<&Modifier>,
        topo_entities: &TopoEntitiesSlot,
        topo_active_masks: &TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        topo_children: &TopoChildrenSecondary,
        rnd_interaction: &RenderInteractionSecondary,
    ) {
        let Some(interaction) = rnd_interaction.find(id) else {
            return;
        };

        RenderStore::cascade_self_interaction(
            interaction,
            active_mask,
            resolved_focus,
            resolved_focus_visible,
            |style| {
                target_layout.override_with(&style.inner.basic_layout, style.inner.mask);
            },
        );

        if active_mask.has(ComponentMask::STYLE_INTERACTION_PARENT) {
            RenderStore::cascade_relational_interaction(
                interaction,
                InteractionScope::Parent,
                |flag| {
                    TopologyStore::has_parent_with_state(
                        id,
                        flag,
                        topo_entities,
                        topo_active_masks,
                        topo_parents,
                    )
                },
                |style| target_layout.override_with(&style.inner.basic_layout, style.inner.mask),
            );
        }

        if active_mask.has(ComponentMask::STYLE_INTERACTION_WITHIN) {
            RenderStore::cascade_relational_interaction(
                interaction,
                InteractionScope::Within,
                |flag| {
                    TopologyStore::has_descendant_with_state(
                        id,
                        flag,
                        topo_entities,
                        topo_active_masks,
                        topo_children,
                    )
                },
                |style| target_layout.override_with(&style.inner.basic_layout, style.inner.mask),
            );
        }
    }

    #[inline]
    pub(crate) fn apply_interaction_cascades(
        id: Entity,
        target: &mut TargetStyle,
        active_mask: &ComponentMask,
        resolved_focus: Option<&Modifier>,
        resolved_focus_visible: Option<&Modifier>,
        topo_entities: &TopoEntitiesSlot,
        topo_active_masks: &TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        topo_children: &TopoChildrenSecondary,
        rnd_interaction: &RenderInteractionSecondary,
    ) {
        let Some(interaction) = rnd_interaction.find(id) else {
            return;
        };

        RenderStore::cascade_self_interaction(
            interaction,
            active_mask,
            resolved_focus,
            resolved_focus_visible,
            |style| {
                style.inner.apply_visual_property(target);
            },
        );

        if active_mask.has(ComponentMask::STYLE_INTERACTION_PARENT) {
            RenderStore::cascade_relational_interaction(
                interaction,
                InteractionScope::Parent,
                |flag| {
                    TopologyStore::has_parent_with_state(
                        id,
                        flag,
                        topo_entities,
                        topo_active_masks,
                        topo_parents,
                    )
                },
                |style| style.inner.apply_visual_property(target),
            );
        }

        if active_mask.has(ComponentMask::STYLE_INTERACTION_WITHIN) {
            RenderStore::cascade_relational_interaction(
                interaction,
                InteractionScope::Within,
                |flag| {
                    TopologyStore::has_descendant_with_state(
                        id,
                        flag,
                        topo_entities,
                        topo_active_masks,
                        topo_children,
                    )
                },
                |style| style.inner.apply_visual_property(target),
            );
        }
    }

    /// 補間されたアニメーション値を `SoA` のアクティブプロパティへ安全に上書きします
    pub(crate) fn apply_animation_value(
        id: Entity,
        property: PropertyList,
        value: &TransitionValue,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_basic: &mut LayoutBasicSecondary,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        rnd_visual: &mut RenderVisualSecondary,
        debug: &DebugStore,
    ) {
        if !rnd_visual.contains_key(id) {
            rnd_visual.insert(id, VisualProperty::default());
        }
        let v = rnd_visual.at_mut(id);

        // レイアウト変更が発生したか
        let mut is_layout_dirty = false;

        match *value {
            TransitionValue::Color(c) => {
                if property == PropertyList::BackgroundColor {
                    v.bg_color = Some(c);
                } else if property == PropertyList::BorderColor {
                    v.border_color = Some(c);
                }
            }
            TransitionValue::Opacity(o) => {
                v.opacity = Some(o);
            }
            TransitionValue::Transform(m) => {
                v.transform = Some(m);
            }
            TransitionValue::CornerRadius(cr) => {
                v.corner_radius = Some(cr);
            }
            TransitionValue::Width(w) => {
                // 書き込み先は絶対にあるはず
                let layout = lay_basic.at_mut(id);
                layout.size.width = Val::Px(w);
                is_layout_dirty = true;
            }
            TransitionValue::Height(h) => {
                // 書き込み先は絶対にあるはず
                let layout = lay_basic.at_mut(id);
                layout.size.height = Val::Px(h);
                is_layout_dirty = true;
            }
            TransitionValue::BoxShadow(shadow) => {
                v.shadow_params = Some(shadow);
                v.shadow_color = Some(shadow.color);
            }
        }

        if is_layout_dirty {
            LayoutStore::mark_layout_dirty(
                id,
                topo_active_masks,
                topo_parents,
                lay_dirty_entities,
                lay_taffy_tree,
                lay_taffy_nodes,
                debug,
            );
        }
    }

    fn trigger_keyframe_animations_if_needed(
        id: Entity,
        rnd_active_animations: &mut RenderActiveAnimationsSparse,
        rnd_visual: &RenderVisualSecondary,
    ) {
        let Some(visual) = rnd_visual.find(id) else {
            return;
        };
        if visual.keyframe_animations.is_empty() {
            return;
        }

        let now = Instant::now();

        if !rnd_active_animations.contains_key(id) {
            rnd_active_animations.insert(id, Vec::new());
        }
        // 上で入れたばっかなので Some のはず
        let active_list = rnd_active_animations.at_mut(id);

        for anim in &visual.keyframe_animations {
            // すでに同じプロパティのアニメーションが駆動中なら重複起動をスルー
            if active_list.iter().any(|a| a.property == anim.property) {
                continue;
            }

            // 初期値（開始値）と目標値（100%キーフレームに相当する値）を設定
            let (start_val, end_val) = match anim.property {
                PropertyList::Transform => {
                    let start = TransitionValue::Transform(IDENTITY_MATRIX);
                    // Z軸を1周（2PI）回転させる行列を終点にする
                    let end_transform = crate::Transform::new().rotate(std::f32::consts::PI * 2.0);
                    let end = TransitionValue::Transform(end_transform.matrix);
                    (start, end)
                }
                PropertyList::Opacity => {
                    (TransitionValue::Opacity(1.0), TransitionValue::Opacity(0.0)) // フェードアウト等
                }
                _ => continue, // TODO: 他プロパティも定義
            };

            active_list.push(ActiveAnimation {
                property: anim.property,
                start_time: now,
                duration: anim.duration,
                iteration_count: anim.iteration_count,
                curve: anim.curve,
                start_value: start_val,
                end_value: end_val,
            });
        }
    }

    /// 状態の変更を検知しアニメーションが必要な箇所を自動的に開始・制御
    pub(crate) fn resolve_entity_style_state(
        id: Entity,
        allow_transition: bool,
        win_last_size: WindowLastSize,
        sys_text_buffers: &SysTextBufferSparse,
        react_entity_effects: &ReactEntityEffectsSecondary,
        cont_input_contents: &ContInputSparse,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
        topo_entities: &TopoEntitiesSlot,
        topo_parents: &TopoParentsSecondary,
        topo_children: &TopoChildrenSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_basic: &mut LayoutBasicSecondary,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        lay_base_basic: &LayoutBaseBasicSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
        rnd_visual: &mut RenderVisualSecondary,
        rnd_active_transitions: &mut RenderActiveTransitionsSparse,
        rnd_active_animations: &mut RenderActiveAnimationsSparse,
        rnd_base_visual: &RenderBaseVisualSecondary,
        rnd_interaction: &RenderInteractionSecondary,
        out_rects: &OutRectsSecondary,
        debug: &DebugStore,
    ) {
        RenderStore::resolve_visual_styles(
            id,
            allow_transition,
            sys_text_buffers,
            react_entity_effects,
            cont_input_contents,
            topo_active_masks,
            topo_is_sort_dirty,
            topo_entities,
            topo_parents,
            topo_children,
            lay_dirty_entities,
            lay_taffy_tree,
            lay_taffy_nodes,
            rnd_dirty_entities,
            rnd_visual,
            rnd_active_transitions,
            rnd_base_visual,
            rnd_interaction,
            debug,
        );

        RenderStore::resolve_layout_styles(
            id,
            allow_transition,
            win_last_size,
            react_entity_effects,
            topo_entities,
            topo_active_masks,
            topo_parents,
            topo_children,
            lay_dirty_entities,
            lay_taffy_tree,
            lay_basic,
            lay_taffy_nodes,
            lay_base_basic,
            rnd_active_transitions,
            rnd_visual,
            rnd_base_visual,
            rnd_interaction,
            out_rects,
            debug,
        );

        // スタイル解決が完了した結果、自身に新しくキーフレームアニメーション定義が
        // 読み込まれていれば、自動的にそのアニメーションの再生を開始する
        RenderStore::trigger_keyframe_animations_if_needed(id, rnd_active_animations, rnd_visual);
    }

    #[track_caller]
    fn resolve_layout_styles(
        id: Entity,
        allow_transition: bool,
        win_last_size: WindowLastSize,
        react_entity_effects: &ReactEntityEffectsSecondary,
        topo_entities: &TopoEntitiesSlot,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_parents: &TopoParentsSecondary,
        topo_children: &TopoChildrenSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_basic: &mut LayoutBasicSecondary,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        lay_base_basic: &LayoutBaseBasicSecondary,
        rnd_active_transitions: &mut RenderActiveTransitionsSparse,
        rnd_visual: &RenderVisualSecondary,
        rnd_base_visual: &RenderBaseVisualSecondary,
        rnd_interaction: &RenderInteractionSecondary,
        out_rects: &OutRectsSecondary,
        debug: &DebugStore,
    ) {
        let active_mask = topo_active_masks.at(id);
        let has_base_layout = lay_base_basic.contains_key(id);
        let has_active_layout = lay_basic.contains_key(id);

        if !has_base_layout && !has_active_layout {
            return;
        }

        let active_layout = lay_basic.find_or(id, &DEFAULT_BASIC, debug);
        let base_layout = lay_base_basic.find_or_default(id, debug);
        let mut target_layout = base_layout;

        let resolv_focus = |flag| {
            RenderStore::resolv_focus_style(
                id,
                active_mask,
                flag,
                topo_parents,
                rnd_visual,
                rnd_interaction,
            )
        };

        let resolved_focus = resolv_focus(ComponentMask::STATE_FOCUSED);
        let resolved_focus_visible = resolv_focus(ComponentMask::STATE_FOCUSED_VISIBLE);

        RenderStore::apply_basic_layout_cascade(
            id,
            &mut target_layout,
            active_mask,
            resolved_focus.as_ref(),
            resolved_focus_visible.as_ref(),
            topo_entities,
            topo_active_masks,
            topo_parents,
            topo_children,
            rnd_interaction,
        );

        let to_px = |val, is_width| {
            OutputStore::val_to_px(
                id,
                val,
                is_width,
                win_last_size,
                topo_parents,
                out_rects,
                debug,
            )
        };

        let target_w = to_px(target_layout.size.width, true);
        let current_w = to_px(active_layout.size.width, true);
        let target_h = to_px(target_layout.size.height, false);
        let current_h = to_px(active_layout.size.height, false);

        let mut width_triggered = false;
        let mut height_triggered = false;

        let mut if_needed = |prop, start, end| {
            RenderStore::trigger_transition_if_needed(
                id,
                prop,
                start,
                end,
                react_entity_effects,
                rnd_active_transitions,
                rnd_base_visual,
            )
        };

        let can_trigger_width = rnd_visual.find(id).is_some_and(|v| {
            v.transitions.iter().any(|t| {
                t.property_list == PropertyList::Width || t.property_list == PropertyList::Size
            })
        });

        if allow_transition
            && can_trigger_width
            && has_active_layout
            && (current_w - target_w).abs() > 0.01
        {
            width_triggered = if_needed(
                PropertyList::Width,
                TransitionValue::Width(current_w),
                TransitionValue::Width(target_w),
            );
        }

        let can_trigger_height = rnd_visual.find(id).is_some_and(|v| {
            v.transitions.iter().any(|t| {
                t.property_list == PropertyList::Height || t.property_list == PropertyList::Size
            })
        });

        if allow_transition
            && can_trigger_height
            && has_active_layout
            && (current_h - target_h).abs() > 0.01
        {
            height_triggered = if_needed(
                PropertyList::Height,
                TransitionValue::Height(current_h),
                TransitionValue::Height(target_h),
            );
        }

        if !lay_basic.contains_key(id) {
            lay_basic.insert(id, BasicLayout::default());
        }
        let active_layout_mut = lay_basic.at_mut(id);

        // 解決後の target_layout と 現在の active_layout が異なっているか
        let is_layout_changed = *active_layout_mut != target_layout;

        *active_layout_mut = target_layout;

        if width_triggered {
            active_layout_mut.size.width = Val::Px(current_w);
        }
        if height_triggered {
            active_layout_mut.size.height = Val::Px(current_h);
        }

        if is_layout_changed {
            LayoutStore::mark_layout_dirty(
                id,
                topo_active_masks,
                topo_parents,
                lay_dirty_entities,
                lay_taffy_tree,
                lay_taffy_nodes,
                debug,
            );
        }
    }

    #[track_caller]
    fn resolve_visual_styles(
        id: Entity,
        allow_transition: bool,
        sys_text_buffers: &SysTextBufferSparse,
        react_entity_effects: &ReactEntityEffectsSecondary,
        cont_input_contents: &ContInputSparse,
        topo_active_masks: &mut TopoMasksSecondary,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
        topo_entities: &TopoEntitiesSlot,
        topo_parents: &TopoParentsSecondary,
        topo_children: &TopoChildrenSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
        rnd_visual: &mut RenderVisualSecondary,
        rnd_active_transitions: &mut RenderActiveTransitionsSparse,
        rnd_base_visual: &RenderBaseVisualSecondary,
        rnd_interaction: &RenderInteractionSecondary,
        debug: &DebugStore,
    ) {
        let active_mask = topo_active_masks.at(id);
        let has_base_visual = rnd_base_visual.contains_key(id);
        let has_active_visual = rnd_visual.contains_key(id);
        let has_interaction_styles = rnd_interaction.contains_key(id);

        if !has_base_visual && !has_active_visual && !has_interaction_styles {
            return;
        }

        let current = VisualProperty::get_current_style(id, rnd_visual);
        let mut target = VisualProperty::get_target_style(id, rnd_base_visual);

        let resolv_focus = |flag| {
            RenderStore::resolv_focus_style(
                id,
                active_mask,
                flag,
                topo_parents,
                rnd_visual,
                rnd_interaction,
            )
        };

        let focused_style_resolved = resolv_focus(ComponentMask::STATE_FOCUSED);
        let focused_visible_style_resolved = resolv_focus(ComponentMask::STATE_FOCUSED_VISIBLE);

        RenderStore::apply_interaction_cascades(
            id,
            &mut target,
            active_mask,
            focused_style_resolved.as_ref(),
            focused_visible_style_resolved.as_ref(),
            topo_entities,
            topo_active_masks,
            topo_parents,
            topo_children,
            rnd_interaction,
        );

        let mut is_placeholder_active = false;
        if let Some(contents) = cont_input_contents.find(id) {
            let has_no_ime = contents
                .ime_state
                .as_ref()
                .is_none_or(|s| s.composition_text.is_empty());
            if contents.text_empty() && has_no_ime {
                is_placeholder_active = true;
            }
        }

        // 変更評価の計算
        let target_bg_val = target.bg_color.unwrap_or_default();
        let bg_changed = current.bg_color != target_bg_val;

        let target_border_val = target.border_color.unwrap_or_default();
        let border_changed = current.border_color != target_border_val;

        let target_outline_width_val = target.outline_width.unwrap_or_default();
        let outline_width_changed = current.outline_width != target_outline_width_val;

        let target_outline_color_val = target.outline_color.unwrap_or_default();
        let outline_color_changed = current.outline_color != target_outline_color_val;

        let target_outline_offset_val = target.outline_offset.unwrap_or(0.0);
        let outline_offset_changed =
            (current.outline_offset - target_outline_offset_val).abs() > 0.001;

        let target_opacity_val = target.opacity.unwrap_or(1.0);
        let opacity_changed = (current.opacity - target_opacity_val).abs() > 0.001;

        let target_transform_val = target.transform.unwrap_or(IDENTITY_MATRIX);
        let transform_changed = current.transform != target_transform_val;

        let target_transform_origin_val = target.transform_origin.unwrap_or(Point::ORIGIN);
        let transform_origin_changed = current.transform_origin != target_transform_origin_val;

        let target_radius_val = target.corner_radius.unwrap_or_default();
        let radius_changed = current.corner_radius != target_radius_val;

        let target_shadow_val = target.shadow_params.unwrap_or_default();
        let shadow_changed = current.shadow_params != target_shadow_val;

        let target_text_color = target.text_color.unwrap_or(Color::WHITE);
        let text_color_changed = current.text_color != target_text_color;

        let target_font_size = target.font.size.unwrap_or(FontDate::FONT_SIZE);
        let target_font_family = target.font.family.clone();
        let target_font_weight = target.font.weight.unwrap_or_default();
        let target_font_style = target.font.style.unwrap_or_default();
        let target_spacing = target.font.spacing.unwrap_or_default();
        let target_auto_wrap = target.auto_wrap.unwrap_or(false);

        let font_changed = (current.font_size - target_font_size).abs() >= 0.01
            || current.font_family != target_font_family
            || current.font_weight != target_font_weight
            || current.font_style != target_font_style
            || current.spacing != target_spacing
            || current.auto_wrap != target_auto_wrap;

        let target_pointer_events = target.pointer_events.unwrap_or_default();
        let pointer_events_changed = current.pointer_events != target_pointer_events;

        // トランジション判定
        let mut if_needed = |prop, start, end| {
            RenderStore::trigger_transition_if_needed(
                id,
                prop,
                start,
                end,
                react_entity_effects,
                rnd_active_transitions,
                rnd_base_visual,
            )
        };

        let mut bg_triggered = false;
        if allow_transition && bg_changed && has_active_visual {
            bg_triggered = if_needed(
                PropertyList::BackgroundColor,
                TransitionValue::Color(current.bg_color),
                TransitionValue::Color(target_bg_val),
            );
        }

        let mut border_triggered = false;
        if border_changed && has_active_visual {
            border_triggered = if_needed(
                PropertyList::BorderColor,
                TransitionValue::Color(current.border_color),
                TransitionValue::Color(target_border_val),
            );
        }

        let mut opacity_triggered = false;
        if opacity_changed && has_active_visual {
            opacity_triggered = if_needed(
                PropertyList::Opacity,
                TransitionValue::Opacity(current.opacity),
                TransitionValue::Opacity(target_opacity_val),
            );
        }

        let mut transform_triggered = false;
        if transform_changed {
            transform_triggered = if_needed(
                PropertyList::Transform,
                TransitionValue::Transform(current.transform),
                TransitionValue::Transform(target_transform_val),
            );
        }

        let mut radius_triggered = false;
        if radius_changed && has_active_visual {
            radius_triggered = if_needed(
                PropertyList::CornerRadius,
                TransitionValue::CornerRadius(current.corner_radius),
                TransitionValue::CornerRadius(target_radius_val),
            );
        }

        let mut shadow_triggered = false;
        if shadow_changed && has_active_visual {
            shadow_triggered = if_needed(
                PropertyList::BoxShadow,
                TransitionValue::BoxShadow(current.shadow_params),
                TransitionValue::BoxShadow(target_shadow_val),
            );
        }

        // 更新の書き込み
        if bg_triggered
            || border_triggered
            || opacity_triggered
            || transform_triggered
            || radius_triggered
            || shadow_triggered
            || bg_changed
            || border_changed
            || opacity_changed
            || transform_changed
            || radius_changed
            || shadow_changed
            || outline_width_changed
            || outline_color_changed
            || outline_offset_changed
            || text_color_changed
            || font_changed
            || pointer_events_changed
            || rnd_base_visual.contains_key(id)
        {
            if !rnd_visual.contains_key(id) {
                rnd_visual.insert(id, VisualProperty::default());
            }

            let active_vis = rnd_visual.at_mut(id);

            if !bg_triggered {
                active_vis.bg_color = target.bg_color;
            }
            if !border_triggered {
                active_vis.border_color = target.border_color;
            }
            if !opacity_triggered {
                active_vis.opacity = target.opacity;
            }
            if !transform_triggered {
                active_vis.transform = target.transform;
                active_vis.transform_origin = target.transform_origin;
            }
            if !radius_triggered {
                active_vis.corner_radius = target.corner_radius;
            }

            if is_placeholder_active {
                active_vis.text_color = Some(Color::rgb_f32(0.5, 0.5, 0.5));
            } else {
                active_vis.text_color = target.text_color;
            }

            if !shadow_triggered {
                active_vis.shadow_params = target.shadow_params;
                active_vis.shadow_color = target.shadow_color;
            }

            active_vis.border_lengths = target.border_lengths;
            active_vis.border_styles = target.border_styles;
            active_vis.border_alignments = target.border_alignments;

            active_vis.outline_width = target.outline_width;
            active_vis.outline_color = target.outline_color;
            active_vis.outline_lengths = target.outline_lengths;
            active_vis.outline_styles = target.outline_styles;
            active_vis.outline_alignments = target.outline_alignments;
            active_vis.outline_offset = target.outline_offset;

            active_vis.select_bg_color = target.select_bg_color;
            active_vis.select_text_color = target.select_text_color;

            active_vis.cursor = target.cursor;
            active_vis.resizable_cursor = target.resizable_cursor;

            active_vis.font.clone_from(&target.font);
            active_vis.auto_wrap = target.auto_wrap;

            active_vis.pointer_events = target.pointer_events;

            if let Some(base_vis) = rnd_base_visual.find(id) {
                active_vis.z_index = base_vis.z_index;
                active_vis.backdrop = base_vis.backdrop;
                active_vis.bg_gradient = base_vis.bg_gradient;
                active_vis.transitions.clone_from(&base_vis.transitions);
                active_vis
                    .keyframe_animations
                    .clone_from(&base_vis.keyframe_animations);
                active_vis.focusable = base_vis.focusable;
                active_vis.prevent_focus_steal = base_vis.prevent_focus_steal;
                active_vis.prevent_focus_steal_within = base_vis.prevent_focus_steal_within;
                active_vis.transform_inherit = target.transform_inherit;
                active_vis.user_select = base_vis.user_select;
            }

            if font_changed {
                SystemStore::clear_text_buffer_cache(id, sys_text_buffers);
                LayoutStore::mark_layout_dirty(
                    id,
                    topo_active_masks,
                    topo_parents,
                    lay_dirty_entities,
                    lay_taffy_tree,
                    lay_taffy_nodes,
                    debug,
                );
            }

            if transform_changed || transform_origin_changed {
                *topo_is_sort_dirty = true.into();
            }

            RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);
        }
    }

    /// 必要に応じてトランジションを起動、または上書き（逆再生含む）します
    pub(crate) fn trigger_transition_if_needed(
        id: Entity,
        property_list: PropertyList,
        start_value: TransitionValue,
        end_value: TransitionValue,
        react_entity_effects: &ReactEntityEffectsSecondary,
        rnd_active_transitions: &mut RenderActiveTransitionsSparse,
        rnd_base_visual: &RenderBaseVisualSecondary,
    ) -> bool {
        // スタイルの再評価エフェクトの実行中であるか
        let is_style_evaluating = crate::signal::ACTIVE_EFFECT.with(|cell| {
            if let Some(effect_id) = cell.get() {
                // 現在走っているエフェクトがいずれかの要素の StyleCategory::Style のものであるか走査
                react_entity_effects.values().any(|list| {
                    list.iter()
                        .any(|(cat, eff_id)| *eff_id == effect_id && *cat == EffectCategory::Style)
                })
            } else {
                false
            }
        });

        // スタイルエフェクト評価中であればトランジションの開始を完全拒否して値の即時書き換え
        if is_style_evaluating {
            return false;
        }

        let Some(visual) = rnd_base_visual.find(id) else {
            return false;
        };

        let Some(t) = visual
            .transitions
            .iter()
            .find(|t| t.property_list == property_list || t.property_list == PropertyList::Size)
        else {
            return false;
        };

        let Some(entry) = rnd_active_transitions.entry(id) else {
            return false;
        };

        let active_list = entry.or_insert_with(Vec::new);
        let now = Instant::now();

        // 割り込み処理の解決（すでに同じアニメーションが走っている場合）
        if let Some(existing) = active_list
            .iter_mut()
            .find(|et| et.property_list == property_list)
        {
            // 同一目的地なら何もしない
            if existing.end_value == end_value {
                return true;
            }

            // 中間補間位置を計算
            let elapsed = existing
                .start_time
                .map_or(Duration::ZERO, |st| now.duration_since(st));
            let progress = (elapsed.as_secs_f32() / existing.duration.as_secs_f32()).min(1.0);
            let eased_t = existing.curve.evaluate(progress);
            let current_interposed_val = existing.start_value.lerp(&existing.end_value, eased_t);

            // 既存状態を上書きしてリセット
            existing.start_time = None;
            existing.start_value = current_interposed_val;
            existing.end_value = end_value;
            existing.duration = t.duration;
            existing.curve = t.curve;

            return true; // 割り込み完了につき早期リターン
        }

        // 新規トランジション登録（割り込みが無かった場合のみここに到達）
        active_list.push(ActiveTransition {
            property_list,
            start_time: None,
            duration: t.duration,
            curve: t.curve,
            start_value, // 元の start_value
            end_value,
        });

        true
    }

    /// 現在ホバーされている要素から親ツリーを遡り、適用するべき物理的な `CursorIcon` を正確に解決します。
    #[track_caller]
    pub(crate) fn resolve_cursor(
        hovered_id: Entity,
        evt_interaction_states: &EventInteractionStates,
        topo_parents: &TopoParentsSecondary,
        rnd_visual: &RenderVisualSecondary,
        rnd_base_visual: &RenderBaseVisualSecondary,
    ) -> CursorIcon {
        // 現在プレス中の要素（pressed）があればそれを最優先で探索の基点にする
        let start_id = evt_interaction_states.pressed.unwrap_or(hovered_id);

        let mut curr = Some(start_id);
        let mut global_cursor = None;

        while let Some(id) = curr {
            let cursor_opt = rnd_visual
                .find(id)
                .and_then(|v| v.cursor)
                .or_else(|| rnd_base_visual.find(id).and_then(|v| v.cursor));

            if let Some(cursor) = cursor_opt {
                match cursor {
                    // Global バリアントを見つけた場合、より具体的な個別カーソルが見つかっていない場合のみ記録
                    CursorIcon::Global(global_icon) => {
                        if global_cursor.is_none() {
                            global_cursor = Some(global_icon);
                        }
                    }
                    // 通常の個別カーソルが見つかった場合はこれが最優先なので即時採用
                    // 親の Global の影響を遮断してDefault()に戻したい場合は、子要素側で Default() がヒットするため即時解決
                    normal_cursor => {
                        return normal_cursor;
                    }
                }
            }
            curr = *topo_parents.at(id);
        }

        // 個別指定がなく、親のいずれかに Global カーソルが定義されていた場合はそれを採用
        let Some(global) = global_cursor else {
            // 先祖に何の設定もない場合はデフォルトの矢印
            return CursorIcon::Default(None);
        };
        match global {
            GlobalCursorIcon::Default(opt) => CursorIcon::Default(opt),
            GlobalCursorIcon::Pointer(opt) => CursorIcon::Pointer(opt),
            GlobalCursorIcon::Text(opt) => CursorIcon::Text(opt),
            GlobalCursorIcon::Grab(opt) => CursorIcon::Grab(opt),
            GlobalCursorIcon::Grabbing(opt) => CursorIcon::Grabbing(opt),
            GlobalCursorIcon::NotAllowed(opt) => CursorIcon::NotAllowed(opt),
            GlobalCursorIcon::ResizeNs(opt) => CursorIcon::ResizeNs(opt),
            GlobalCursorIcon::ResizeEw(opt) => CursorIcon::ResizeEw(opt),
            GlobalCursorIcon::ResizeNesw(opt) => CursorIcon::ResizeNesw(opt),
            GlobalCursorIcon::ResizeNwse(opt) => CursorIcon::ResizeNwse(opt),
        }
    }

    /// 指定された要素の実効トランスフォームを親に遡りながら動的に解決
    #[track_caller]
    pub(crate) fn resolve_effective_transform(
        id: Entity,
        topo_parents: &TopoParentsSecondary,
        rnd_visual: &RenderVisualSecondary,
    ) -> [[f32; 4]; 4] {
        let mut curr = Some(id);
        let mut result = IDENTITY_MATRIX;

        while let Some(curr_id) = curr {
            let (self_transform, transform_inherit) = match rnd_visual.find(curr_id) {
                Some(v) => (
                    v.transform.unwrap_or(IDENTITY_MATRIX),
                    v.transform_inherit.unwrap_or(false),
                ),
                None => (IDENTITY_MATRIX, false),
            };

            // 子から親へ遡るため、親の行列を左から掛けていくことで、
            // Column-Major におけるカスケード順序（親の累積 * 自身）と数学的に一致
            result = OutputStore::mul_4x4(&self_transform, &result);

            // 継承設定があり親が存在する場合のみ上に遡る
            if transform_inherit {
                curr = *topo_parents.at(curr_id);
            } else {
                break;
            }
        }
        result
    }

    #[inline]
    pub(crate) fn get_transform_and_origin(
        visual: &VisualProperty,
        full_transform: [[f32; 4]; 4],
    ) -> ([[f32; 4]; 3], [f32; 2]) {
        let packed_transform = [
            full_transform[0], // X軸基底
            full_transform[1], // Y軸基底
            full_transform[3], // 平行移動部
        ];
        let origin = visual.transform_origin.map_or([0.5, 0.5], |p| [p.x, p.y]);
        (packed_transform, origin)
    }

    #[inline]
    pub(crate) fn get_outline_params(
        visual: &VisualProperty,
    ) -> (EdgeInsets, Color, EdgeInsets, [f32; 4]) {
        let o_width = visual.outline_width.unwrap_or_default();
        let o_color = visual.outline_color.unwrap_or_default();
        let o_lengths = visual.outline_lengths.unwrap_or(EdgeInsets::px_all(1.0));
        let o_offset = visual.outline_offset.unwrap_or(0.0);
        let o_styles = visual.outline_styles.unwrap_or([BorderStyle::default(); 4]);
        let o_aligns = visual
            .outline_alignments
            .unwrap_or([BorderAlignment::default(); 4]);

        let mut o_flags = 0u16;
        // 1つの辺あたり4ビットを割り当て各辺の位置（idx * 4）へ配置
        // ビットレイアウト
        //  15      12 11       8 7       4 3        0
        // +---------+---------+---------+---------+
        // |  Left   | Bottom  |  Right  |   Top   |  <-- 各4ビット (Edge)
        // +---------+---------+---------+---------+
        //   |_ Align (2bit)      |_ Align (2bit)
        //   |_ Style (2bit)      |_ Style (2bit)
        // う～ん、分からんｗ
        for (idx, (&style, &align)) in o_styles.iter().zip(o_aligns.iter()).enumerate() {
            // 将来列挙型が増えた際、隣のビットを汚染しないよう 2ビット（0b11）でマスク
            let style_bits = (style as u16) & 0b11; // 下位2ビット (0〜3)
            let align_bits = (align as u16) & 0b11; // 上位2ビット (0〜3)

            let edge_flags = style_bits | (align_bits << 2); // 4ビット分のデータ

            o_flags |= edge_flags << (idx * 4); // 対象の辺の位置（0, 4, 8, 12ビット目）
        }

        let outline_offset_and_flags = [o_offset, f32::from(o_flags), 0.0, 0.0];

        (o_width, o_color, o_lengths, outline_offset_and_flags)
    }

    /// 毎フレームの描画前に呼び出され、すべてのアクティブなキーフレームアニメーションを 1 Tick 進めます
    pub(crate) fn tick_animations(
        topo_active_masks: &mut TopoMasksSecondary,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
        topo_parents: &TopoParentsSecondary,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_basic: &mut LayoutBasicSecondary,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
        rnd_visual: &mut RenderVisualSecondary,
        rnd_active_animations: &mut RenderActiveAnimationsSparse,
        debug: &DebugStore,
    ) {
        let now = Instant::now();

        rnd_active_animations.retain(|id, animations| {
            animations.retain_mut(|anim| {
                let elapsed = now.duration_since(anim.start_time);
                let elapsed_secs = elapsed.as_secs_f32();
                let duration_secs = anim.duration.as_secs_f32();

                // 現在の周回回数
                let iterations = elapsed.as_millis() / anim.duration.as_millis();
                let current_iteration = u32::try_from(iterations).unwrap_or(u32::MAX);

                // ループ制限に達しているかチェック
                let is_finished = match anim.iteration_count {
                    PlaybackCount::Count(max_count) => current_iteration >= max_count,
                    PlaybackCount::Infinite => false,
                };

                if is_finished {
                    // ループ終了：目標の最終値で固定してアニメーションを破棄
                    RenderStore::apply_animation_value(
                        id,
                        anim.property,
                        &anim.end_value,
                        topo_active_masks,
                        topo_parents,
                        lay_dirty_entities,
                        lay_taffy_tree,
                        lay_basic,
                        lay_taffy_nodes,
                        rnd_visual,
                        debug,
                    );
                    return false;
                }

                // 現在のループ内での正規化進行度
                let local_time = elapsed_secs % duration_secs;
                let progress = if duration_secs > 0.0 {
                    (local_time / duration_secs).min(1.0)
                } else {
                    1.0
                };
                let eased_t = anim.curve.evaluate(progress);

                // 値の補間
                let current_val = anim.start_value.lerp(&anim.end_value, eased_t);

                // 補間された動的スタイル値を書き戻し
                RenderStore::apply_animation_value(
                    id,
                    anim.property,
                    &current_val,
                    topo_active_masks,
                    topo_parents,
                    lay_dirty_entities,
                    lay_taffy_tree,
                    lay_basic,
                    lay_taffy_nodes,
                    rnd_visual,
                    debug,
                );

                if anim.property == PropertyList::Transform {
                    *topo_is_sort_dirty = true.into();
                }

                RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);
                true // 継続して保持
            });

            // // アニメーションが空の要素はマップごと削除
            !animations.is_empty()
        });
    }

    /// 毎フレームの描画前に呼び出され、すべてのアクティブなトランジションを 1 Tick 進めます
    pub(crate) fn tick_transitions(
        topo_active_masks: &mut TopoMasksSecondary,
        topo_is_sort_dirty: &mut TopoIsSortDirty,
        topo_parents: &TopoParentsSecondary,
        lay_dirty_entities: &mut LayoutDirtyEntitiesVec,
        lay_taffy_tree: &mut LayoutTaffyTree,
        lay_basic: &mut LayoutBasicSecondary,
        lay_taffy_nodes: &LayoutTaffyNodesSecondary,
        rnd_dirty_entities: &mut RenderDirtyEntitiesVec,
        rnd_visual: &mut RenderVisualSecondary,
        rnd_active_transitions: &mut RenderActiveTransitionsSparse,
        rnd_last_tick_time: &mut RenderLastTickTime,
        debug: &DebugStore,
    ) {
        const FRAME_TIME_120FPS: Duration = Duration::from_nanos(8_333_333);
        let now = Instant::now();

        // (1.0 / 120.0 秒 = 約 8,333,333 ナノ秒)
        if let Some(last) = rnd_last_tick_time.0
            && now.duration_since(last) < FRAME_TIME_120FPS
        {
            return;
        }

        // 実行制限を通過したため、基準時刻を更新して処理を継続
        *rnd_last_tick_time = Some(now).into();
        rnd_active_transitions.retain(|id, transitions| {
            transitions.retain_mut(|t_state| {
                // start_time が None なら、このフレームの時刻 now を格納しその値を取り出す。
                let start_time = *t_state.start_time.get_or_insert(now);
                let elapsed = now.duration_since(start_time);

                // 進行度 (0.0 ～ 1.0)
                let progress = (elapsed.as_secs_f32() / t_state.duration.as_secs_f32()).min(1.0);
                let eased_t = t_state.curve.evaluate(progress);

                // Lerpによる新しい値の決定
                let current_val = t_state.start_value.lerp(&t_state.end_value, eased_t);

                // 補間された値を書き戻す
                match current_val {
                    TransitionValue::Color(c) => {
                        if let Some(v) = rnd_visual.find_mut(id) {
                            if t_state.property_list == PropertyList::BackgroundColor {
                                v.bg_color = Some(c);
                            } else if t_state.property_list == PropertyList::BorderColor {
                                v.border_color = Some(c);
                            }
                        }
                        RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);
                    }
                    TransitionValue::Opacity(o) => {
                        if let Some(v) = rnd_visual.find_mut(id) {
                            v.opacity = Some(o);
                        }
                        RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);
                    }
                    TransitionValue::Transform(m) => {
                        if let Some(v) = rnd_visual.find_mut(id) {
                            v.transform = Some(m);
                        }
                        // トランスフォームが実際に動いているためソート（カリング判定）を汚染
                        *topo_is_sort_dirty = true.into();
                        RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);
                    }
                    TransitionValue::CornerRadius(cr) => {
                        if let Some(v) = rnd_visual.find_mut(id) {
                            v.corner_radius = Some(cr);
                        }
                        RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);
                    }
                    TransitionValue::Width(w) => {
                        let layout = lay_basic.at_mut(id);
                        layout.size.width = Val::Px(w); // ピクセル値で上書き
                        LayoutStore::mark_layout_dirty(
                            id,
                            topo_active_masks,
                            topo_parents,
                            lay_dirty_entities,
                            lay_taffy_tree,
                            lay_taffy_nodes,
                            debug,
                        );
                    }
                    // 縦幅（Height）の毎フレームアニメーション補間
                    TransitionValue::Height(h) => {
                        let layout = lay_basic.at_mut(id);
                        layout.size.height = Val::Px(h);
                        LayoutStore::mark_layout_dirty(
                            id,
                            topo_active_masks,
                            topo_parents,
                            lay_dirty_entities,
                            lay_taffy_tree,
                            lay_taffy_nodes,
                            debug,
                        );
                    }
                    // 影（BoxShadow）の毎フレームの書き戻し処理
                    TransitionValue::BoxShadow(shadow) => {
                        if let Some(v) = rnd_visual.find_mut(id) {
                            v.shadow_params = Some(shadow);
                            v.shadow_color = Some(shadow.color);
                        }
                        RenderStore::mark_render_dirty(id, topo_active_masks, rnd_dirty_entities);
                    }
                }

                // アニメーション完了判定 (1.0未満なら継続=true, 1.0に達したら削除=false)
                progress < 1.0
            });

            // トランジションが空になった要素はマップごと削除
            !transitions.is_empty()
        });
    }

    #[inline]
    #[must_use]
    pub fn active_animations(&self) -> &RenderActiveAnimationsSparse {
        &self.rnd_active_animations
    }
    #[inline]
    #[must_use]
    pub fn active_transitions(&self) -> &RenderActiveTransitionsSparse {
        &self.rnd_active_transitions
    }
    #[inline]
    #[must_use]
    pub fn active_external_visual(&self) -> &FxHashSet<Entity> {
        &self.rnd_active_external_visual
    }
    #[inline]
    #[must_use]
    pub fn base_visual(&self) -> &RenderBaseVisualSecondary {
        &self.rnd_base_visual
    }
    #[inline]
    #[must_use]
    pub fn dirty_entities(&self) -> &RenderDirtyEntitiesVec {
        &self.rnd_dirty_entities
    }
    #[inline]
    #[must_use]
    pub fn interaction(&self) -> &RenderInteractionSecondary {
        &self.rnd_interaction
    }
    #[inline]
    #[must_use]
    pub fn last_tick_time(&self) -> Option<Instant> {
        self.rnd_last_tick_time.0
    }
    #[inline]
    #[must_use]
    pub fn visual(&self) -> &RenderVisualSecondary {
        &self.rnd_visual
    }

    #[inline]
    pub fn active_animations_mut(&mut self) -> &mut RenderActiveAnimationsSparse {
        &mut self.rnd_active_animations
    }
    #[inline]
    pub fn active_transitions_mut(&mut self) -> &mut RenderActiveTransitionsSparse {
        &mut self.rnd_active_transitions
    }
    #[inline]
    pub fn active_external_visual_mut(&mut self) -> &mut FxHashSet<Entity> {
        &mut self.rnd_active_external_visual
    }
    #[inline]
    pub fn base_visual_mut(&mut self) -> &mut RenderBaseVisualSecondary {
        &mut self.rnd_base_visual
    }
    #[inline]
    pub fn dirty_entities_mut(&mut self) -> &mut RenderDirtyEntitiesVec {
        &mut self.rnd_dirty_entities
    }
    #[inline]
    pub fn interaction_mut(&mut self) -> &mut RenderInteractionSecondary {
        &mut self.rnd_interaction
    }
    #[inline]
    pub fn last_tick_time_mut(&mut self) -> &mut Option<Instant> {
        &mut self.rnd_last_tick_time
    }
    #[inline]
    pub fn visual_mut(&mut self) -> &mut RenderVisualSecondary {
        &mut self.rnd_visual
    }
}

impl Context {
    #[inline]
    pub(crate) fn get_visual_property_mut(
        &mut self,
        id: Entity,
        target: ModTarget,
    ) -> &mut VisualProperty {
        RenderStore::get_visual_property_mut(
            id,
            target,
            &mut self.renders.rnd_base_visual,
            &mut self.renders.rnd_interaction,
        )
    }

    /// 状態の変更を検知し、アニメーション（トランジション）が必要な箇所を自動的に開始・制御します。
    #[inline]
    pub(crate) fn resolve_entity_style_state(&mut self, id: Entity, allow_transition: bool) {
        RenderStore::resolve_entity_style_state(
            id,
            allow_transition,
            self.window.win_last_size,
            &self.system.sys_text_buffers,
            &self.reactive.react_entity_effects,
            &self.contents.cont_input_contents,
            &mut self.topology.topo_active_masks,
            &mut self.topology.topo_is_sort_dirty,
            &self.topology.topo_entities,
            &self.topology.topo_parents,
            &self.topology.topo_children,
            &mut self.layouts.lay_dirty_entities,
            &mut self.layouts.lay_taffy_tree,
            &mut self.layouts.lay_basic,
            &self.layouts.lay_taffy_nodes,
            &self.layouts.lay_base_basic,
            &mut self.renders.rnd_dirty_entities,
            &mut self.renders.rnd_visual,
            &mut self.renders.rnd_active_transitions,
            &mut self.renders.rnd_active_animations,
            &self.renders.rnd_base_visual,
            &self.renders.rnd_interaction,
            &self.outputs.out_rects,
            &self.debug,
        );
    }
}

#[cfg(test)]
mod tests;
