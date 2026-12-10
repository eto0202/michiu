use std::sync::Arc;

use michiu::{prelude::*, ui::FontWeight};

/// Common trait for accessible components registered in the catalog.
pub trait MichiuWidget {
    /// Display name of the component.
    fn name(&self) -> &'static str;

    /// Summary of satisfied WAI-ARIA pattern names and/or WCAG success criteria.
    fn a11y_spec(&self) -> &'static str;

    /// Builds an `Entity` given the current theme (Light/Dark).
    fn build(&self) -> Entity;
}

impl<T: MichiuWidget + ?Sized> MichiuWidget for &T {
    fn name(&self) -> &'static str {
        (**self).name()
    }
    fn a11y_spec(&self) -> &'static str {
        (**self).a11y_spec()
    }
    fn build(&self) -> Entity {
        (**self).build()
    }
}

/// A unified, highly accessible design system trait providing mathematical token scales
/// for color, typography, spacing, shape, motion, and visual focus states.
///
/// # Architecture Overview
///
/// `MichiuTheme` operates on a **Minimal Complete Definition** pattern: implementers only
/// define a handful of raw root anchors (7 base methods), while all derivative scales,
/// contrast ratios, and WCAG-compliant attributes are computed automatically via default methods.
///
/// ---
///
/// # 1. Color Architecture (Radix 12-Step & OKLCH)
///
/// Colors are generated in the perceptual **OKLCH** color space to maintain uniform perceived
/// lightness across all hues.
///
/// - **Accent Scale (`accent_1` .. `accent_12`)**:
///   Derived mathematically from the user-defined [`accent`](Self::accent) OKLCH parameters.
/// - **Gray Scale (`gray_1` .. `gray_12`)**:
///   Derived from [`gray`](Self::gray), defaulting to an achromatic ($C = 0.0$) copy of [`accent`](Self::accent).
/// - **Semantic Scales**:
///   Destructive (Hue 27°), Success (Hue 148°), and Warning (Hue 72°) scales enforce minimum chromas
///   to ensure legibility even under desaturated themes.
///
/// ### 12-Step Scale Specification
///
/// | Step | Category | Primary Purpose | WCAG Compliance Target |
/// | :---: | :--- | :--- | :--- |
/// | **1** | Backgrounds | App / window background | Base canvas |
/// | **2** | Backgrounds | Card / sidebar container background | Subtle elevation |
/// | **3** | Interactive | Normal UI component background | Visible against Steps 1–2 |
/// | **4** | Interactive | Hover state UI component background | Interactive feedback |
/// | **5** | Interactive | Active / pressed UI component background | Tactile feedback |
/// | **6** | Borders | Subtle borders, dividers, table rules | Decorative boundaries |
/// | **7** | Borders | Component outlines & input borders | Recognizable boundaries |
/// | **8** | Borders & Rings | Focus rings, strong active borders | Non-text contrast >= 3.0:1 |
/// | **9** | Solid Colors | Primary solid button / badge backgrounds | High-saturation brand anchor |
/// | **10** | Solid Colors | Hover state for solid backgrounds | Darker/lighter interaction |
/// | **11** | Accessible Text | Secondary text, links, subdued icons | Contrast >= 4.5:1 (AA) |
/// | **12** | Accessible Text | Body text, titles, headings | Contrast >= 7.0:1 (AAA) |
///
/// ---
///
/// # 2. Typography & Scale
///
/// Typography is derived from [`base_font_size`](Self::base_font_size). Sizes are clamped
/// with min/max bounds to guarantee legibility and prevent container overflow (WCAG 1.4.4 Resize Text).
/// Line heights tighten dynamically as font size increases to maintain readability.
///
/// | Scale Variant | Multiplier | Size Range | Line Height | Weight |
/// | :--- | :---: | :---: | :---: | :--- |
/// | `Caption` | 0.75x | 12.0 – 14.0 px | 1.50 | Normal |
/// | `Body` (Default) | 0.875x | 12.0 – 16.0 px | 1.50 | Normal |
/// | `Header5` | 1.00x | 14.0 – 18.0 px | 1.40 | Semi-Bold |
/// | `BodyLarge` | 1.125x | 14.0 – 22.0 px | 1.50 | Normal |
/// | `Header4` | 1.125x | 16.0 – 22.0 px | 1.40 | Semi-Bold |
/// | `Header3` | 1.375x | 18.0 – 26.0 px | 1.35 | Normal |
/// | `Header2` | 1.625x | 22.0 – 36.0 px | 1.30 | Normal |
/// | `Header1` | 2.25x | 26.0 – 48.0 px | 1.25 | Normal |
///
/// ---
///
/// # 3. Spacing
///
/// Derived from [`base_spacing`](Self::base_spacing) (typically `4.0px` or `8.0px` grid).
/// Enables instantaneous layout density toggling (Compact vs. Comfortable) across all components.
///
/// | Scale | Step Multiplier | Typical at 4px Base | Use Cases |
/// | :---: | :---: | :---: | :--- |
/// | `Xs` | 1.0x | 4.0 px | Icon-to-text gap, compact tag padding |
/// | `Sm` | 2.0x | 8.0 px | Badge padding, compact button padding |
/// | `Md` (Default) | 4.0x | 16.0 px | Standard widget padding, list item gaps |
/// | `Lg` | 6.0x | 24.0 px | Card content margins, section grouping |
/// | `Xl` | 8.0x | 32.0 px | Modal / dialog outer margins, page sections |
///
/// ---
///
/// # 4. Shape & Corner Radii
///
/// Derived from [`base_rounded`](Self::base_rounded) to control the visual softness/sharpness
/// of the design language.
///
/// | Variant | Multiplier | Typical at 4px Base | Use Cases |
/// | :--- | :---: | :---: | :--- |
/// | `None` | 0.0x | 0.0 px | Sharp rectangular UI, full-bleed containers |
/// | `Sm` (Default) | 1.0x | 4.0 px | Small buttons, text inputs, badges |
/// | `Md` | 2.0x | 8.0 px | Cards, menus, dropdown popovers |
/// | `Lg` | 4.0x | 16.0 px | Modal dialogs, floating action sheets |
/// | `Xl` | 8.0x | 32.0 px | Large decorative hero elements |
/// | `Full` | 9999.0x | Circular | Pill buttons, avatar cutouts |
///
/// ---
///
/// # 5. Border Widths
///
/// Derived from [`base_border_width`](Self::base_border_width) (typically `1.0px`).
///
/// | Variant | Multiplier | Typical at 1px Base |
/// | :---: | :---: | :---: |
/// | `Xs` (Default) | 1.0x | 1.0 px |
/// | `Sm` | 2.0x | 2.0 px |
/// | `Md` | 4.0x | 4.0 px |
/// | `Lg` | 6.0x | 6.0 px |
/// | `Xl` | 8.0x | 8.0 px |
///
/// ---
///
/// # 6. Motion & Animation Timing
///
/// Derived from [`base_motion`](Self::base_motion) (in milliseconds). Set `base_motion` or
/// return `0.0` to respect the user's OS-level motion reduction preferences (WCAG 2.3.3).
///
/// | Variant | Multiplier | Typical at 100ms Base | Recommended Transitions |
/// | :--- | :---: | :---: | :--- |
/// | `None` (Default) | 0.0x | 0 ms | Instant visual updates, reduced motion |
/// | `Short` | 1.0x | 100 ms | Micro-interactions (hover, press states) |
/// | `Shortish` | 1.5x | 150 ms | Tooltip fade-ins, icon rotation |
/// | `Medium` | 2.0x | 200 ms | Small dropdown expands, badge entrances |
/// | `Long` | 2.5x | 250 ms | Modal dialog backdrop reveals, drawer slides |
/// | `ExtraLong` | 3.0x | 300 ms | Full-screen page transitions |
///
/// ---
///
/// # 7. Focus Appearance & Rings
///
/// Complies with **WCAG 2.4.7 (Focus Visible)** and **WCAG 2.4.11 / 2.4.13 (Focus Appearance)**:
///
/// - **Color**: Uses [`accent_8`](Self::accent_8), guaranteeing `>= 3.0:1` non-text contrast against canvases.
/// - **Width ([`focus_ring_width`](Self::focus_ring_width))**: Defaults to `2.0px`.
/// - **Offset ([`focus_ring_offset`](Self::focus_ring_offset))**: Defaults to `2.0px` for solid controls
///   (creating a distinct gap between the button and the ring) and `0.0px` for outline/transparent controls.
///
/// ---
///
/// # Minimal Complete Definition
///
/// To create a fully functional, accessible custom theme, implementers only need to define:
///
/// ```rust,no_run
/// # use michiu::prelude::*;
/// # use iu_ui::core::{MichiuTheme, Oklch};
/// # struct MyTheme;
/// impl MichiuTheme for MyTheme {
///     fn is_dark(&self) -> bool { false }
///     fn accent(&self) -> Oklch { Oklch(0.55, 0.22, 260.0) }
///     fn base_font_size(&self) -> f32 { 16.0 }
///     fn base_spacing(&self) -> f32 { 4.0 }
///     fn base_rounded(&self) -> f32 { 4.0 }
///     fn base_border_width(&self) -> f32 { 1.0 }
///     fn base_motion(&self) -> f32 { 100.0 }
/// }
/// ```
pub trait MichiuTheme: Send + Sync {
    /// Human-readable display name of the theme (used in catalog previews, UI pickers, etc.).
    fn name(&self) -> &'static str {
        if self.is_dark() {
            "Custom Theme (Dark)"
        } else {
            "Custom Theme (Light)"
        }
    }

    fn active(self) -> ActiveTheme
    where
        Self: Sized + 'static,
    {
        ActiveTheme::new(self)
    }

    fn read(self) -> ReadSignal<ActiveTheme>
    where
        Self: Sized + 'static,
    {
        self.active().read()
    }

    fn set(self)
    where
        Self: Sized + 'static,
    {
        let set_t = use_w_provided::<ActiveTheme>();
        set_t.set(self.active());
    }

    /// Returns `true` if this theme is currently active in dark mode.
    fn is_dark(&self) -> bool;

    /// **[Required]** The base accent color parameters in OKLCH: `(Lightness, Chroma, Hue)`.
    ///
    /// - `Lightness`: `0.0..=1.0`
    /// - `Chroma`: `0.0..=0.4`
    /// - `Hue`: `0.0..=360.0` (in degrees)
    fn accent(&self) -> Oklch;

    /// The base background canvas color parameters in OKLCH.
    ///
    /// Defaults to calibrated canvas values (`oklch(0.9642, 0.0041, 271.37)` in Light mode,
    /// `oklch(0.1785, 0.0041, 285.98)` in Dark mode).
    fn background(&self) -> Oklch {
        if self.is_dark() {
            Oklch(0.1785, 0.0041, 285.98) // Dark Anchor
        } else {
            Oklch(0.9642, 0.0041, 271.37) // Light Anchor
        }
    }

    /// The base neutral gray parameters in OKLCH.
    ///
    /// Defaults to an **achromatic copy ($C = 0.0$)** of [`accent`](Self::accent),
    /// producing pure, neutral grays with zero unwanted hue tinting.
    fn gray(&self) -> Oklch {
        let (l, _, h) = self.accent().tuple();
        Oklch(l, 0.0, h)
    }

    // =========================================================================
    // Gray Scale (Steps 1–12)
    // =========================================================================

    /// **Gray Step 1**: Primary application / window background.
    fn gray_1(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.1785 } else { 0.9521 }, c, h)
    }

    /// **Gray Step 2**: Subtle container background (cards, sidebars, modals).
    fn gray_2(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.2143 } else { 0.9401 }, c, h)
    }

    /// **Gray Step 3**: Default background for interactive components (ghost buttons, inputs).
    fn gray_3(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.2559 } else { 0.9097 }, c, h)
    }

    /// **Gray Step 4**: Hovered background for interactive components.
    fn gray_4(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.2856 } else { 0.8822 }, c, h)
    }

    /// **Gray Step 5**: Active / pressed background for interactive components.
    fn gray_5(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.3141 } else { 0.8576 }, c, h)
    }

    /// **Gray Step 6**: Subtle borders, structural dividers, and decorative rules.
    fn gray_6(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.3498 } else { 0.8328 }, c, h)
    }

    /// **Gray Step 7**: Component borders and input outlines.
    fn gray_7(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.4024 } else { 0.7952 }, c, h)
    }

    /// **Gray Step 8**: Strong borders, focus indicators, and high-visibility outlines (>= 3.0:1 contrast).
    fn gray_8(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.5032 } else { 0.5800 }, c, h)
    }

    /// **Gray Step 9**: Solid neutral backgrounds (secondary filled buttons, neutral chips).
    fn gray_9(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.5403 } else { 0.5560 }, c, h)
    }

    /// **Gray Step 10**: Hovered state for solid neutral backgrounds.
    fn gray_10(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.5849 } else { 0.5180 }, c, h)
    }

    /// **Gray Step 11**: Subdued / secondary text, captions, and links (>= 4.5:1 contrast against Step 1).
    fn gray_11(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.7690 } else { 0.4459 }, c, h)
    }

    /// **Gray Step 12**: High-contrast body text, headings, and critical labels (>= 7.0:1 AAA contrast).
    fn gray_12(&self) -> Color {
        let (_, c, h) = self.gray().tuple();
        Color::oklch(if self.is_dark() { 0.9497 } else { 0.2435 }, c, h)
    }

    // =========================================================================
    // Accent Scale (Steps 1–12)
    // =========================================================================

    /// **Accent Step 1**: Extremely subtle tinted application background.
    fn accent_1(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.1785 } else { 0.9521 }, c * 0.15, h)
    }

    /// **Accent Step 2**: Subtle tinted container background (selected card, highlight container).
    fn accent_2(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.2143 } else { 0.9401 }, c * 0.25, h)
    }

    /// **Accent Step 3**: Default background for tinted interactive components.
    fn accent_3(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.2559 } else { 0.9097 }, c * 0.40, h)
    }

    /// **Accent Step 4**: Hovered background for tinted interactive components.
    fn accent_4(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.2856 } else { 0.8822 }, c * 0.55, h)
    }

    /// **Accent Step 5**: Active / pressed background for tinted interactive components.
    fn accent_5(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.3141 } else { 0.8576 }, c * 0.70, h)
    }

    /// **Accent Step 6**: Subtle tinted borders and selected item dividers.
    fn accent_6(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.3498 } else { 0.8328 }, c * 0.80, h)
    }

    /// **Accent Step 7**: Tinted component borders (selected tab underline, active inputs).
    fn accent_7(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.4024 } else { 0.7952 }, c * 0.90, h)
    }

    /// **Accent Step 8**: High-visibility focus indicator ring (>= 3.0:1 contrast against Step 1).
    fn accent_8(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.5032 } else { 0.5800 }, c, h)
    }

    /// **Accent Step 9**: Primary solid background (call-to-action buttons, active badges).
    fn accent_9(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.5403 } else { 0.5560 }, c, h)
    }

    /// **Accent Step 10**: Hovered state for primary solid background.
    fn accent_10(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.5849 } else { 0.5180 }, c, h)
    }

    /// **Accent Step 11**: Accessible accent text, interactive links, and colored icons (>= 4.5:1 contrast).
    fn accent_11(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.7690 } else { 0.4459 }, c * 0.90, h)
    }

    /// **Accent Step 12**: High-contrast accent headings and bold titles.
    fn accent_12(&self) -> Color {
        let (_, c, h) = self.accent().tuple();
        Color::oklch(if self.is_dark() { 0.9497 } else { 0.2435 }, c * 0.40, h)
    }

    // =========================================================================
    // 3. Semantic Aliases for Gray Scale
    // =========================================================================

    /// Semantic alias for [`gray_1`](Self::gray_1) (**Step 1**: App Background).
    fn gray_bg_app(&self) -> Color {
        self.gray_1()
    }

    /// Semantic alias for [`gray_2`](Self::gray_2) (**Step 2**: Card / Sub-container Background).
    fn gray_bg_subtle(&self) -> Color {
        self.gray_2()
    }

    /// Semantic alias for [`gray_3`](Self::gray_3) (**Step 3**: Interactive Element Background).
    fn gray_bg_ui(&self) -> Color {
        self.gray_3()
    }

    /// Semantic alias for [`gray_4`](Self::gray_4) (**Step 4**: Hovered Element Background).
    fn gray_bg_ui_hover(&self) -> Color {
        self.gray_4()
    }

    /// Semantic alias for [`gray_5`](Self::gray_5) (**Step 5**: Active / Pressed Element Background).
    fn gray_bg_ui_active(&self) -> Color {
        self.gray_5()
    }

    /// Semantic alias for [`gray_6`](Self::gray_6) (**Step 6**: Subtle Separators & Table Rules).
    fn gray_border_subtle(&self) -> Color {
        self.gray_6()
    }

    /// Semantic alias for [`gray_7`](Self::gray_7) (**Step 7**: UI Outlines & Input Borders).
    fn gray_border(&self) -> Color {
        self.gray_7()
    }

    /// Semantic alias for [`gray_8`](Self::gray_8) (**Step 8**: Strong Border).
    fn gray_border_strong(&self) -> Color {
        self.gray_8()
    }

    /// Semantic alias for [`gray_9`](Self::gray_9) (**Step 9**: Solid Neutral Button Background).
    fn gray_solid(&self) -> Color {
        self.gray_9()
    }

    /// Semantic alias for [`gray_10`](Self::gray_10) (**Step 10**: Hovered Solid Neutral Background).
    fn gray_solid_hover(&self) -> Color {
        self.gray_10()
    }

    /// Semantic alias for [`gray_11`](Self::gray_11) (**Step 11**: Subdued / Secondary Text, >= 4.5:1).
    fn gray_text_low(&self) -> Color {
        self.gray_11()
    }

    /// Semantic alias for [`gray_12`](Self::gray_12) (**Step 12**: High-Contrast Body Text, >= 7.0:1).
    fn gray_text_high(&self) -> Color {
        self.gray_12()
    }

    // =========================================================================
    // Semantic Aliases for Accent Scale
    // =========================================================================

    /// Semantic alias for [`accent_1`](Self::accent_1) (**Step 1**: Tinted Canvas Background).
    fn accent_bg_app(&self) -> Color {
        self.accent_1()
    }

    /// Semantic alias for [`accent_2`](Self::accent_2) (**Step 2**: Tinted Container Background).
    fn accent_bg_subtle(&self) -> Color {
        self.accent_2()
    }

    /// Semantic alias for [`accent_3`](Self::accent_3) (**Step 3**: Tinted Interactive Component Background).
    fn accent_bg_ui(&self) -> Color {
        self.accent_3()
    }

    /// Semantic alias for [`accent_4`](Self::accent_4) (**Step 4**: Hovered Tinted Component Background).
    fn accent_bg_ui_hover(&self) -> Color {
        self.accent_4()
    }

    /// Semantic alias for [`accent_5`](Self::accent_5) (**Step 5**: Active Tinted Component Background).
    fn accent_bg_ui_active(&self) -> Color {
        self.accent_5()
    }

    /// Semantic alias for [`accent_6`](Self::accent_6) (**Step 6**: Subtle Tinted Separators).
    fn accent_border_subtle(&self) -> Color {
        self.accent_6()
    }

    /// Semantic alias for [`accent_7`](Self::accent_7) (**Step 7**: Accent Component Borders).
    fn accent_border(&self) -> Color {
        self.accent_7()
    }

    /// Semantic alias for [`accent_8`](Self::accent_8) (**Step 8**: Accent Focus Indicator).
    fn accent_focus_ring(&self) -> Color {
        self.accent_8()
    }

    /// Semantic alias for [`accent_9`](Self::accent_9) (**Step 9**: Primary Solid Button Background).
    fn accent_solid(&self) -> Color {
        self.accent_9()
    }

    /// Semantic alias for [`accent_10`](Self::accent_10) (**Step 10**: Hovered Primary Solid Background).
    fn accent_solid_hover(&self) -> Color {
        self.accent_10()
    }

    /// Semantic alias for [`accent_11`](Self::accent_11) (**Step 11**: Accessible Accent Links & Text, >= 4.5:1).
    fn accent_text_low(&self) -> Color {
        self.accent_11()
    }

    /// Semantic alias for [`accent_12`](Self::accent_12) (**Step 12**: High-Contrast Accent Text).
    fn accent_text_high(&self) -> Color {
        self.accent_12()
    }

    // =========================================================================
    // Global Widget Convenience Shortcuts & Safe Fallbacks
    // =========================================================================

    /// Default app background, delegating to [`gray_1`](Self::gray_1) (**Step 1**).
    fn bg_app(&self) -> Color {
        self.gray_1()
    }

    /// Default card / container background, delegating to [`gray_2`](Self::gray_2) (**Step 2**).
    fn bg_subtle(&self) -> Color {
        self.gray_2()
    }

    /// Default component background, delegating to [`gray_3`](Self::gray_3) (**Step 3**).
    fn bg_ui(&self) -> Color {
        self.gray_3()
    }

    /// Default hovered component background, delegating to [`gray_4`](Self::gray_4) (**Step 4**).
    fn bg_ui_hover(&self) -> Color {
        self.gray_4()
    }

    /// Default active component background, delegating to [`gray_5`](Self::gray_5) (**Step 5**).
    fn bg_ui_active(&self) -> Color {
        self.gray_5()
    }

    /// Default subtle divider color, delegating to [`gray_6`](Self::gray_6) (**Step 6**).
    fn border_subtle(&self) -> Color {
        self.gray_6()
    }

    /// Default component outline border color, delegating to [`gray_7`](Self::gray_7) (**Step 7**).
    fn border(&self) -> Color {
        self.gray_7()
    }

    /// Default high-contrast focus indicator, delegating to [`accent_8`](Self::accent_8) (**Step 8**).
    fn focus_ring(&self) -> Color {
        self.accent_8()
    }

    /// Default primary solid button color, delegating to [`accent_9`](Self::accent_9) (**Step 9**).
    fn solid(&self) -> Color {
        self.accent_9()
    }

    /// Default primary solid button hover color, delegating to [`accent_10`](Self::accent_10) (**Step 10**).
    fn solid_hover(&self) -> Color {
        self.accent_10()
    }

    /// Default secondary text color, delegating to [`gray_11`](Self::gray_11) (**Step 11**).
    fn text_low(&self) -> Color {
        self.gray_11()
    }

    /// Default high-contrast body text color, delegating to [`gray_12`](Self::gray_12) (**Step 12**).
    fn text_high(&self) -> Color {
        self.gray_12()
    }

    /// Foreground text color displayed on top of solid controls ([`solid`](Self::solid)).
    ///
    /// Defaults to white (`Color::WHITE`), but can be overridden (e.g., to dark text for yellow/amber accents).
    fn text_on_solid(&self) -> Color {
        Color::WHITE
    }

    // =========================================================================
    // Semantic Base Color Anchors
    // =========================================================================

    /// Destructive (Red) base color: Hue 27.0°
    fn destructive_base(&self) -> Oklch {
        let (l, c, _) = self.accent().tuple();
        // 極端に彩度が低いモノトーン設定でも警告色として機能するよう最低彩度を担保
        let chroma = c.clamp(0.18, 0.26);
        Oklch(l, chroma, 27.0)
    }

    /// Success (Green) base color: Hue 148.0°
    fn success_base(&self) -> Oklch {
        let (l, c, _) = self.accent().tuple();
        // 緑は明るく見えやすいため彩度はやや控えめに
        let chroma = (c * 0.85).clamp(0.14, 0.22);
        Oklch(l, chroma, 148.0)
    }

    /// Warning (Amber) base color: Hue 72.0°
    fn warning_base(&self) -> Oklch {
        let (l, c, _) = self.accent().tuple();
        // アンバーは十分な鮮やかさが必要
        let chroma = c.clamp(0.16, 0.24);
        Oklch(l, chroma, 72.0)
    }

    /// Default Warning text color, delegating to [`gray_12`](Self::gray_12) (**Step 12**).
    fn text_on_warning_solid(&self) -> Color {
        // 白ではなく、濃いグレー（Step 12 など）または黒にする
        self.gray_12()
    }

    /// 任意のベースカラーから 12 ステップ色を生成
    fn scale_step(&self, base: Oklch, step: u8) -> Color {
        let is_dark = self.is_dark();
        let (_, c, h) = base.tuple();

        let (lightness, chroma_ratio) = match step {
            1 => (if is_dark { 0.1785 } else { 0.9521 }, 0.15),
            2 => (if is_dark { 0.2143 } else { 0.9401 }, 0.25),
            3 => (if is_dark { 0.2559 } else { 0.9097 }, 0.40),
            4 => (if is_dark { 0.2856 } else { 0.8822 }, 0.55),
            5 => (if is_dark { 0.3141 } else { 0.8576 }, 0.70),
            6 => (if is_dark { 0.3498 } else { 0.8328 }, 0.80),
            7 => (if is_dark { 0.4024 } else { 0.7952 }, 0.90),
            8 => (if is_dark { 0.5032 } else { 0.5800 }, 1.00),
            9 => (if is_dark { 0.5403 } else { 0.5560 }, 1.00),
            10 => (if is_dark { 0.5849 } else { 0.5180 }, 1.00),
            11 => (if is_dark { 0.7690 } else { 0.4459 }, 0.90),
            12 => (if is_dark { 0.9497 } else { 0.2435 }, 0.40),
            _ => (0.5, 0.0),
        };

        Color::oklch(lightness, c * chroma_ratio, h)
    }

    /// Destructive の各ステップ色
    fn destructive(&self, step: u8) -> Color {
        self.scale_step(self.destructive_base(), step)
    }

    /// Success の各ステップ色
    fn success(&self, step: u8) -> Color {
        self.scale_step(self.success_base(), step)
    }

    /// Warning の各ステップ色
    fn warning(&self, step: u8) -> Color {
        self.scale_step(self.warning_base(), step)
    }

    // Typography
    fn base_font_size(&self) -> f32;

    fn typography(&self, s: FontSizeScale) -> Typography {
        let calc = |scale: f32, min: f32, max: f32, l: f32| {
            let s = (self.base_font_size() * scale).clamp(min, max).round();
            (s, l)
        };
        let (size, line) = match s {
            FontSizeScale::Caption => calc(0.75, 12.0, 14.0, 1.5),
            FontSizeScale::Body => calc(0.875, 12.0, 16.0, 1.5),
            FontSizeScale::Header5 => calc(1.00, 14.0, 18.0, 1.4),
            FontSizeScale::BodyLarge => calc(1.125, 14.0, 22.0, 1.5),
            FontSizeScale::Header4 => calc(1.125, 16.0, 22.0, 1.4),
            FontSizeScale::Header3 => calc(1.375, 18.0, 26.0, 1.35),
            FontSizeScale::Header2 => calc(1.625, 22.0, 36.0, 1.30),
            FontSizeScale::Header1 => calc(2.25, 26.0, 48.0, 1.25),
        };
        let weight = if matches!(s, FontSizeScale::Header4 | FontSizeScale::Header5) {
            FontWeight::SEMIBOLD
        } else {
            FontWeight::NORMAL
        };

        Typography { size, line, weight }
    }

    /// Standard body text: `14px` at 16px base (min: `12px`, max: `16px`, line: `1.5x`).
    fn body(&self) -> Typography {
        self.typography(FontSizeScale::Body)
    }

    /// Emphasized body text: `18px` at 16px base (min: `14px`, max: `22px`, line: `1.5x`).
    fn body_large(&self) -> Typography {
        self.typography(FontSizeScale::BodyLarge)
    }

    /// Secondary/caption text: `12px` at 16px base (min: `12px`, max: `14px`, line: `1.5x`).
    fn caption(&self) -> Typography {
        self.typography(FontSizeScale::Caption)
    }

    /// Level 1 heading: `36px` at 16px base (min: `26px`, max: `48px`, line: `1.25x`).
    fn header1(&self) -> Typography {
        self.typography(FontSizeScale::Header1)
    }

    /// Level 2 heading: `26px` at 16px base (min: `22px`, max: `36px`, line: `1.3x`).
    fn header2(&self) -> Typography {
        self.typography(FontSizeScale::Header2)
    }

    /// Level 3 heading: `22px` at 16px base (min: `18px`, max: `26px`, line: `1.35x`).
    fn header3(&self) -> Typography {
        self.typography(FontSizeScale::Header3)
    }

    /// Level 4 heading: `18px` at 16px base (min: `16px`, max: `22px`, line: `1.4x`).
    fn header4(&self) -> Typography {
        self.typography(FontSizeScale::Header4)
    }

    /// Level 5 heading: `16px` at 16px base (min: `14px`, max: `18px`, line: `1.4x`).
    fn header5(&self) -> Typography {
        self.typography(FontSizeScale::Header5)
    }

    // Spacing
    /// Base unit for spacing
    fn base_spacing(&self) -> f32;

    fn spacing(&self, s: Spacing) -> f32 {
        let multiplier = match s {
            Spacing::Xs => 1.0,
            Spacing::Sm => 2.0,
            Spacing::Md => 4.0,
            Spacing::Lg => 6.0,
            Spacing::Xl => 8.0,
        };
        self.base_spacing() * multiplier
    }

    /// Base x 1: Spacing between icons and text, etc.
    fn spacing_xs(&self) -> f32 {
        self.spacing(Spacing::Xs)
    }

    /// Base x 2: Inside badges, compact buttons, etc.
    fn spacing_sm(&self) -> f32 {
        self.spacing(Spacing::Sm)
    }

    /// Base x 4: Padding for standard widgets.
    fn spacing_md(&self) -> f32 {
        self.spacing(Spacing::Md)
    }

    /// Base x 6: Spacing between cards and groups.
    fn spacing_lg(&self) -> f32 {
        self.spacing(Spacing::Lg)
    }

    /// Base x 8: White space between modals and sections.
    fn spacing_xl(&self) -> f32 {
        self.spacing(Spacing::Xl)
    }

    // Shape
    /// Base unit for rounded
    fn base_rounded(&self) -> f32;

    fn r(&self, s: Rounded) -> f32 {
        let multiplier = match s {
            Rounded::None => 0.0,
            Rounded::Sm => 1.0,
            Rounded::Md => 2.0,
            Rounded::Lg => 4.0,
            Rounded::Xl => 8.0,
            Rounded::Full => 9999.0,
        };
        (self.base_rounded() * multiplier).clamp(0.0, 9999.0)
    }

    /// Base x 0
    fn r_none(&self) -> f32 {
        self.r(Rounded::None)
    }

    /// Base x 1
    fn r_sm(&self) -> f32 {
        self.r(Rounded::Sm)
    }

    /// Base x 2
    fn r_md(&self) -> f32 {
        self.r(Rounded::Md)
    }

    /// Base x 4
    fn r_lg(&self) -> f32 {
        self.r(Rounded::Lg)
    }

    /// Base x 8
    fn r_xl(&self) -> f32 {
        self.r(Rounded::Xl)
    }

    /// Base x 9999
    fn r_full(&self) -> f32 {
        self.r(Rounded::Full)
    }

    /// Base unit for border and outline
    fn base_border_width(&self) -> f32;

    fn border_width(&self, s: BorderWidth) -> f32 {
        let multiplier = match s {
            BorderWidth::Xs => 1.0,
            BorderWidth::Sm => 2.0,
            BorderWidth::Md => 4.0,
            BorderWidth::Lg => 6.0,
            BorderWidth::Xl => 8.0,
        };
        self.base_border_width() * multiplier
    }

    /// Base x 1
    fn border_xs(&self) -> f32 {
        self.border_width(BorderWidth::Xs)
    }

    /// Base x 2
    fn border_sm(&self) -> f32 {
        self.border_width(BorderWidth::Sm)
    }

    /// Base x 4
    fn border_md(&self) -> f32 {
        self.border_width(BorderWidth::Md)
    }

    /// Base x 6
    fn border_lg(&self) -> f32 {
        self.border_width(BorderWidth::Lg)
    }

    /// Base x 8
    fn border_xl(&self) -> f32 {
        self.border_width(BorderWidth::Xl)
    }

    // Motion
    /// Base unit for motion time (ms)
    fn base_motion(&self) -> f32;

    fn motion(&self, m: Motion) -> f32 {
        if self.prefers_reduced_motion() {
            return 0.0; // アニメーションを全カット
        }

        let multiplier = match m {
            Motion::None => 0.0,
            Motion::Short => 1.0,
            Motion::Shortish => 1.5,
            Motion::Medium => 2.0,
            Motion::Long => 2.5,
            Motion::ExtraLong => 3.0,
        };
        self.base_motion() * multiplier
    }

    /// Base x 0
    fn motion_none(&self) -> f32 {
        self.motion(Motion::None)
    }

    /// Base x 1
    fn motion_short(&self) -> f32 {
        self.motion(Motion::Short)
    }

    /// Base x 1.5
    fn motion_shortish(&self) -> f32 {
        self.motion(Motion::Shortish)
    }

    /// Base x 2
    fn motion_medium(&self) -> f32 {
        self.motion(Motion::Medium)
    }

    /// Base x 2.5
    fn motion_long(&self) -> f32 {
        self.motion(Motion::Long)
    }

    /// Base x 3
    fn motion_extra_long(&self) -> f32 {
        self.motion(Motion::ExtraLong)
    }

    /// Returns true if the user prefers reduced motion (OS setting or app setting).
    fn prefers_reduced_motion(&self) -> bool {
        false
    }

    /// External outline width in logical pixels.
    ///
    /// Defaults to `2.0`.
    fn focus_ring_width(&self) -> f32 {
        2.0
    }

    /// External outline offset distance in logical pixels.
    ///
    /// Defaults to `2.0` for solid backgrounds (ensuring >= 3.0:1 contrast against surrounding canvas)
    /// and `0.0` for outline/transparent controls.
    fn focus_ring_offset(&self, is_solid: bool) -> f32 {
        if is_solid { 2.0 } else { 0.0 }
    }
}
impl<T: MichiuTheme + ?Sized> MichiuTheme for &T {
    fn is_dark(&self) -> bool {
        (**self).is_dark()
    }
    fn accent(&self) -> Oklch {
        (**self).accent()
    }
    fn base_font_size(&self) -> f32 {
        (**self).base_font_size()
    }
    fn base_spacing(&self) -> f32 {
        (**self).base_spacing()
    }
    fn base_rounded(&self) -> f32 {
        (**self).base_rounded()
    }
    fn base_border_width(&self) -> f32 {
        (**self).base_border_width()
    }
    fn base_motion(&self) -> f32 {
        (**self).base_motion()
    }
}

