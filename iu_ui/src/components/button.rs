use super::core::{ActiveTheme, MichiuTheme, MichiuWidget};
use michiu::{accessibility::*, prelude::*};
use std::{borrow::Cow, time::Duration};

/// Visual appearance variants for [`SimpleButton`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonVariant {
    /// Fully filled high-contrast background.
    #[default]
    Solid,
    /// Subtle tinted background with no border.
    Soft,
    /// Transparent background with a distinct colored border.
    Outline,
    /// Transparent background that reveals a subtle background only when hovered.
    Ghost,
}

/// Defines the semantic purpose and color palette applied to a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonIntent {
    /// Primary brand accent color.
    #[default]
    Primary,
    /// Neutral gray palette.
    Secondary,
    /// Critical danger palette (Red).
    Destructive,
    /// Positive success palette (Green).
    Success,
    /// Cautionary palette (Amber/Yellow).
    Warning,
}

/// Sizing options for [`SimpleButton`].
///
/// All sizes strictly satisfy the WCAG 2.5.8 minimum target size requirement (>= 24x24px).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonSize {
    /// Extra small size
    Xs,
    /// Small size.
    Sm,
    /// Standard size.
    #[default]
    Md,
    /// Large size.
    Lg,
}

/// Accessible button widget compliant with the WAI-ARIA Button Pattern and WCAG 2.2 AA.
///
/// # Scope
/// - **Stand-alone**: Can be used by copying only this file (or struct and its `impl` blocks),
///   provided `core.rs` (`MichiuWidget`, `MichiuTheme`, `Oklch`) is present in your project.
///
/// # Required Assets
/// - None
///
/// # Event Loop Requirements
/// - None (Self-contained within the widget tree).
///
/// # Feature Details
/// - **Keyboard**:
///   - `Tab` / `Shift + Tab`: Moves focus into and out of the button.
///   - `Space` / `Enter`: Activates the button.
/// - **Screen Reader**:
///   - Role: `Role::Button` (automatically inferred via `tag::<a11y::AButton>()`).
///   - Accessible Name: Inferred from `self.label()` or `self.a11y_name()`.
///   - Description: Inferred from `self.desc()`
/// - **Visual / WCAG**:
///   - **Target Size**: Minimum 24x24px across all variants (WCAG 2.5.8 Level AA compliant).
///   - **Focus Indicator**: 2px focus ring displayed only during keyboard navigation (`focused_visible`),
///     maintaining >= 3.0:1 contrast ratio against the background (WCAG 1.4.11, 2.4.7, 2.4.11).
///   - **Offset**: Automatically applies an external 2px offset for `Solid` buttons to guarantee
///     visual separation and contrast against surrounding containers.
/// - **Customization**:
///   - To attach event listeners (e.g., `.on_click(...)`) or override layout styles,
///     chain modifiers **directly after calling `.build()`**.
///   - Any modifiers appended after `build()` will take precedence over defaults.
///
/// # Example
///
/// ```rust,ignore
/// // 1. Basic button
/// let button = SimpleButton::new("Save").build();
///
/// // 2. Customizing variant, events, and styles (overwritten after build)
/// let delete_button = SimpleButton::new("Delete")
///     .outline()
///     .md()
///     .build()
///     .modify(ii().bg_color(Color::WHITE)) // Overwrites default border
///     .on_click(|| println!("Delete clicked!"));
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimpleButton {
    /// Accessible button label text.
    pub label: Option<String>,
    /// An explicit accessible name for assistive technologies like screen readers.
    ///
    /// By default, the visible `label` is used as the accessible name.
    /// Set this field when creating an icon-only button (where there is no visible text)
    /// or when you want to override the visible label with a more descriptive name.
    pub accessible_name: Option<String>,
    /// Visual style variant (Solid, Soft, Outline, Ghost).
    pub variant: ButtonVariant,
    /// Set the color palette to be applied to the button.
    pub intent: ButtonIntent,
    /// Button dimensions.
    pub size: ButtonSize,
    /// Whether the button is disable.
    pub disable: bool,
    /// Whether to round the corners (`Modifier::r_full`).
    pub rounded: bool,
    /// Optional child entity placed at the start side (left in LTR, right in RTL, e.g., an icon).
    pub start_child: Option<Entity>,
    /// Optional child entity placed at the end side (right in LTR, left in RTL, e.g., a dropdown arrow).
    pub end_child: Option<Entity>,
    /// Whether to use right-to-left (RTL) layout direction.
    pub rtl: bool,
    /// Whether to match the **text color** of child elements to their own background color.
    ///  (If `true`, the text color is matched to that of the label.)
    pub tint_child: bool,
    /// Supplementary information and detailed descriptions intended for assistive technologies such as screen readers.
    pub description: Option<Cow<'static, str>>,

    pub motion: bool,
}
impl Default for SimpleButton {
    fn default() -> Self {
        Self::empty()
    }
}

