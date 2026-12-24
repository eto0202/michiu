use crate::{
    ByteIndex, CharIndex, Color, ComponentMask, ContInputs, ContTextSpans, ContTexts, Context,
    DEFAULT_FLEX, DebugStore, EditSelectedRects, EditSelectionStartIndices, EditTextSelections,
    Entity, EventInteractionStates, InputContents, InputOp, LayoutDirtyEntities, LayoutPoint,
    LayoutRect, LayoutResolvedBasics, LayoutResolvedFlexes, LayoutSize, LayoutTaffyNodes,
    LayoutTaffyTree, MichiuSoA, MichiuString, OutRects, RenderBaseVisuals, RenderDirtyEntities,
    RenderStore, RenderVisuals, ResolvedGeometry, ScrollOffsets, ScrollSizes, ScrollStore,
    ScrollbarStyles, SysTextBuffers, SysTextEngine, SystemStore, TextEditStore, TextLayoutSize,
    TopoMasks, TopoParents, TopologyStore, UserSelect, WindowLastSize, WindowScaleFactor,
};
use cosmic_text::Buffer;
use michiu_view::{ViewMut, ViewRef, prelude::ViewStoreExt, view_fn};
use std::{ops::Range, rc::Rc};

impl TextEditStore {
    #[inline]
    pub(crate) fn truncate_unconfirmed_text(
        text_val: &MichiuString,
        contents: &InputContents,
        max: CharIndex,
        filtered_comp_text: MichiuString,
    ) -> MichiuString {
        let range = &contents.selected_range;

        // 選択範囲削除後の文字数
        let selected_chars = text_val.slice(range.clone()).chars().count();
        let current_len_after_delete = text_val.char_count() - selected_chars;

        if current_len_after_delete >= max {
            // すでに確定文字数が制限に達している場合は空の MichiuString を返す
            MichiuString::default()
        } else {
            // 許容文字数
            let allowed_chars = max - current_len_after_delete;

            if filtered_comp_text.char_count().0 > allowed_chars {
                // 制限に収まるよう安全に文字数で切り詰め
                let truncated: String = filtered_comp_text.chars().take(allowed_chars).collect();
                MichiuString::from(truncated)
            } else {
                filtered_comp_text
            }
        }
    }

    #[inline]
    #[view_fn]
    pub(crate) fn clear_selection_highlight_rect(
        e: Entity,
        target: ViewMut<(
            TopoMasks,
            ContInputs,
            ContTextSpans,
            EditTextSelections,
            EditSelectedRects,
        )>,
    ) {
        target.edit_text_selections.remove(e);
        target.edit_selected_rects.remove(e);
        if let Some(contents) = target.cont_inputs.find_mut(e) {
            contents.selected_range = ByteIndex(0)..ByteIndex(0);
            // 進行中の IME コンポジションをリセットして波線を消去
            contents.ime_state = None;
            contents.marked_range = None;
        }
        target.cont_text_spans.remove(e);
        let mask = target.topo_masks.at_mut(e);
        mask.unset(ComponentMask::STYLE_TEXT_SPANS);
    }

    pub(crate) fn calculate_caret_rect(
        geom: &ResolvedGeometry,
        contents: &InputContents,
        scale: f32,
        align_offset: LayoutPoint,
    ) -> LayoutRect {
        let logical_x = geom.rect.x
            + geom.border.left
            + geom.padding.left
            + align_offset.x
            + contents.measured_caret.x
            - geom.scroll.x;
        let aligned_x = (logical_x * scale).round() / scale;

        let line_height = contents.caret_line_height;
        let caret_width = contents.caret_width.unwrap_or(contents.default_caret_width);
        let caret_height = contents.caret_height.unwrap_or(line_height);

        let vertical_center_offset = if contents.caret_height.is_some() {
            (line_height - caret_height) * 0.5
        } else {
            0.0
        };

        let logical_y = geom.rect.y
            + geom.border.top
            + geom.padding.top
            + align_offset.y
            + contents.measured_caret.y
            + contents.caret_offset
            - geom.scroll.y;

        let aligned_y = ((logical_y + vertical_center_offset) * scale).round() / scale;
        let aligned_width = (caret_width * scale).round().max(1.0) / scale;
        let aligned_height = (caret_height * scale).round().max(1.0) / scale;

        LayoutRect::new(aligned_x, aligned_y, aligned_width, aligned_height)
    }