/// コンテキスト経由でテーマを受け渡すための専用ラッパー型
#[derive(Clone)]
pub struct ActiveTheme(pub Arc<dyn MichiuTheme>);
impl ActiveTheme {
    pub fn new(theme: impl MichiuTheme + 'static) -> Self {
        Self(Arc::new(theme))
    }
    pub fn read(self) -> ReadSignal<ActiveTheme> {
        create_r_signal(self)
    }
}
impl std::ops::Deref for ActiveTheme {
    type Target = dyn MichiuTheme;
    fn deref(&self) -> &Self::Target {
        &*self.0
    }
}
impl<T: MichiuTheme + 'static> From<T> for ActiveTheme {
    fn from(theme: T) -> Self {
        ActiveTheme::new(theme)
    }
}
impl From<ActiveTheme> for Arc<dyn MichiuTheme> {
    fn from(theme: ActiveTheme) -> Self {
        theme.0
    }
}

/// A lightweight representation of a color in the OKLCH color space.
///
/// Contains `(Lightness, Chroma, Hue)`:
/// - `0`: Lightness (`0.0..=1.0`)
/// - `1`: Chroma (`0.0..=0.4`)
/// - `2`: Hue (`0.0..=360.0` in degrees)
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Oklch(pub f32, pub f32, pub f32);
impl Oklch {
    /// Returns the color components as a raw tuple `(L, C, H)`.
    pub const fn tuple(&self) -> (f32, f32, f32) {
        (self.0, self.1, self.2)
    }
    pub fn into_color(self) -> Color {
        self.into()
    }
}
impl From<Color> for Oklch {
    fn from(value: Color) -> Self {
        let (l, c, h) = value.to_oklch();
        Self(l, c, h)
    }
}
impl From<Oklch> for Color {
    fn from(value: Oklch) -> Self {
        oklch(value.0, value.1, value.2)
    }
}