impl SimpleButton {
    /// Creates a new accessible button with the specified label.
    #[inline]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: Some(label.into()),
            ..Default::default()
        }
    }

    /// Creates a new accessible button.
    #[inline]
    pub fn empty() -> Self {
        Self {
            label: None,
            accessible_name: None,
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            disable: false,
            rounded: false,
            start_child: None,
            end_child: None,
            rtl: false,
            intent: ButtonIntent::default(),
            tint_child: true,
            description: None,
            motion: false,
        }
    }

    /// Set the label.
    #[inline]
    pub fn with_label(mut self, label: impl Into<String>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Set accessible name.
    ///
    /// Overwrite the displayed label with a more specific accessibility name.
    #[inline]
    pub fn a11y_name(mut self, name: impl Into<String>) -> Self {
        self.accessible_name = Some(name.into());
        self
    }

    /// Configure supplementary information and detailed descriptions to be provided to assistive technologies such as screen readers.
    #[inline]
    pub fn desc(mut self, desc: impl Into<Cow<'static, str>>) -> Self {
        self.description = Some(desc.into());
        self
    }

    /// Sets the visual style variant.
    #[inline]
    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }
    /// Set variant [`ButtonVariant::Solid`]
    #[inline]
    pub fn solid(self) -> Self {
        self.variant(ButtonVariant::Solid)
    }
    /// Set variant [`ButtonVariant::Soft`]
    #[inline]
    pub fn soft(self) -> Self {
        self.variant(ButtonVariant::Soft)
    }
    /// Set variant [`ButtonVariant::Outline`]
    #[inline]
    pub fn outline(self) -> Self {
        self.variant(ButtonVariant::Outline)
    }
    /// Set variant [`ButtonVariant::Ghost`]
    #[inline]
    pub fn ghost(self) -> Self {
        self.variant(ButtonVariant::Ghost)
    }

    /// Set the semantic purpose and color palette applied to a button.
    #[inline]
    pub fn intent(mut self, intent: ButtonIntent) -> Self {
        self.intent = intent;
        self
    }
    /// Set intent [`ButtonIntent::Primary`]
    #[inline]
    pub fn primary(self) -> Self {
        self.intent(ButtonIntent::Primary)
    }
    /// Set intent [`ButtonIntent::Secondary`]
    #[inline]
    pub fn secondary(self) -> Self {
        self.intent(ButtonIntent::Secondary)
    }
    /// Set intent [`ButtonIntent::Destructive`]
    #[inline]
    pub fn destructive(self) -> Self {
        self.intent(ButtonIntent::Destructive)
    }
    /// Set intent [`ButtonIntent::Success`]
    #[inline]
    pub fn success(self) -> Self {
        self.intent(ButtonIntent::Success)
    }
    /// Set intent [`ButtonIntent::Warning`]
    #[inline]
    pub fn warning(self) -> Self {
        self.intent(ButtonIntent::Warning)
    }

    /// Sets the dimensions of the button.
    #[inline]
    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }
    /// Set size [`ButtonSize::Xs`]
    #[inline]
    pub fn xs(self) -> Self {
        self.size(ButtonSize::Xs)
    }
    /// Set size [`ButtonSize::Sm`]
    #[inline]
    pub fn sm(self) -> Self {
        self.size(ButtonSize::Sm)
    }
    /// Set size [`ButtonSize::Md`]
    #[inline]
    pub fn md(self) -> Self {
        self.size(ButtonSize::Md)
    }
    /// Set size [`ButtonSize::Lg`]
    #[inline]
    pub fn lg(self) -> Self {
        self.size(ButtonSize::Lg)
    }

    /// Sets whether the button is disabled.
    /// All Chroma values will be set to 0.0, and the Lightness of the border will be adjusted.
    #[inline]
    pub fn disable(mut self, disabled: bool) -> Self {
        self.disable = disabled;
        self
    }
    /// Set disabled `true`
    #[inline]
    pub fn disabled(self) -> Self {
        self.disable(true)
    }
    /// Set disabled `false`
    #[inline]
    pub fn actived(self) -> Self {
        self.disable(false)
    }

    /// Set whether to round the corners (`Modifier::r_full`)
    #[inline]
    pub fn with_rounded(mut self, enabled: bool) -> Self {
        self.rounded = enabled;
        self
    }
    /// Set rounded `true`
    #[inline]
    pub fn r_full(self) -> Self {
        self.with_rounded(true)
    }
    /// Set rounded `false`
    #[inline]
    pub fn r_default(self) -> Self {
        self.with_rounded(false)
    }

    /// Add any `Entity`. If it has a label,
    /// it will be added to the left (or to the right, if the text runs from RTL).
    #[inline]
    pub fn with_start(mut self, entity: Entity) -> Self {
        self.start_child = Some(entity);
        self
    }

    /// Add any `Entity`. If it has a label,
    /// it will be added to the right (or to the left, if the text runs from RTL).
    #[inline]
    pub fn with_end(mut self, entity: Entity) -> Self {
        self.end_child = Some(entity);
        self
    }

    /// Set whether to use right-to-left (RTL) layout direction.
    #[inline]
    pub fn with_rtl(mut self, enabled: bool) -> Self {
        self.rtl = enabled;
        self
    }
    /// Set right-to-left (RTL).
    #[inline]
    pub fn rtl(self) -> Self {
        self.with_rtl(true)
    }
    /// Set left-to-right (LTR).
    #[inline]
    pub fn ltr(self) -> Self {
        self.with_rtl(false)
    }

    /// Set whether to match the **text color** of child elements to their own background color.
    /// (If `true`, the text color is matched to that of the label.)
    #[inline]
    pub fn tint_child(mut self, enabled: bool) -> Self {
        self.tint_child = enabled;
        self
    }
    /// Set tint_child `true`
    #[inline]
    pub fn tint_allow(self) -> Self {
        self.tint_child(true)
    }
    /// Set tint_child `false`
    #[inline]
    pub fn tint_deny(self) -> Self {
        self.tint_child(false)
    }

    /// Set motion.
    #[inline]
    pub fn motion(mut self, enabled: bool) -> Self {
        self.motion = enabled;
        self
    }
    /// Set motion `true`
    #[inline]
    pub fn motion_allow(self) -> Self {
        self.motion(true)
    }
    /// Set motion `false`
    #[inline]
    pub fn motion_deny(self) -> Self {
        self.motion(false)
    }

    #[inline]
    fn spec(&self) -> ThemeSpec {
        ThemeSpec {
            variant: self.variant,
            intent: self.intent,
            size: self.size,
            disable: self.disable,
            rounded: self.rounded,
            motion: self.motion,
            rtl: self.rtl,
        }
    }
}