    pub(crate) fn calc_selection_rects(
        buffer: &Buffer,
        range: Range<ByteIndex>,
    ) -> Vec<LayoutRect> {
        // 範囲が空（選択なし）の場合は即座に空Vecを返す
        if range.start == range.end {
            return Vec::new();
        }

        let (start_idx, end_idx) = if range.start <= range.end {
            (range.start, range.end)
        } else {
            (range.end, range.start)
        };

        let mut cursor_start = SysTextEngine::flat_idx_to_cursor(buffer, start_idx);
        let mut cursor_end = SysTextEngine::flat_idx_to_cursor(buffer, end_idx);

        if (cursor_start.line > cursor_end.line)
            || (cursor_start.line == cursor_end.line && cursor_start.index > cursor_end.index)
        {
            std::mem::swap(&mut cursor_start, &mut cursor_end);
        }

        let mut out_rects = Vec::new();
        for run in buffer.layout_runs() {
            let line_i = run.line_i;

            // 選択範囲より前の行、または後の行はスキップ
            if line_i < cursor_start.line || line_i > cursor_end.line {
                continue;
            }

            // この行（run）における選択の始点と終点
            let line_len = buffer.lines.get(line_i).map_or(0, |l| l.text().len());

            // 開始行なら cursor_start.index、それ以降の行なら行頭（0）
            let run_cursor_start = if line_i == cursor_start.line {
                cursor_start
            } else {
                cosmic_text::Cursor {
                    line: line_i,
                    index: 0,
                    affinity: cosmic_text::Affinity::Before,
                }
            };

            // 終了行なら cursor_end.index、それ以前の行なら行末（line_len）
            let run_cursor_end = if line_i == cursor_end.line {
                cursor_end
            } else {
                cosmic_text::Cursor {
                    line: line_i,
                    index: line_len,
                    affinity: cosmic_text::Affinity::Before,
                }
            };

            // highlight を計算
            for (x, w) in run.highlight(run_cursor_start, run_cursor_end) {
                out_rects.push(LayoutRect::new(x, run.line_top, w, run.line_height));
            }
        }

        out_rects
    }

    /// 現在の選択範囲に基づき描画用の物理選択矩形を計算してキャッシュを更新
    #[inline]
    pub(crate) fn update_selection_rects(
        id: Entity,
        buffer: &Rc<Buffer>,
        edit_selected_rects: &mut EditSelectedRects,
        edit_selections: &EditTextSelections,
        cont_input_contents: &ContInputs,
    ) {
        if let Some(range) = edit_selections.get(id).cloned()
            && range.start < range.end
        {
            // 生テキストの選択範囲を、表示テキスト（マスク文字）の選択範囲へ変換
            let display_range = if let Some(contents) = cont_input_contents.get(id) {
                let raw_text = contents.to_michiu();
                contents.raw_range_to_display_range(range, &raw_text)
            } else {
                range
            };

            let out_rects = TextEditStore::calc_selection_rects(buffer, display_range);
            edit_selected_rects.insert(id, out_rects);
            return;
        }
        // 範囲が 0、または選択なしの時は自動クリーンアップ
        edit_selected_rects.remove(id);
    }

