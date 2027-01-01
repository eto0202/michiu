use crate::{
    ByteIndex, ContInputs, ContTextSpans, ContTexts, DebugStore, Entity, FontStyle, LayoutPoint,
    LayoutRect, LayoutResolvedFlexes, MichiuSoA, RenderVisuals, ResolvedGeometry, SysTextBuffers,
    SysTextEngine, SystemStore, TextLayoutSize, WindowDefaultHimc, WindowScaleFactor,
};
use cosmic_text::Buffer;
use michiu_view::{ViewMut, ViewRef, view_fn};
use std::rc::Rc;
use windows::Win32::UI::Input::{
    Ime::{
        CANDIDATEFORM, CFS_EXCLUDE, CFS_POINT, COMPOSITIONFORM, CPS_COMPLETE, HIMC,
        ImmAssociateContext, ImmGetContext, ImmNotifyIME, ImmReleaseContext, ImmSetCandidateWindow,
        ImmSetCompositionWindow, NI_COMPOSITIONSTR,
    },
    KeyboardAndMouse::GetFocus,
};

impl SystemStore {
    /// テキスト変更やスタイル更新時にキャッシュを安全に破棄します。
    #[inline]
    pub(crate) fn clear_text_buffer_cache(e: Entity, v_ref: ViewRef<SysTextBuffers>) {
        v_ref.borrow_mut().remove(e);
    }

    /// キャッシュされたレイアウトがあればそれを返し、無ければ安全に生成して保持。
    #[inline]
    #[view_fn]
    pub(crate) fn get_or_create_text_buffer<F>(
        e: Entity,
        geom: &ResolvedGeometry,
        v_ref: ViewRef<(SysTextBuffers, RenderVisuals)>,
        create_buffer: F,
    ) -> Rc<Buffer>
    where
        F: FnOnce(Option<f32>) -> Buffer,
    {
        let auto_wrap = v_ref.render_visuals.auto_wrap(e);
        let max_width = geom.calc_max_width(auto_wrap);

        // キャッシュ存在時に現在の幅の制約と一致しているか検証
        if let Some(buffer) = v_ref.sys_text_buffers.borrow().find(e).cloned() {
            let cached_size = buffer.size().0; // Option<f32>

            let is_width_matched = match (cached_size, max_width) {
                // 両方とも制限幅がある場合：差が 0.1 未満なら一致
                (Some(cached), Some(current)) => (cached - current).abs() < 1e-1,
                // 両方とも制限なし（折り返しなし）の場合：一致
                (None, None) => true,
                // 片方だけ制限がある場合：不一致
                _ => false,
            };

            if is_width_matched {
                return buffer;
            }
        }

        SystemStore::clear_text_buffer_cache(e, v_ref.narrow());

        let buffer = Rc::new(create_buffer(max_width));
        v_ref
            .sys_text_buffers
            .borrow_mut()
            .insert(e, buffer.clone());
        buffer
    }