impl MichiuWidget for SimpleButton {
    #[inline]
    fn name(&self) -> &'static str {
        "Simple Button"
    }

    #[inline]
    fn a11y_spec(&self) -> &'static str {
        "WAI-ARIA Button Pattern / WCAG 2.2 AA (Target Size >= 24px, Focus Ring >= 3:1)"
    }

    /// Builds and returns the underlying accessible UI entity.
    ///
    /// Additional styling or event handlers (such as `.on_click(...)`) can be chained
    /// onto the returned `Entity` to overwrite defaults.
    fn build(&self) -> Entity {
        let spec = self.spec();

        let modifier = move |t: &ActiveTheme| {
            let colors = spec.colors(t);
            let (_, padding, r) = spec.metrics(t);
            let (width, offset, ring) = spec.focus(t);
            let millis = spec.millis(t);
            let mut modifier = ii()
                .justify_center()
                .items_center()
                .r(r)
                .p(padding)
                .gap(6.0)
                .min_size(24.0)
                .size_fit()
                .bg_color(colors.bg)
                .border_solid(1.0)
                .border_color(colors.border)
                .cursor_pointer()
                .hovered(ii().bg_color(colors.hover))
                .pressed(ii().bg_color(colors.active))
                .disabled(
                    ii().bg_color(colors.disabled_bg)
                        .border_color(colors.disabled_border)
                        .cursor_default()
                        .focusable_none(),
                )
                .focusable_self_both()
                .focused_visible(
                    ii().border_color(Color::TRANSPARENT)
                        .outline_solid(width)
                        .outline_offset(offset)
                        .outline_color(ring),
                );
            if spec.motion {
                modifier = modifier.transition(Transition::new(
                    PropertyList::BackgroundColor,
                    Duration::from_millis(millis),
                    AnimationCurve::EaseInOutQuad,
                ));
            }
            modifier
        };

        let label_style = move |t: &ActiveTheme| {
            let mut m = ii()
                .font_size(spec.metrics(t).0)
                .text_color(spec.colors(t).text_color);
            if spec.rtl {
                m = m.rtl();
            }
            m
        };

        let child_style = move |t: &ActiveTheme| {
            let colors = spec.colors(t);
            ii().hovered_parent(ii().text_color(colors.text_color))
                .pressed_parent(ii().text_color(colors.text_color))
                .text_color(colors.text_color)
        };

        let mut entity = flex(move |t: &ActiveTheme| modifier(t))
            .tag::<a11y::AButton>()
            .disable(self.disable);

        if self.rtl {
            entity = entity.modify(ii().flex_row_reverse());
        }

        if let Some(mut left) = self.start_child {
            if self.tint_child {
                left = left.modify(move |t: &ActiveTheme| child_style(t));
            }
            entity = entity.child(left);
        }
        if let Some(center) = self.label.clone() {
            entity = entity.label(center, move |t: &ActiveTheme| label_style(t));
        }
        if let Some(mut right) = self.end_child {
            if self.tint_child {
                right = right.modify(move |t: &ActiveTheme| child_style(t));
            }
            entity = entity.child(right);
        }

        let mut node = Node::new(Role::Button);

        if let Some(label) = self.label.clone() {
            node.set_label(label);
        }
        if let Some(name) = self.accessible_name.clone() {
            node.set_label(name);
        }
        if let Some(desc) = self.description.clone() {
            node.set_description(desc);
        }

        entity.a11y(node)
    }
}

