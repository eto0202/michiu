use crate::{
    AtlasTypes, Color, CommonParameters, ContExternalMaskSparse, ContExternalTextureSparse,
    ContInputSparse, DebugStore, Entity, ExternalTextureAlphaMode, ExternalTextureCompositingMode,
    FlexLayout, GradientType, LayoutPoint, LayoutRect, LinearGradientInner, MichiuSoA,
    MichiuUiError, OptionTraceExt, Pipeline, QuadInstance, RenderBaseVisualSecondary, RenderData,
    RendererView, StrikethroughStyle, SysTextEngine, TextEditStore, TextLayoutSize, TextSpan,
    UnderlineStyle, VisualProperty,
};
use cosmic_text::Buffer;

impl Pipeline {
    /// パンチアウト用インスタンスを追加
    #[inline]
    pub(crate) fn push_punchout_instance(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
    ) {
        let punchout_instance = QuadInstance {
            rect: params.geom.rect,
            transform: params.transform,
            transform_origin: params.transform_origin,
            color: Color::WHITE,
            corner_radius: params.corner_radius,
            opacity_mode_sizing_border: [params.opacity, 0.0, 0.0, 0.0],
            ..Default::default()
        };

        render_data.push(id, punchout_instance);
    }

    /// 前面装飾用インスタンスを追加
    #[inline]
    pub(crate) fn push_front_instance(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
    ) {
        let front_instance = QuadInstance {
            rect: params.geom.rect,
            transform: params.transform,
            corner_radius: params.corner_radius,
            border_width: params.border_width,
            border_color: params.border_color,
            opacity_mode_sizing_border: [params.opacity, 0.0, 0.0, 0.0],
            transform_origin: params.transform_origin,
            border_lengths: params.border_lengths,
            outline_width: params.outline_width,
            outline_color: params.outline_color,
            outline_lengths: params.outline_lengths,
            outline_offset_and_flags: params.outline_offset_and_flags,
            ..Default::default()
        };

        render_data.push(id, front_instance);
    }

    /// 静止時用前面インスタンスを追加
    #[inline]
    pub(crate) fn push_static_front_instance(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
    ) {
        let border_instance = QuadInstance {
            rect: params.geom.rect,
            transform: params.transform,
            corner_radius: params.corner_radius,
            border_width: params.border_width,
            border_color: params.border_color,
            opacity_mode_sizing_border: [params.opacity, 0.0, 0.0, 0.0],
            transform_origin: params.transform_origin,
            shadow_color: Color::WHITE,
            border_lengths: params.border_lengths,
            outline_width: params.outline_width,
            outline_color: params.outline_color,
            outline_lengths: params.outline_lengths,
            outline_offset_and_flags: params.outline_offset_and_flags,
            ..Default::default()
        };
        render_data.push(id, border_instance);
    }

    /// 選択されているテキストの背景ハイライトを計算してインスタンスを追加
    #[inline]
    pub(crate) fn push_selection_highlight_instances(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
        align_offset: LayoutPoint,
        sel_rects: &Vec<LayoutRect>,
        visual: &VisualProperty,
    ) {
        let sel_bg = visual
            .select_bg_color
            .unwrap_or(Color::rgba_f32(0.0, 0.47, 0.84, 0.35));

        let rect = params.geom.rect;
        let border = params.geom.border;
        let padding = params.geom.padding;
        let scroll = params.geom.scroll;

        for metric_rect in sel_rects {
            let sel_rect = LayoutRect::new(
                rect.x + border.left + padding.left + align_offset.x + metric_rect.x - scroll.x,
                rect.y + border.top + padding.top + align_offset.y + metric_rect.y - scroll.y,
                metric_rect.width,
                metric_rect.height,
            );

            let sel_instance = QuadInstance {
                rect: sel_rect,
                transform: params.transform,
                color: sel_bg,
                opacity_mode_sizing_border: [params.opacity, -1.0, 0.0, 0.0],
                ..Default::default()
            };
            render_data.push(id, sel_instance);
        }
    }

