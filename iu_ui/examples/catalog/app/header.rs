use crate::app::{SearchText, theme::Theme};
use michiu::{accessibility::*, prelude::*, ui::accesskit};
use std::time::Duration;

pub fn header() -> Entity {
    h_flex(
        ii().w_full()
            .height(40.0)
            .shrink_0()
            .justify_center()
            .items_center()
            .bg_color(dynamic(|t: &Theme| t.header)),
    )
    .children([search_box(), toggle_btn(), window_controll()])
    .tag::<a11y::AHeader>()
}

fn search_box() -> Entity {
    let input_wrapper = h_flex(
        ii().justify_center()
            .items_center()
            .size((pct(35.0), 26.0))
            .max_size((600.0, 26.0))
            .bg_color(dynamic(|t: &Theme| t.surface))
            .r(3.0)
            .p_x(16.0)
            .focused_within(
                ii().outline_solid(2.0)
                    .outline_offset(2.0)
                    .outline_color(dynamic(|t: &Theme| t.focus_ring)),
            ),
    );

    let text_input = div_n()
        .input_d(|t: &Theme| {
            let writer = use_provided_setter::<SearchText>();
            let (input_text, set_input_text) =
                use_provided::<SearchText>().bi_map(writer, |t| t.0.clone(), SearchText);

            InputContents::new((input_text, set_input_text))
                .placeholder("Search for components...")
                .placeholder_color(t.text_muted)
                .caret_color(t.text)
                .caret_width(1.0)
        })
        .modify_d(|t: &Theme| {
            ii().grow()
                .h_auto()
                .bg_color(Color::TRANSPARENT)
                .font_size(t.font_size_base)
                .font_family(t.font_family.clone())
                .text_color(t.text)
                .select_text()
                .overflow_scroll()
                .cursor_text()
                .focusable_self_both()
        })
        .a11y_role(Role::SearchInput)
        .on_a11y_action(move |req| {
            if req.action == accesskit::Action::SetValue
                && let Some(data) = &req.data
                && let accesskit::ActionData::Value(v) = data
            {
                let set_input_text = use_provided_setter::<SearchText>();
                set_input_text.set(SearchText(v.to_string()));
            }
        });

    let suffix_entity = text("✕")
        .modify_d(move |t: &Theme| {
            let input_text = use_provided::<SearchText>().get();

            let has_text = !input_text.0.is_empty();
            let base_style = ii()
                .text_color(t.text_muted)
                .font_size(t.font_size_base)
                .pointer_events_auto()
                .hovered(ii().text_color(t.text));

            if has_text {
                base_style.opacity(1.0)
            } else {
                base_style.opacity(0.0).pointer_events_none()
            }
        })
        .on_click(move || {
            let set_input_text = use_provided_setter::<SearchText>();
            set_input_text.set(SearchText(String::new()));
        })
        .a11y_with(Node::new(Role::Button), |n| n.set_label("Clean Button"));

    input_wrapper.child(text_input).child(suffix_entity)
}

fn toggle_btn() -> Entity {
    let mode_change = || {
        let t = use_provided::<Theme>().get();
        let set_t = use_provided_setter::<Theme>();

        if t.is_dark {
            set_t.set(Theme::light());
        } else {
            set_t.set(Theme::dark());
        }
    };

    let btn_wrapper = h_flex(
        ii().r(3.0)
            .items_center()
            .size((50.0, 26.0))
            .bg_color(dynamic(|t: &Theme| t.surface))
            .absolute()
            .right(160.0)
            .focusable_self_both()
            .focused_visible(
                ii().outline_solid(2.0)
                    .outline_offset(2.0)
                    .outline_color(dynamic(|t: &Theme| t.focus_ring)),
            ),
    )
    .a11y_label(Role::Button, "Theme Toggle")
    .on_click(mode_change);

    let btn_inner = h_flex_d(|t: &Theme| {
        ii().r(3.0)
            .m_l(4.0)
            .height(20.0)
            .width(20.0)
            .bg_color(t.accent)
            .actived(ii().transform_translate(22.0, 0.0))
            .trans_transform(Duration::from_millis(150), AnimationCurve::EaseInOutQuad)
    })
    .active(dynamic(|t: &Theme| t.is_dark))
    .on_click(mode_change);

    btn_wrapper.child(btn_inner)
}

fn window_controll() -> Entity {
    let base_btn = |label: &'static str| {
        flex(ii().h_full().justify_center().items_center().w(47.0)).label(
            label,
            ii().font_size(14.0).text_color(dynamic(|t: &Theme| t.text)),
        )
    };

    let style = ii()
        .focusable_self_both()
        .focused_visible(
            ii().outline_solid(2.0)
                .outline_offset(-3.0)
                .outline_color(dynamic(|t: &Theme| t.focus_ring)),
        )
        .hovered(ii().bg_color(dynamic(|t: &Theme| t.background_hover)));

    h_flex(ii().absolute().right(0.0).h_full().w(141.0)).children([
        base_btn("－")
            .a11y_label(Role::Button, "Window Minimize Button")
            .modify(&style)
            .on_click_with(|cx| {
                let handle = cx.use_provided::<WindowHandle>().get();
                handle.set_minimize();
            }),
        // スナップレイアウトを有効化するため、最大化のみメッセージフィルターで処理
        // To enable snap layout, process only the “Maximize” message in the message filter
        base_btn("▢")
            .a11y_label(Role::Button, "Window Maximize Button")
            .modify(&style)
            .on_click_with(|cx| {
                let handle = cx.use_provided::<WindowHandle>().get();
                handle.set_maximize();
            }),
        base_btn("✕")
            .a11y_label(Role::Button, "Window Close Button")
            .modify(
                ii().hovered(ii().bg_color(rgb(232, 17, 35)))
                    .focusable_self_both()
                    .focused_visible(
                        ii().outline_solid(2.0)
                            .outline_offset(-3.0)
                            .outline_color(dynamic(|t: &Theme| t.focus_ring)),
                    ),
            )
            .on_click_with(|cx| {
                let handle = cx.use_provided::<WindowHandle>().get();
                handle.destroy();
            }),
    ])
}