#[derive(Clone, Copy)]
struct ThemeSpec {
    variant: ButtonVariant,
    intent: ButtonIntent,
    size: ButtonSize,
    disable: bool,
    rounded: bool,
    motion: bool,
    rtl: bool,
}
impl ThemeSpec {
    #[inline]
    fn colors(self, theme: &ActiveTheme) -> ThemeColors {
        ThemeColors::new(theme, self.intent, self.variant, self.disable)
    }
    #[inline]
    fn metrics(&self, theme: &ActiveTheme) -> (f32, f32, f32) {
        let (font_size, padding) = match self.size {
            ButtonSize::Xs => (theme.body().size, 4.0),
            ButtonSize::Sm => (theme.body().size, 6.0),
            ButtonSize::Md => (theme.body_large().size, 8.0),
            ButtonSize::Lg => (theme.body_large().size, 10.0),
        };
        let r = if self.rounded { 9999.0 } else { theme.r_sm() };
        (font_size, padding, r)
    }
    #[inline]
    fn focus(&self, theme: &ActiveTheme) -> (f32, f32, Color) {
        let width = theme.focus_ring_width();
        let offset = theme.focus_ring_offset(self.variant == ButtonVariant::Solid);
        let ring = theme.focus_ring();
        (width, offset, ring)
    }
    #[inline]
    fn millis(&self, theme: &ActiveTheme) -> u64 {
        theme.motion_shortish() as u64
    }
}