    /// 現在フォーカスされている要素で範囲選択されている文字列を取得します。
    #[track_caller]
    pub(crate) fn get_selected_text(
        evt_interaction_states: &EventInteractionStates,
        cont_text_contents: &ContTexts,
        rnd_visual: &RenderVisuals,
        edit_selections: &EditTextSelections,
    ) -> Option<MichiuString> {
        // フォーカスされている要素を最優先とし、
        // 無い場合は現在有効な空ではない選択範囲を持つ最初の要素を逆引き
        let target_id = evt_interaction_states.focused.or_else(|| {
            edit_selections
                .iter()
                .find(|(_, range)| range.start < range.end)
                .map(|(id, _)| id)
        })?;

        let user_select = rnd_visual.user_select(target_id);

        if user_select == UserSelect::Text {
            // テキストを選択してるなら Some のはず
            let range = edit_selections.at(target_id);
            if range.start < range.end {
                let text = cont_text_contents.at(target_id);
                let byte_range = range.clone();
                return Some(text.slice(byte_range).to_string().into());
            }
        }
        None
    }

    #[track_caller]
    #[view_fn]
    pub(crate) fn handle_user_select_text(
        e: Entity,
        pointer_pos: LayoutPoint,
        has_shift: bool,
        target: ViewMut<(
            SysTextEngine,
            TopoMasks,
            RenderDirtyEntities,
            EditTextSelections,
            EditSelectionStartIndices,
            EditSelectedRects,
        )>,
        deps: ViewRef<(
            SysTextBuffers,
            ContTexts,
            ContTextSpans,
            ContInputs,
            LayoutResolvedBasics,
            LayoutResolvedFlexes,
            RenderVisuals,
            OutRects,
            ScrollOffsets,
            DebugStore,
        )>,
    ) {
        let debug = deps.debug_store;
        let flex = deps.layout_resolved_flexes.find_or(e, &DEFAULT_FLEX, debug);
        let auto_wrap = deps.render_visuals.auto_wrap(e);

        let resolved_geom = ResolvedGeometry::resolved_new(e, deps.narrow());

        let content_width = resolved_geom.content_width();
        let max_width_opt = (auto_wrap && content_width > 0.0).then_some(content_width);

        let buffer =
            SystemStore::get_or_create_text_buffer(e, max_width_opt, deps.sys_text_buffers, || {
                let text = deps.cont_texts.at(e);
                let font = deps.render_visuals.font(e);
                let spans = deps.cont_text_spans.span(e);
                target.sys_text_engine.create_buffer(
                    text,
                    &font,
                    flex.text_align,
                    max_width_opt,
                    auto_wrap,
                    spans,
                )
            });

        let text_size = if let Some(c) = deps.cont_inputs.find(e) {
            let size = c
                .last_layout
                .map_or(LayoutSize::ZERO, |r| LayoutSize::new(r.width, r.height));
            TextLayoutSize::new(size.width, size.height, Some(c.is_multiline))
        } else {
            SysTextEngine::get_layout_size(&buffer).set_multiline(Some(false))
        };

        let local = resolved_geom.pressed_local_point(
            pointer_pos,
            flex.text_align,
            flex.align_items,
            text_size,
        );
        let (clicked_index, is_trailing) = SysTextEngine::hit_test_point(&buffer, local);

        let final_index = if is_trailing {
            clicked_index + 1
        } else {
            clicked_index
        };

        if has_shift {
            // 共通の Shift選択拡張
            let anchor = target
                .edit_selection_start_indices
                .get(e)
                .copied()
                .unwrap_or(final_index);
            if !target.edit_selection_start_indices.contains_key(e) {
                target.edit_selection_start_indices.insert(e, final_index);
            }
            let range = if anchor <= final_index {
                anchor..final_index
            } else {
                final_index..anchor
            };
            target.edit_text_selections.insert(e, range);
            TextEditStore::update_selection_rects(
                e,
                &buffer,
                target.edit_selected_rects,
                target.edit_text_selections,
                deps.cont_inputs,
            );
        } else {
            // 共通の通常クリックリセット
            target.edit_selection_start_indices.insert(e, final_index);
            target
                .edit_text_selections
                .insert(e, final_index..final_index);
            target.edit_selected_rects.remove(e);
        }

        RenderStore::mark_render_dirty(e, target.topo_masks, target.render_dirty_entities);
    }