    #[view_fn]
    pub(crate) fn create_buffer(
        e: Entity,
        max_width: Option<f32>,
        v_mut: ViewMut<SysTextEngine>,
        v_ref: ViewRef<(
            ContTexts,
            ContTextSpans,
            LayoutResolvedFlexes,
            RenderVisuals,
            DebugStore,
        )>,
    ) -> Buffer {
        let text = v_ref.cont_texts.at(e);
        let font = v_ref.render_visuals.font(e);
        let auto_wrap = v_ref.render_visuals.auto_wrap(e);
        let spans = v_ref.cont_text_spans.span(e);
        let text_align = v_ref.layout_resolved_flexes.text_algin(e);
        let font_size = font.size.unwrap_or_default();
        let line_height = font.line_height();

        let metrics = cosmic_text::Metrics::new(font_size, line_height);
        let mut buffer = Buffer::new(&mut v_mut.font_system, metrics);
        let mut default_attrs = cosmic_text::Attrs::new();

        if let Some(ref family) = font.family {
            default_attrs = default_attrs.family(family.as_family());
        }
        if let Some(weight) = font.weight {
            default_attrs = default_attrs.weight(weight.as_weight());
        }
        if let Some(style) = font.style {
            default_attrs = default_attrs.style(match style {
                FontStyle::Italic => cosmic_text::Style::Italic,
                FontStyle::Oblique => cosmic_text::Style::Oblique,
                FontStyle::Normal => cosmic_text::Style::Normal,
            });
        }
        if let Some(spacing) = font.spacing {
            default_attrs = default_attrs.letter_spacing(spacing.0);
        }

        let align = SysTextEngine::map_to_align(text_align);

        buffer.set_size(max_width, None);
        if auto_wrap && max_width.is_some() {
            buffer.set_wrap(cosmic_text::Wrap::WordOrGlyph);
        } else {
            buffer.set_wrap(cosmic_text::Wrap::None);
        }

        if spans.is_empty() {
            buffer.set_text(text, &default_attrs, cosmic_text::Shaping::Advanced, align);
        } else {
            let text_len = text.byte_len();
            let mut boundaries = vec![ByteIndex(0), text_len];
            for span in spans {
                if span.range.start < text_len && text.is_char_boundary(span.range.start.0) {
                    boundaries.push(span.range.start);
                }
                if span.range.end < text_len && text.is_char_boundary(span.range.end.0) {
                    boundaries.push(span.range.end);
                }
            }
            boundaries.sort_unstable();
            boundaries.dedup();

            let mut rich_spans = Vec::with_capacity(boundaries.len().saturating_sub(1));

            for window in boundaries.windows(2) {
                let start = window[0];
                let end = window[1];
                let slice_str = text.slice(start..end);

                let mut attrs = default_attrs.clone();

                for span in spans {
                    if span.range.start <= start && span.range.end >= end {
                        if let Some(size) = span.font_size {
                            let line_height =
                                span.line_height.unwrap_or_default().clac_height(font_size);
                            attrs = attrs.metrics(cosmic_text::Metrics::new(size, line_height));
                        }
                        if let Some(color) = span.color {
                            #[expect(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
                            let f32_to_u8 = |c: f32| (c * 255.0).clamp(0.0, 255.0).round() as u8;

                            attrs = attrs.color(cosmic_text::Color::rgba(
                                f32_to_u8(color.r),
                                f32_to_u8(color.g),
                                f32_to_u8(color.b),
                                f32_to_u8(color.a),
                            ));
                        }
                        if let Some(ref family) = span.font_family {
                            attrs = attrs.family(cosmic_text::Family::Name(family));
                        }
                        if let Some(weight) = span.font_weight {
                            attrs = attrs.weight(cosmic_text::Weight(weight));
                        }
                        if let Some(style) = span.font_style {
                            attrs = attrs.style(match style {
                                FontStyle::Italic => cosmic_text::Style::Italic,
                                FontStyle::Oblique => cosmic_text::Style::Oblique,
                                FontStyle::Normal => cosmic_text::Style::Normal,
                            });
                        }
                    }
                }
                rich_spans.push((slice_str, attrs));
            }

            buffer.set_rich_text(
                rich_spans,
                &default_attrs,
                cosmic_text::Shaping::Advanced,
                align,
            );
        }

        buffer.shape_until_scroll(&mut v_mut.font_system, false);
        buffer
    }