#[derive(Clone, Copy)]
struct ThemeColors {
    bg: Color,
    hover: Color,
    active: Color,
    border: Color,
    disabled_bg: Color,
    disabled_border: Color,
    text_color: Color,
}
impl ThemeColors {
    #[inline]
    fn new(
        theme: &ActiveTheme,
        intent: ButtonIntent,
        variant: ButtonVariant,
        disable: bool,
    ) -> Self {
        let (s3, s4, s5, s7, _s8, s9, s10, s11) = match intent {
            ButtonIntent::Primary => (
                theme.accent_3(),
                theme.accent_4(),
                theme.accent_5(),
                theme.accent_7(),
                theme.accent_8(),
                theme.accent_9(),
                theme.accent_10(),
                theme.accent_11(),
            ),
            ButtonIntent::Secondary => (
                theme.gray_3(),
                theme.gray_4(),
                theme.gray_5(),
                theme.gray_7(),
                theme.gray_8(),
                theme.gray_9(),
                theme.gray_10(),
                theme.gray_11(),
            ),
            ButtonIntent::Destructive => (
                theme.destructive(3),
                theme.destructive(4),
                theme.destructive(5),
                theme.destructive(7),
                theme.destructive(8),
                theme.destructive(9),
                theme.destructive(10),
                theme.destructive(11),
            ),
            ButtonIntent::Success => (
                theme.success(3),
                theme.success(4),
                theme.success(5),
                theme.success(7),
                theme.success(8),
                theme.success(9),
                theme.success(10),
                theme.success(11),
            ),
            ButtonIntent::Warning => (
                theme.warning(3),
                theme.warning(4),
                theme.warning(5),
                theme.warning(7),
                theme.warning(8),
                theme.warning(9),
                theme.warning(10),
                theme.warning(11),
            ),
        };

        let (bg, hover, active, border, text_color) = match variant {
            ButtonVariant::Solid => (s9, s10, s11, Color::TRANSPARENT, theme.text_on_solid()),
            ButtonVariant::Soft => (s3, s4, s5, s7, s11),
            ButtonVariant::Outline => (Color::TRANSPARENT, s3, s4, s7, s11),
            ButtonVariant::Ghost => (Color::TRANSPARENT, s3, s4, Color::TRANSPARENT, s11),
        };

        let (disabled_bg, disabled_border, text_color) = if disable {
            match variant {
                ButtonVariant::Solid => (theme.gray_4(), Color::TRANSPARENT, theme.gray_8()),
                ButtonVariant::Soft => (theme.gray_3(), Color::TRANSPARENT, theme.gray_8()),
                ButtonVariant::Outline => (Color::TRANSPARENT, theme.gray_7(), theme.gray_8()),
                ButtonVariant::Ghost => (Color::TRANSPARENT, Color::TRANSPARENT, theme.gray_8()),
            }
        } else {
            (bg, border, text_color)
        };

        Self {
            bg,
            hover,
            active,
            border,
            disabled_bg,
            disabled_border,
            text_color,
        }
    }
}