    #[track_caller]
    #[view_fn]
    pub(crate) fn handle_text_selection_click(
        e: Entity,
        start_pos: ByteIndex,
        local: LayoutPoint,
        buffer: &Rc<Buffer>,
        target: ViewMut<(
            SysTextEngine,
            ContTexts,
            ContInputs,
            TopoMasks,
            LayoutDirtyEntities,
            LayoutTaffyTree,
            ScrollbarStyles,
            RenderDirtyEntities,
            RenderVisuals,
            ScrollOffsets,
            EditTextSelections,
            EditSelectedRects,
        )>,
        deps: ViewRef<(
            WindowScaleFactor,
            WindowLastSize,
            SysTextBuffers,
            ContTextSpans,
            TopoParents,
            LayoutTaffyNodes,
            LayoutResolvedBasics,
            LayoutResolvedFlexes,
            RenderBaseVisuals,
            OutRects,
            ScrollSizes,
            DebugStore,
        )>,
    ) {
        let (display_index, is_trailing) = SysTextEngine::hit_test_point(buffer, local);

        // 表示テキストの文字境界を進める
        let display_text = target.cont_texts.at(e);
        let final_display_index = if is_trailing {
            display_text.next_char_boundary(display_index)
        } else {
            display_index
        };

        // 生テキストのバイト位置に逆算
        let final_raw_index = if let Some(contents) = target.cont_inputs.get(e) {
            let raw_text = contents.to_michiu();
            contents.display_byte_to_raw_byte(final_display_index, &raw_text)
        } else {
            final_display_index
        };

        // 生テキスト基準で選択範囲を作成
        let (range, is_reversed) = if start_pos <= final_raw_index {
            (start_pos..final_raw_index, false)
        } else {
            (final_raw_index..start_pos, true)
        };

        target.edit_text_selections.insert(e, range.clone());

        TextEditStore::update_selection_rects(
            e,
            buffer,
            target.edit_selected_rects,
            target.edit_text_selections,
            target.cont_inputs,
        );

        if let Some(contents) = target.cont_inputs.find_mut(e) {
            contents.selection_reversed = is_reversed;
            contents.selected_range = range;

            TextEditStore::apply_input_update(
                e,
                InputOp::MousePress,
                target.narrow(),
                deps.narrow(),
            );
        } else {
            RenderStore::mark_render_dirty(e, target.topo_masks, target.render_dirty_entities);
        }
    }

    /// 指定されたテキスト要素の内容をすべて選択状態に
    #[track_caller]
    #[view_fn]
    pub(crate) fn handle_select_all(
        e: Entity,
        target: ViewMut<(
            SysTextEngine,
            ContTexts,
            ContInputs,
            TopoMasks,
            LayoutDirtyEntities,
            LayoutTaffyTree,
            ScrollbarStyles,
            RenderDirtyEntities,
            RenderVisuals,
            ScrollOffsets,
            EditTextSelections,
            EditSelectedRects,
        )>,
        deps: ViewRef<(
            WindowScaleFactor,
            WindowLastSize,
            SysTextBuffers,
            ContTextSpans,
            TopoParents,
            LayoutTaffyNodes,
            LayoutResolvedBasics,
            LayoutResolvedFlexes,
            RenderBaseVisuals,
            OutRects,
            ScrollSizes,
            DebugStore,
        )>,
    ) {
        let auto_wrap = target.render_visuals.auto_wrap(e);
        let sub_deps = target.as_view().with_ref(deps.as_view()).into_split_view();
        let resolved_geom = ResolvedGeometry::resolved_new(e, sub_deps);
        let max_width = resolved_geom.calc_max_width(auto_wrap);

        let buffer =
            SystemStore::get_or_create_text_buffer(e, max_width, deps.sys_text_buffers, || {
                let text = target.cont_texts.at(e);
                let font = target.render_visuals.font(e);
                let spans = deps.cont_text_spans.span(e);
                let flex = deps
                    .layout_resolved_flexes
                    .find_or(e, &DEFAULT_FLEX, deps.debug_store);

                target.sys_text_engine.create_buffer(
                    text,
                    &font,
                    flex.text_align,
                    max_width,
                    auto_wrap,
                    spans,
                )
            });

        // Input 要素の場合は生テキストの長さで全選択範囲を作る
        let input_full_range = if let Some(contents) = target.cont_inputs.find_mut(e) {
            let raw_text = contents.to_michiu();
            let full_range = ByteIndex(0)..raw_text.byte_len();

            contents.selected_range = full_range.clone();
            contents.selection_reversed = false;
            Some(full_range)
        } else {
            None
        };

        if let Some(full_range) = input_full_range {
            target.edit_text_selections.insert(e, full_range);

            TextEditStore::update_selection_rects(
                e,
                &buffer,
                target.edit_selected_rects,
                target.edit_text_selections,
                target.cont_inputs,
            );

            TextEditStore::apply_input_update(
                e,
                InputOp::SelectAll,
                target.narrow(),
                deps.narrow(),
            );
        } else {
            // 通常のテキスト要素
            let text_len = target.cont_texts.at(e).byte_len();
            target
                .edit_text_selections
                .insert(e, ByteIndex(0)..text_len);
            TextEditStore::update_selection_rects(
                e,
                &buffer,
                target.edit_selected_rects,
                target.edit_text_selections,
                target.cont_inputs,
            );
            RenderStore::mark_render_dirty(e, target.topo_masks, target.render_dirty_entities);
        }
    }