/// Font size and line-height (`font_size * multiplier`) variants scaled relative to default.
///
/// # Accessibility
/// - `Body`, `BodyLarge`, and `Caption` are exposed as the accessibility node `value`;
///   `Header1`–`Header5` are exposed as the node `label`.
/// - `Caption`, `Header4`, and `Header5` may not meet accessibility guidelines depending on
///   layout or contrast. Consider applying bold weight, higher contrast, or extra padding.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub enum FontSizeScale {
    /// Standard body text: `14px` at 16px base.
    #[default]
    Body,
    /// Emphasized body text: `18px` at 16px base.
    BodyLarge,
    /// Secondary/caption text: `12px` at 16px base.
    Caption,
    /// Level 1 heading: `36px` at 16px base.
    Header1,
    /// Level 2 heading: `26px` at 16px base.
    Header2,
    /// Level 3 heading: `22px` at 16px base.
    Header3,
    /// Level 4 heading: `18px` at 16px base.
    Header4,
    /// Level 5 heading: `16px` at 16px base.
    Header5,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Typography {
    pub size: f32,
    pub line: f32,
    pub weight: FontWeight,
}
impl Default for Typography {
    fn default() -> Self {
        Self {
            size: 16.0,
            line: 1.5,
            weight: FontWeight::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub enum Spacing {
    /// 1x
    Xs,
    /// 2x
    Sm,
    /// 4x
    #[default]
    Md,
    /// 6x
    Lg,
    /// 8x
    Xl,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub enum Rounded {
    /// 0x
    None,
    /// 1x
    #[default]
    Sm,
    /// 2x
    Md,
    /// 4x
    Lg,
    /// 8x
    Xl,
    /// 9999x
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub enum BorderWidth {
    /// 1x
    #[default]
    Xs,
    /// 2x
    Sm,
    /// 4x
    Md,
    /// 6x
    Lg,
    /// 8x
    Xl,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub enum Motion {
    #[default]
    None,
    /// 1x
    Short,
    /// 1.5x
    Shortish,
    /// 2x
    Medium,
    /// 2.5x
    Long,
    /// 3x
    ExtraLong,
}