    #[expect(clippy::cast_possible_truncation)]
    #[inline]
    pub(crate) fn sync_imm_window_position(
        geom: &ResolvedGeometry,
        caret: LayoutRect,
        caret_offset: f32,
        scroll: LayoutPoint,
        v_ref: ViewRef<WindowScaleFactor>,
    ) {
        let hwnd = unsafe { GetFocus() };
        if hwnd.is_invalid() {
            return;
        }

        let himc = unsafe { ImmGetContext(hwnd) };
        if himc.is_invalid() {
            return;
        }

        let rect = geom.rect;
        let border = geom.border;
        let padding = geom.padding;
        let scale = v_ref.0;

        // スクロールオフセット（scroll.x / scroll.y）を正確に引いた実座標で同期
        let caret_phys_x =
            (((rect.x + border.left + padding.left + caret.x) - scroll.x) * scale).round() as i32;
        let caret_phys_y =
            (((rect.y + border.top + padding.top + caret.y + caret_offset) - scroll.y) * scale)
                .round() as i32;
        let caret_phys_h = (caret.height * scale).round() as i32;

        // コンポジションウィンドウ位置の指定 (CFS_POINT)
        let comp_form = COMPOSITIONFORM {
            dwStyle: CFS_POINT,
            ptCurrentPos: windows::Win32::Foundation::POINT {
                x: caret_phys_x,
                y: caret_phys_y,
            },
            rcArea: windows::Win32::Foundation::RECT::default(),
        };
        let _ = unsafe { ImmSetCompositionWindow(himc, &raw const comp_form) };

        // 候補ウィンドウ位置の指定 (CFS_EXCLUDE)
        let candidate_form = CANDIDATEFORM {
            dwIndex: 0,
            dwStyle: CFS_EXCLUDE,
            ptCurrentPos: windows::Win32::Foundation::POINT {
                x: caret_phys_x,
                y: caret_phys_y,
            },
            rcArea: windows::Win32::Foundation::RECT {
                left: caret_phys_x,
                top: caret_phys_y,
                right: caret_phys_x + 1,
                bottom: caret_phys_y + caret_phys_h,
            },
        };
        let _ = unsafe { ImmSetCandidateWindow(himc, &raw const candidate_form) };
        let _ = unsafe { ImmReleaseContext(hwnd, himc) };
    }

    #[inline]
    pub(crate) fn force_complete_ime_composition() {
        let hwnd = unsafe { GetFocus() };
        if hwnd.is_invalid() {
            return;
        }

        let himc = unsafe { ImmGetContext(hwnd) };
        if himc.is_invalid() {
            return;
        }

        let _ = unsafe { ImmNotifyIME(himc, NI_COMPOSITIONSTR, CPS_COMPLETE, 0) };
        let _ = unsafe { ImmReleaseContext(hwnd, himc) };
    }

    #[inline]
    pub(crate) fn unassociate_ime(
        e: Entity,
        mut v_mut: ViewMut<WindowDefaultHimc>,
        v_ref: ViewRef<ContInputs>,
    ) {
        let hwnd = unsafe { GetFocus() };
        if hwnd.is_invalid() {
            return;
        }

        // IMEが有効な場合、コンテキストを元に戻して早期リターン
        if v_ref.at(e).is_ime {
            if let Some(win_default_himc) = v_mut.0 {
                let _ = unsafe { ImmAssociateContext(hwnd, win_default_himc) };
            }
            return;
        }

        // IMEが無効な場合、コンテキストを無効（default）に関連付けし直す
        let old_himc = unsafe { ImmAssociateContext(hwnd, HIMC::default()) };

        // 取得した古いコンテキストが無効、またはすでにデフォルト値が保存済みの場合は早期リターン
        if old_himc.is_invalid() || v_mut.is_some() {
            return;
        }

        // デフォルト値が未保存の場合のみ、ここで新しく保存
        *v_mut = Some(old_himc).into();
    }

    #[inline]
    pub(crate) fn reset_ime_default_state(v_ref: ViewRef<WindowDefaultHimc>) {
        let hwnd = unsafe { GetFocus() };
        if hwnd.is_invalid() {
            return;
        }
        let Some(himc) = v_ref.0 else {
            return;
        };
        let _ = unsafe { ImmAssociateContext(hwnd, himc) };
    }

    #[inline]
    pub(crate) fn measure_text(
        e: Entity,
        max_width: Option<f32>,
        v_mut: ViewMut<SysTextEngine>,
        v_ref: ViewRef<(
            ContTexts,
            ContTextSpans,
            LayoutResolvedFlexes,
            RenderVisuals,
            DebugStore,
        )>,
    ) -> TextLayoutSize {
        let (texts, _, _, _, _) = v_ref.unpack();
        if texts.at(e).is_empty() {
            return TextLayoutSize::DEFAULT;
        }
        let buffer = SystemStore::create_buffer(e, max_width, v_mut, v_ref);
        SysTextEngine::get_layout_size(&buffer)
    }
}