    #[track_caller]
    #[view_fn]
    pub(crate) fn apply_input_update(
        e: Entity,
        op: InputOp,
        target: ViewMut<(
            SysTextEngine,
            ContTexts,
            ContInputs,
            TopoMasks,
            LayoutDirtyEntities,
            LayoutTaffyTree,
            ScrollbarStyles,
            RenderDirtyEntities,
            RenderVisuals,
            ScrollOffsets,
            EditTextSelections,
            EditSelectedRects,
        )>,
        deps: ViewRef<(
            WindowScaleFactor,
            WindowLastSize,
            SysTextBuffers,
            ContTextSpans,
            TopoParents,
            LayoutTaffyNodes,
            LayoutResolvedBasics,
            LayoutResolvedFlexes,
            RenderBaseVisuals,
            OutRects,
            ScrollSizes,
            DebugStore,
        )>,
    ) {
        // 直前までハイライトが描画されていたか
        let has_before = target.edit_selected_rects.contains_key(e);
        // 現在（操作後）に範囲選択されているか
        let has_after = target
            .cont_inputs
            .get(e)
            .is_some_and(|c| c.selected_range.start != c.selected_range.end);

        // 選択範囲の描画を更新
        if has_before || has_after {
            let auto_wrap = target.render_visuals.auto_wrap(e);
            let sub_deps = target.as_view().with_ref(deps.as_view()).into_split_view();
            let resolved_geom = ResolvedGeometry::resolved_new(e, sub_deps);
            let max_width = resolved_geom.calc_max_width(auto_wrap);

            let buffer =
                SystemStore::get_or_create_text_buffer(e, max_width, deps.sys_text_buffers, || {
                    let text = target.cont_texts.at(e);
                    let font = target.render_visuals.font(e);
                    let spans = deps.cont_text_spans.span(e);
                    let flex =
                        deps.layout_resolved_flexes
                            .find_or(e, &DEFAULT_FLEX, deps.debug_store);
                    target.sys_text_engine.create_buffer(
                        text,
                        &font,
                        flex.text_align,
                        max_width,
                        auto_wrap,
                        spans,
                    )
                });
            TextEditStore::update_selection_rects(
                e,
                &buffer,
                target.edit_selected_rects,
                target.edit_text_selections,
                target.cont_inputs,
            );
        }

        if let Some(c) = target.cont_inputs.find_mut(e) {
            c.needs_scroll_to_caret = true;
        }

        match op {
            // コンテンツのサイズに変動がない（Taffyレイアウトの再計算が不要）操作
            InputOp::MousePress | InputOp::ArrowMove | InputOp::SelectAll => {
                TextEditStore::update_input_caret_position(e, target.narrow(), deps.narrow());
                RenderStore::mark_render_dirty(e, target.topo_masks, target.render_dirty_entities);
            }

            // Taffy計算前に表示用テキストの同期が必須
            // 未確定文字の伸縮時はシグナルが更新されないため ImeUpdated を含める
            InputOp::Init | InputOp::TextEffect | InputOp::ImeUpdated => {
                // IMEやタイピング中の古いキャッシュを破棄
                SystemStore::clear_text_buffer_cache(e, deps.narrow());
                TextEditStore::update_input_caret_position(e, target.narrow(), deps.narrow());
                TopologyStore::mark_dirty(
                    e,
                    target.topo_masks,
                    deps.topo_parents,
                    target.layout_dirty_entities,
                    target.layout_taffy_tree,
                    deps.layout_taffy_nodes,
                    target.render_dirty_entities,
                    deps.debug_store,
                );
            }

            // シグナルエフェクト側で update_input_caret_position が走るが、
            // 不具合によってエフェクト自体がスキップされることも考慮してフラグを立てる
            InputOp::CharTyped
            | InputOp::Backspace
            | InputOp::Delete
            | InputOp::Paste
            | InputOp::Cut
            | InputOp::Undo
            | InputOp::Redo => {
                // IMEやタイピング中の古いキャッシュを破棄
                SystemStore::clear_text_buffer_cache(e, deps.narrow());
                TopologyStore::mark_dirty(
                    e,
                    target.topo_masks,
                    deps.topo_parents,
                    target.layout_dirty_entities,
                    target.layout_taffy_tree,
                    deps.layout_taffy_nodes,
                    target.render_dirty_entities,
                    deps.debug_store,
                );
            }
        }
    }