    /// 一般要素の背景のインスタンスを追加
    #[inline]
    pub(crate) fn push_background_instance(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
        visual: &VisualProperty,
    ) {
        let bg_color = visual.bg_color.unwrap_or_default();
        let (gradient, bg_mode) = match visual.bg_gradient {
            Some(g) => match g.grad_type {
                GradientType::Linear => (g.inner, 1.0f32),
                GradientType::FourCorners => (g.inner, 5.0f32),
            },
            None => (LinearGradientInner::default(), 0.0f32),
        };

        let bg_instance = QuadInstance {
            rect: params.geom.rect,
            transform: params.transform,
            transform_origin: params.transform_origin,
            color: bg_color,
            corner_radius: params.corner_radius,
            border_width: params.border_width,
            border_color: params.border_color,
            border_lengths: params.border_lengths,
            opacity_mode_sizing_border: [params.opacity, bg_mode, params.box_sizing_val, 0.0],
            gradient,
            shadow_color: Color::WHITE,
            shadow_params: [0.0; 4],
            outline_width: params.outline_width,
            outline_color: params.outline_color,
            outline_lengths: params.outline_lengths,
            outline_offset_and_flags: params.outline_offset_and_flags,
            ..Default::default()
        };
        render_data.push(id, bg_instance);
    }