    /// 現在のテキスト・IME状態・フォントサイズから、
    /// キャレットの物理座標や最終表示テキスト、レイアウト矩形を正確に再計算して `SoA` を更新。
    #[view_fn]
    pub(crate) fn update_input_caret_position(
        e: Entity,
        target: ViewMut<(
            SysTextEngine,
            ContTexts,
            ContInputs,
            TopoMasks,
            LayoutDirtyEntities,
            LayoutTaffyTree,
            ScrollbarStyles,
            RenderVisuals,
            ScrollOffsets,
            EditTextSelections,
        )>,
        deps: ViewRef<(
            WindowScaleFactor,
            WindowLastSize,
            SysTextBuffers,
            ContTextSpans,
            TopoParents,
            LayoutTaffyNodes,
            LayoutResolvedBasics,
            LayoutResolvedFlexes,
            RenderBaseVisuals,
            OutRects,
            ScrollSizes,
            DebugStore,
        )>,
    ) {
        let debug = deps.debug_store;

        let (sub_target, sub_deps) = target.as_view().with_ref(deps.as_view()).into_split_view();
        let ime_caret_info = TextEditStore::ime_caret_info(e, sub_target, sub_deps);

        let Some((caret, caret_offset, is_multiline)) = ime_caret_info else {
            return;
        };

        let flex = deps.layout_resolved_flexes.find_or(e, &DEFAULT_FLEX, debug);
        let geom = ResolvedGeometry::resolved_new(e, sub_deps.narrow());

        // キャレットがあるなら Some のはず
        let contents = target.cont_inputs.at_mut(e);

        let should_scroll = contents.needs_scroll_to_caret;

        let mut scroll_offset = target.scroll_offsets.find_or_default(e, debug);

        if should_scroll && geom.rect.width > 0.0 && geom.rect.height > 0.0 {
            let viewport = geom.viewport_size();

            let text_size = if let Some(layout_rect) = contents.last_layout {
                TextLayoutSize::new(layout_rect.width, layout_rect.height, None)
            } else {
                TextLayoutSize::DEFAULT
            };

            let align_offset = geom.calc_align_offset(text_size, flex.text_align, flex.align_items);
            let aligned_caret_x = caret.x + align_offset.x;
            let aligned_caret_y = caret.y + align_offset.y;

            // マージンを設定するとキー移動時にキャレット位置がずれるため削除
            // let margin_x = 0.0; // 左右端のあそび（マージン）

            // 横方向スクロール (X軸)
            if aligned_caret_x < scroll_offset.x {
                scroll_offset.x = aligned_caret_x.max(0.0);
            } else if aligned_caret_x + caret.width > scroll_offset.x + viewport.width {
                scroll_offset.x = (aligned_caret_x + caret.width - viewport.width).max(0.0);
            }
            // 縦方向スクロール (Y軸 - マルチラインのみ)
            if is_multiline {
                if aligned_caret_y < scroll_offset.y {
                    scroll_offset.y = aligned_caret_y.max(0.0);
                } else if aligned_caret_y + caret.height > scroll_offset.y + viewport.height {
                    scroll_offset.y = (aligned_caret_y + caret.height - viewport.height).max(0.0);
                }
            } else {
                scroll_offset.y = 0.0;
            }

            contents.needs_scroll_to_caret = false;

            ScrollStore::scroll_to(
                e,
                scroll_offset.x,
                scroll_offset.y,
                target.narrow(),
                deps.narrow(),
            );
        }

        // IMM32 による IME 変換候補ウィンドウの位置同期を自動実行
        SystemStore::sync_imm_window_position(
            &geom,
            *deps.window_scale_factor,
            caret,
            caret_offset,
            scroll_offset,
        );
    }

    #[inline]
    #[view_fn]
    pub(crate) fn ime_caret_info(
        e: Entity,
        target: ViewMut<(
            SysTextEngine,
            ContTexts,
            ContInputs,
            RenderVisuals,
            EditTextSelections,
        )>,
        deps: ViewRef<(
            SysTextBuffers,
            ContTextSpans,
            LayoutResolvedBasics,
            LayoutResolvedFlexes,
            RenderBaseVisuals,
            OutRects,
            ScrollOffsets,
            DebugStore,
        )>,
    ) -> Option<(LayoutRect, f32, bool)> {
        let contents = target.cont_inputs.find_mut(e)?;
        // 入力エンジン側の最新カーソル位置を描画SoA側に同期
        target
            .edit_text_selections
            .insert(e, contents.selected_range.clone());

        let text_val = contents.to_michiu();

        // IME未確定文字列が入力されている際、numeric_only が有効であれば数値を事前にフィルタリング
        // is_password が有効であればマスク処理を適用した中間文字列を生成
        let mut filtered_comp_text = if let Some(ref ime) = contents.ime_state
            && !ime.composition_text.is_empty()
        {
            if contents.numeric_only {
                let filtered: String = ime
                    .composition_text
                    .chars()
                    .filter(|&c| c.is_numeric() || c == '.' || c == '-')
                    .collect();
                MichiuString::from(filtered)
            } else {
                ime.composition_text.clone()
            }
        } else {
            MichiuString::default()
        };

        // 文字数制限（max_length）による未確定文字列の事前切り詰め
        if let Some(max) = contents.max_length
            && !filtered_comp_text.is_empty()
        {
            filtered_comp_text = TextEditStore::truncate_unconfirmed_text(
                &text_val,
                contents,
                max,
                filtered_comp_text,
            );
        }

        // 未確定テキストのマスク
        if !filtered_comp_text.is_empty() {
            filtered_comp_text = contents.mask_if_password(&filtered_comp_text);
        }

        // 確定済みテキストのマスク
        let text_val_for_display = contents.mask_if_password(&text_val);

        // 描画表示用テキストの生成
        // is_password が true の場合、未確定中であっても
        // すでに確定されている文字列部分が一時的に生テキストとして露出してしまわないよう
        // マスクを維持した一時文字列を生成してベースとして使用
        let display_text = if !filtered_comp_text.is_empty() {
            // 未確定文字がある場合：[マスク済み確定テキスト] + [マスク済み未確定文字]
            text_val_for_display.inserted(contents.selected_range.start, &filtered_comp_text)
        } else if text_val.is_empty() {
            // 文字列が完全に空の場合はプレースホルダー
            contents
                .placeholder
                .as_ref()
                .map_or_default(std::string::ToString::to_string)
                .into()
        } else {
            text_val_for_display.to_string().into()
        };

        target.cont_texts.insert(e, display_text.clone());

        let auto_wrap = target.render_visuals.auto_wrap(e);
        let geom = ResolvedGeometry::resolved_new(e, deps.narrow());
        let max_width = geom.calc_max_width(auto_wrap);

        let buffer =
            SystemStore::get_or_create_text_buffer(e, max_width, deps.sys_text_buffers, || {
                let text = target.cont_texts.at(e);
                let font = target.render_visuals.font(e);
                let spans = deps.cont_text_spans.span(e);
                let flex = deps
                    .layout_resolved_flexes
                    .find_or(e, &DEFAULT_FLEX, deps.debug_store);
                target.sys_text_engine.create_buffer(
                    text,
                    &font,
                    flex.text_align,
                    max_width,
                    auto_wrap,
                    spans,
                )
            });

        let text_size = SysTextEngine::get_layout_size(&buffer);
        contents.last_layout = Some(LayoutRect::new(0.0, 0.0, text_size.width, text_size.height));

        let composition_offset = if let Some(ref ime) = contents.ime_state
            && !ime.composition_text.is_empty()
        {
            // 組成文字全体の文字数をオフセットとして適用
            ime.composition_text.byte_len()
        } else {
            ByteIndex(0)
        };

        // ドラッグの方向を判定しマウス位置にキャレットを固定
        let current_caret_relative = if contents.selection_reversed {
            contents.selected_range.start // 逆方向（左ドラッグ）時は左端がマウス位置
        } else {
            contents.selected_range.end // 順方向（右ドラッグ）時は右端がマウス位置
        };

        // キャレット位（caret_index）の計算
        let caret_index = if contents.is_password {
            let mask = contents.mask_text.as_deref().unwrap_or("●");

            let base_chars = text_val.to_char_index(current_caret_relative);
            let comp_chars = contents
                .ime_state
                .as_ref()
                .map_or(CharIndex(0), |ime| ime.composition_text.char_count());

            let total_chars = base_chars.0 + comp_chars.0;
            ByteIndex(total_chars * mask.len())
        } else {
            current_caret_relative + composition_offset
        };

        // プレースホルダーに干渉されない純粋なキャレット位置を算出
        let (cx_offset, cy_offset, ch_height) =
            SysTextEngine::get_caret_position(&buffer, caret_index);

        contents.measured_caret = LayoutPoint::new(cx_offset, cy_offset);
        contents.caret_line_height = ch_height;

        // 行情報の計算
        let (curr_line, _tot_lines) = display_text.line_indices(caret_index);
        contents.current_line_index = curr_line;

        // 最終表示用テキストを Context 側に反映
        target.cont_texts.insert(e, display_text);

        let visual = target.render_visuals.find_mut(e)?;
        let is_ime_active = contents
            .ime_state
            .as_ref()
            .is_some_and(|ime| !ime.composition_text.is_empty());

        if text_val.is_empty() && !is_ime_active {
            // 確定文字列が空で、かつ未確定文字列も存在しない状態のみグレー表示
            visual.text_color = contents.placeholder_color;
        } else {
            let base_color = deps
                .render_base_visuals
                .get(e)
                .and_then(|v| v.text_color)
                .unwrap_or(Color::WHITE);
            visual.text_color = Some(base_color);
        }

        Some((
            LayoutRect {
                x: cx_offset,
                y: cy_offset,
                width: contents.caret_width.unwrap_or(contents.default_caret_width),
                height: ch_height,
            },
            contents.caret_offset,
            contents.is_multiline,
        ))
    }
}

impl Context {
    #[inline]
    pub(crate) fn apply_input_update(&mut self, e: Entity, op: InputOp) {
        let (target, deps) = self.borrow();
        TextEditStore::apply_input_update(e, op, target, deps);
    }
}