    #[inline]
    #[expect(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    pub(crate) fn push_external_mask_instance(
        id: Entity,
        view: &mut RendererView,
        params: &CommonParameters,
        visual: &VisualProperty,
        external_masks: &ContExternalMaskSparse,
        scale_factor: f32,
        debug: &DebugStore,
    ) {
        let Some(mask_entry) = external_masks.find(id) else {
            return;
        };

        let rect = params.geom.rect;
        let border = params.geom.border;
        let padding = params.geom.padding;
        let scroll = params.geom.scroll;

        let content_w =
            (rect.width - border.left - border.right - padding.left - padding.right).max(0.0);
        let content_h =
            (rect.height - border.top - border.bottom - padding.top - padding.bottom).max(0.0);

        let physical_w = (content_w * scale_factor).round() as u32;
        let physical_h = (content_h * scale_factor).round() as u32;

        if physical_w == 0 || physical_h == 0 {
            return;
        }

        // 実際にアイコンを描画する矩形
        let content_rect = LayoutRect {
            x: rect.x + border.left + padding.left - scroll.x,
            y: rect.y + border.top + padding.top - scroll.y,
            width: content_w,
            height: content_h,
        };

        let metadata = mask_entry.metadata();
        let key = (metadata.cache_key, physical_w, physical_h);

        let uv = if let Some(&cached_uv) = view.atlases.user_mask_cache.get(&key) {
            cached_uv
        } else {
            let image = mask_entry.resolve_mask(physical_w, physical_h);

            let (x, y) = view
                .atlases
                .user_atlas
                .allocate(image.width, image.height)
                .unwrap_or_trace(Some(id), debug, || MichiuUiError::GlyphAllocationFailed {
                    width: image.width,
                    height: image.height,
                    atlas_w: view.atlases.user_atlas.size,
                    atlas_h: view.atlases.user_atlas.size,
                });

            view.atlases.user_atlas.write_region(
                view.queue,
                x,
                y,
                image.width,
                image.height,
                &image.bytes,
            );

            let (min, max) = view
                .atlases
                .user_atlas
                .texel_to_uv(x, y, image.width, image.height);
            let uv = [min[0], min[1], max[0], max[1]];
            view.atlases.user_mask_cache.insert(key, uv);
            uv
        };

        let [u0, v0, u1, v1] = uv;
        let uv_min = [u0, v0];
        let uv_max = [u1, v1];

        let icon_color = visual.text_color.unwrap_or(Color::WHITE);

        let mask_instance = QuadInstance {
            rect: content_rect,
            transform: params.transform,
            transform_origin: params.transform_origin,
            color: icon_color,
            opacity_mode_sizing_border: [params.opacity, 2.0, params.box_sizing_val, 0.0],
            is_color_atlas_pad: [2.0, 0.0],
            uv_min,
            uv_max,
            ..Default::default()
        };

        view.render_data.push(id, mask_instance);
    }

    /// テキスト用背面インスタンスを追加
    #[inline]
    pub(crate) fn push_text_background_instances(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
        buffer: &Buffer,
        spans: &[TextSpan],
        align_offset: LayoutPoint,
    ) {
        let rect = params.geom.rect;
        let border = params.geom.border;
        let padding = params.geom.padding;
        let scroll = params.geom.scroll;

        for span in spans {
            if let Some(bg_color) = span.bg_color {
                let rects = TextEditStore::calc_selection_rects(buffer, span.range.clone());

                for metric_rect in rects {
                    let sel_rect = LayoutRect::new(
                        rect.x + border.left + padding.left + align_offset.x + metric_rect.x
                            - scroll.x,
                        params.geom.rect.y
                            + border.top
                            + padding.top
                            + align_offset.y
                            + metric_rect.y
                            - scroll.y,
                        metric_rect.width,
                        metric_rect.height,
                    );

                    let sel_instance = QuadInstance {
                        rect: sel_rect,
                        transform: params.transform,
                        color: bg_color,
                        opacity_mode_sizing_border: [params.opacity, -1.0, 0.0, 0.0],
                        ..Default::default()
                    };
                    render_data.push(id, sel_instance);
                }
            }
        }
    }

    /// 文字ごとのインスタンスを追加
    #[inline]
    #[expect(clippy::cast_precision_loss)]
    pub(crate) fn push_text_metric_instances(
        id: Entity,
        view: &mut RendererView,
        params: &CommonParameters,
        buffer: &Buffer,
        resolved_color: Color,
        align_offset: LayoutPoint,
        win_scale_factor: f32,
        sys_text_engine: &mut SysTextEngine,
        debug: &DebugStore,
    ) {
        let rect = params.geom.rect;
        let border = params.geom.border;
        let padding = params.geom.padding;
        let scroll = params.geom.scroll;

        for run in buffer.layout_runs() {
            for glyph in run.glyphs {
                //  グリフ原点 ＝ テキストブロック位置 ＋ 行・文字位置を丸めたもの
                let base_phys_x = (rect.x + border.left + padding.left + align_offset.x - scroll.x)
                    * win_scale_factor;
                let base_phys_y = (rect.y + border.top + padding.top + align_offset.y + run.line_y
                    - scroll.y)
                    * win_scale_factor;
                let physical = glyph.physical((base_phys_x, base_phys_y), win_scale_factor);

                // アトラスにパッキングされた文字がUIの画面上で縦横何ピクセルの大きさで描画されるべきかを逆算
                // アトラス上の UV 座標を取得
                let (value, _cleared) = sys_text_engine.get_or_create_glyph_uv(
                    physical.cache_key,
                    view,
                    win_scale_factor,
                    debug,
                );

                // 最終的なポリゴンの左上 ＝ グリフ原点 ＋ 画像オフセット
                let char_phys_x = physical.x + value.offset_x;
                let char_phys_y = physical.y - value.offset_y; // Swash の top は上向き正のため減算

                // 論理座標に戻す
                let char_x = char_phys_x as f32 / win_scale_factor;
                let char_y = char_phys_y as f32 / win_scale_factor;

                // 文字の矩形
                let char_rect = LayoutRect::new(char_x, char_y, value.width, value.height);

                // スパンごとに指定されたカラー、指定がなければベースの文字色を採用
                let char_color = glyph.color_opt.map_or(resolved_color, |c| Color {
                    r: f32::from(c.r()) / 255.0,
                    g: f32::from(c.g()) / 255.0,
                    b: f32::from(c.b()) / 255.0,
                    a: f32::from(c.a()) / 255.0,
                });

                let atlas_mode = if value.atlas_types == AtlasTypes::Color {
                    0.0
                } else {
                    1.0
                };

                let glyph_instance = QuadInstance {
                    rect: char_rect,
                    transform: params.transform,
                    transform_origin: params.transform_origin,
                    color: char_color,
                    opacity_mode_sizing_border: [params.opacity, 2.0, params.box_sizing_val, 0.0],
                    is_color_atlas_pad: [atlas_mode, 0.0],
                    uv_min: value.uv_min,
                    uv_max: value.uv_max,
                    ..Default::default()
                };

                view.render_data.push(id, glyph_instance);
            }
        }
    }

    /// テキスト用前面インスタンスを追加
    pub(crate) fn push_text_front_instances(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
        spans: &[TextSpan],
        buffer: &Buffer,
        align_offset: LayoutPoint,
        resolved_color: Color,
    ) {
        let rect = params.geom.rect;
        let border = params.geom.border;
        let padding = params.geom.padding;
        let scroll = params.geom.scroll;

        for span in spans {
            let has_ul = span.underline.is_some();
            let has_st = span.strikethrough.is_some();
            if !has_ul && !has_st {
                continue;
            }

            let rects = TextEditStore::calc_selection_rects(buffer, span.range.clone());

            for metric_rect in rects {
                let start_x =
                    rect.x + border.left + padding.left + align_offset.x + metric_rect.x - scroll.x;
                let end_x = start_x + metric_rect.width;
                let base_y =
                    rect.y + border.top + padding.top + align_offset.y + metric_rect.y - scroll.y;

                // 打消し線（中線）
                if let Some(st_style) = span.strikethrough {
                    let st_color = span
                        .strikethrough_color
                        .or(span.color)
                        .unwrap_or(resolved_color);
                    let thickness = match st_style {
                        StrikethroughStyle::Solid => 1.0,
                        StrikethroughStyle::Thick => 2.5,
                    };
                    let st_rect = LayoutRect::new(
                        start_x,
                        (base_y + metric_rect.height * 0.5 - thickness * 0.5).round(),
                        metric_rect.width,
                        thickness,
                    );

                    let st_instance = QuadInstance {
                        rect: st_rect,
                        transform: params.transform,
                        color: st_color,
                        opacity_mode_sizing_border: [params.opacity, -1.0, 0.0, 0.0],
                        ..Default::default()
                    };
                    render_data.push(id, st_instance);
                }

                // 下線
                if let Some(ul_style) = span.underline {
                    let ul_color = span
                        .underline_color
                        .or(span.color)
                        .unwrap_or(resolved_color);
                    let thickness = match ul_style {
                        UnderlineStyle::Thick => 2.5,
                        UnderlineStyle::Solid | UnderlineStyle::Wave | UnderlineStyle::Double => {
                            1.0
                        }
                    };
                    let ul_y = (base_y + metric_rect.height - thickness - 1.0).round();

                    if ul_style == UnderlineStyle::Wave {
                        let wave_amplitude = 0.5;
                        let wave_step: f32 = 2.0;
                        let mut temp_x = start_x;
                        let mut y_up = false;

                        while temp_x < end_x {
                            let seg_w = wave_step.min(end_x - temp_x);
                            let seg_y = if y_up {
                                ul_y - wave_amplitude
                            } else {
                                ul_y + wave_amplitude
                            };

                            let wave_instance = QuadInstance {
                                rect: LayoutRect::new(temp_x, seg_y, seg_w, 1.0),
                                transform: params.transform,
                                color: ul_color,
                                opacity_mode_sizing_border: [params.opacity, -1.0, 0.0, 0.0],
                                ..Default::default()
                            };
                            render_data.push(id, wave_instance);

                            temp_x += wave_step;
                            y_up = !y_up;
                        }
                    } else {
                        let ul_rect = LayoutRect::new(start_x, ul_y, metric_rect.width, thickness);

                        let ul_instance = QuadInstance {
                            rect: ul_rect,
                            transform: params.transform,
                            color: ul_color,
                            opacity_mode_sizing_border: [params.opacity, -1.0, 0.0, 0.0],
                            ..Default::default()
                        };
                        render_data.push(id, ul_instance);
                    }
                }
            }
        }
    }

    /// キャレット用インスタンスを追加
    #[inline]
    pub(crate) fn push_caret_instance(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
        flex: &FlexLayout,
        visual: &VisualProperty,
        win_scale_factor: f32,
        cont_input_contents: &ContInputSparse,
        rnd_base_visual: &RenderBaseVisualSecondary,
    ) {
        // キャレットがあるなら入力コンポーネントもあるはず
        let contents = cont_input_contents.at(id);

        if !contents.caret_blink_state().is_visible() {
            return;
        }

        let text_size = if let Some(layout_rect) = contents.last_layout {
            TextLayoutSize::new(
                layout_rect.width,
                layout_rect.height,
                Some(contents.is_multiline),
            )
        } else {
            TextLayoutSize::DEFAULT
        };

        let align_offset =
            params
                .geom
                .calc_align_offset(text_size, flex.text_align, flex.align_items);

        let caret_rect = TextEditStore::calculate_caret_rect(
            &params.geom,
            contents,
            win_scale_factor,
            align_offset,
        );

        let c_color = contents
            .caret_color
            .or(rnd_base_visual.find(id).and_then(|v| v.text_color))
            .or(visual.text_color)
            .unwrap_or(Color::WHITE);

        let caret_instance = QuadInstance {
            rect: caret_rect,
            transform: params.transform,
            color: c_color,
            opacity_mode_sizing_border: [params.opacity, -1.0, 0.0, 0.0],
            ..Default::default()
        };

        render_data.push(id, caret_instance);
    }

    /// ボーダーのみ描画が必要な要素のためのフォールバック用インスタンスを追加
    #[inline]
    pub(crate) fn push_fallback_border_instance(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
    ) {
        let instance = QuadInstance {
            rect: params.geom.rect,
            transform: params.transform,
            transform_origin: params.transform_origin,
            color: Color::default(),
            corner_radius: params.corner_radius,
            border_width: params.border_width,
            border_color: params.border_color,
            border_lengths: params.border_lengths,
            opacity_mode_sizing_border: [params.opacity, 0.0, params.box_sizing_val, 0.0],
            outline_width: params.outline_width,
            outline_color: params.outline_color,
            outline_lengths: params.outline_lengths,
            outline_offset_and_flags: params.outline_offset_and_flags,
            ..Default::default()
        };

        render_data.push(id, instance);
    }

    /// 外部テクスチャ用インスタンスを追加
    #[track_caller]
    #[inline]
    pub(crate) fn push_external_texture_instance(
        id: Entity,
        render_data: &mut RenderData,
        params: &CommonParameters,
        cont_external_textures: &ContExternalTextureSparse,
    ) {
        let provider = cont_external_textures.at(id);
        let meta = provider.metadata();

        let alpha_val = match meta.alpha_mode {
            ExternalTextureAlphaMode::Straight => 0.0f32,
            ExternalTextureAlphaMode::Premultiplied => 1.0f32,
        };
        let y_flip_val = if meta.y_flip { -1.0f32 } else { 1.0f32 };
        let srgb_val = if meta.is_srgb { 1.0f32 } else { 0.0f32 };

        let blend_gamma = match meta.compositing_mode {
            ExternalTextureCompositingMode::LinearLight => 1.0,
            ExternalTextureCompositingMode::NonLinear(gamma) => gamma,
        };

        let ex_instance = QuadInstance {
            rect: params.geom.rect,
            transform: params.transform,
            corner_radius: params.corner_radius,
            opacity_mode_sizing_border: [params.opacity, 4.0, 0.0, 0.0], // 外部テクスチャ
            transform_origin: params.transform_origin,
            uv_min: [0.0, 0.0],
            uv_max: [1.0, 1.0],
            alpha_mode_y_flip_srgb_gamma: [alpha_val, y_flip_val, srgb_val, blend_gamma],
            ..Default::default()
        };

        render_data.push(id, ex_instance);
    }
}
