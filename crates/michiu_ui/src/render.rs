use crate::{
    Atlases, Color, CornerRadius, EdgeInsets, Entity, LayoutRect, LinearGradientInner,
    RawLinearGradient, TextureAtlas,
};

#[repr(C)]
#[derive(Copy, Clone, Debug, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct QuadInstance {
    pub rect: LayoutRect,            // 16B
    pub transform: [[f32; 4]; 3],    // 48B
    pub color: Color,                // 16B.
    pub corner_radius: CornerRadius, // 16B
    pub border_width: EdgeInsets,    // 16B
    pub border_color: Color,         // 16B

    pub opacity_mode_sizing_border: [f32; 4], // 16B ([opacity, mode, sizing, border])

    pub uv_min: [f32; 2], // 8B
    pub uv_max: [f32; 2], // 8B

    pub gradient: LinearGradientInner, // 96B
    pub transform_origin: [f32; 2],    // 8B
    pub is_color_atlas_pad: [f32; 2],  // 8B (次が16B境界になるよう揃える)

    pub shadow_color: Color,     // 16B.
    pub shadow_params: [f32; 4], // 16B.

    pub border_lengths: EdgeInsets, // 16B

    pub outline_width: EdgeInsets,              // 16B.
    pub outline_color: Color,                   // 16B
    pub outline_lengths: EdgeInsets,            // 16B
    pub outline_offset_and_flags: [f32; 4],     // 16B (flags: [offset, flags, 0.0, 0.0])
    pub alpha_mode_y_flip_srgb_gamma: [f32; 4], // 16B ([alpha_mode, y_flip, srbg, gamma])
}
impl QuadInstance {
    pub const IDENTITY_MATRIX: [[f32; 4]; 3] = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    pub const MODE_DECORATION_THRESHOLD: f32 = -0.5;
    pub const MODE_LINEAR_GRADIENT: f32 = 1.0;
    pub const MODE_ATLAS: f32 = 2.0;
    pub const MODE_EXTERNAL_TEXTURE: f32 = 4.0;
    pub const MODE_FOUR_CORNER_GRADIENT: f32 = 5.0;
    pub const ATLAS_COLOR_EMOJI: f32 = 0.5;
    pub const ATLAS_TEXT_MASK: f32 = 1.5;

    #[inline]
    #[must_use]
    pub fn rect(&self) -> LayoutRect {
        self.rect
    }
    #[inline]
    #[must_use]
    pub fn width(&self) -> f32 {
        self.rect.width
    }
    #[inline]
    #[must_use]
    pub fn height(&self) -> f32 {
        self.rect.height
    }
    /// `(width, height)`
    #[inline]
    #[must_use]
    pub fn wh(&self) -> (f32, f32) {
        (self.width(), self.height())
    }
    #[inline]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.width() <= 0.0 || self.height() <= 0.0
    }
    #[inline]
    #[must_use]
    pub fn x(&self) -> f32 {
        self.rect.x
    }
    #[inline]
    #[must_use]
    pub fn y(&self) -> f32 {
        self.rect.y
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn xy(&self) -> (f32, f32) {
        (self.x(), self.y())
    }
    #[inline]
    #[must_use]
    pub fn half_w(&self) -> f32 {
        self.width() * 0.5
    }
    #[inline]
    #[must_use]
    pub fn half_h(&self) -> f32 {
        self.height() * 0.5
    }
    /// `(width, height)`
    #[inline]
    #[must_use]
    pub fn half_wh(&self) -> (f32, f32) {
        (self.half_w(), self.half_h())
    }
    #[inline]
    #[must_use]
    pub fn opacity(&self) -> f32 {
        self.opacity_mode_sizing_border[0].clamp(0.0, 1.0)
    }
    #[inline]
    #[must_use]
    pub fn box_sizing(&self) -> f32 {
        self.opacity_mode_sizing_border[2].clamp(0.0, 1.0)
    }
    #[inline]
    #[must_use]
    pub fn opacity_gamma(&self) -> f32 {
        self.alpha_mode_y_flip_srgb_gamma[3]
    }
    #[inline]
    #[must_use]
    pub fn srgb(&self) -> f32 {
        self.alpha_mode_y_flip_srgb_gamma[2]
    }
    #[inline]
    #[must_use]
    pub fn is_srgb(&self) -> bool {
        self.srgb() > 0.5
    }
    #[inline]
    #[must_use]
    pub fn y_flip(&self) -> f32 {
        self.alpha_mode_y_flip_srgb_gamma[1]
    }
    #[inline]
    #[must_use]
    pub fn is_y_flipped(&self) -> bool {
        self.y_flip() > 0.5
    }
    #[inline]
    #[must_use]
    pub fn alpha_mode(&self) -> f32 {
        self.alpha_mode_y_flip_srgb_gamma[0]
    }
    #[inline]
    #[must_use]
    pub fn mode(&self) -> f32 {
        self.opacity_mode_sizing_border[1]
    }
    #[inline]
    #[must_use]
    pub fn is_atlas(&self) -> bool {
        (self.mode() - Self::MODE_ATLAS).abs() < 0.1
    }
    #[inline]
    #[must_use]
    pub fn is_external_texture(&self) -> bool {
        (self.mode() - Self::MODE_EXTERNAL_TEXTURE).abs() < 0.1
    }
    #[inline]
    #[must_use]
    pub fn is_four_corner_grad(&self) -> bool {
        (self.mode() - Self::MODE_FOUR_CORNER_GRADIENT).abs() < 0.1
    }
    #[inline]
    #[must_use]
    pub fn is_linear_grad(&self) -> bool {
        (self.mode() - Self::MODE_LINEAR_GRADIENT).abs() < 0.1
    }
    #[inline]
    #[must_use]
    pub fn is_color_emoji(&self) -> bool {
        self.atlas_type() < QuadInstance::ATLAS_COLOR_EMOJI
    }
    #[inline]
    #[must_use]
    pub fn is_text_mask(&self) -> bool {
        let t = self.atlas_type();
        (Self::ATLAS_COLOR_EMOJI..Self::ATLAS_TEXT_MASK).contains(&t)
    }
    #[inline]
    #[must_use]
    pub fn has_radius(&self) -> bool {
        let radius = self.radius_byte();
        self.mode() >= Self::MODE_DECORATION_THRESHOLD && radius.iter().any(|&r| r > 0.0)
    }
    #[inline]
    #[must_use]
    pub fn has_rounded_corners(&self) -> bool {
        let r = self.radius_byte();
        r[0] > 0.0 || r[1] > 0.0 || r[2] > 0.0 || r[3] > 0.0
    }
    #[inline]
    #[must_use]
    pub fn outline_offset(&self) -> f32 {
        self.outline_offset_and_flags[0]
    }
    #[inline]
    #[must_use]
    #[expect(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    pub fn border_flags(&self) -> u32 {
        self.opacity_mode_sizing_border[3].max(0.0) as u32
    }
    #[inline]
    #[must_use]
    #[expect(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    pub fn outline_flags(&self) -> u32 {
        self.outline_offset_and_flags[1].max(0.0) as u32
    }

    #[inline]
    #[must_use]
    pub fn is_transparent(&self) -> bool {
        self.opacity().clamp(0.0, 1.0) <= 0.0
    }
    #[inline]
    #[must_use]
    pub fn is_culled(&self) -> bool {
        self.is_empty() || self.is_transparent()
    }
    #[inline]
    #[must_use]
    pub fn visible_opacity(&self) -> Option<f32> {
        let opacity = self.opacity().clamp(0.0, 1.0);
        (opacity > 0.0).then_some(opacity)
    }
    #[inline]
    #[must_use]
    pub fn effective_opacity(&self) -> Option<f32> {
        let raw_opacity = self.visible_opacity()?;
        let gamma = self.opacity_gamma();

        let opacity = if gamma > 0.0 && (gamma - 1.0).abs() > 1e-4 {
            raw_opacity.powf(gamma).clamp(0.0, 1.0)
        } else {
            raw_opacity
        };

        Some(opacity)
    }

    #[inline]
    #[must_use]
    pub fn atlas_type(&self) -> f32 {
        self.is_color_atlas_pad[0]
    }
    #[inline]
    #[must_use]
    pub fn atlas<'a>(&'a self, atlases: &'a Atlases) -> &'a TextureAtlas {
        if self.is_color_emoji() {
            &atlases.color_atlas
        } else if self.is_text_mask() {
            &atlases.mask_atlas
        } else {
            &atlases.user_atlas
        }
    }

    #[inline]
    #[must_use]
    pub fn uv_min_x(&self) -> f32 {
        self.uv_min[0]
    }
    #[inline]
    #[must_use]
    pub fn uv_min_y(&self) -> f32 {
        self.uv_min[1]
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn uv_min_xy(&self) -> (f32, f32) {
        (self.uv_min_x(), self.uv_min_y())
    }
    #[inline]
    #[must_use]
    pub fn uv_max_x(&self) -> f32 {
        self.uv_max[0]
    }
    #[inline]
    #[must_use]
    pub fn uv_max_y(&self) -> f32 {
        self.uv_max[1]
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn uv_max_xy(&self) -> (f32, f32) {
        (self.uv_max_x(), self.uv_max_y())
    }
    #[inline]
    #[must_use]
    pub fn uv_delta_x(&self) -> f32 {
        let uv_min_x = self.uv_min_x();
        self.uv_max_x() - uv_min_x
    }
    #[inline]
    #[must_use]
    pub fn uv_delta_y(&self) -> f32 {
        let uv_min_y = self.uv_min_y();
        self.uv_max_y() - uv_min_y
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn uv_delta_xy(&self) -> (f32, f32) {
        (self.uv_delta_x(), self.uv_delta_y())
    }
    #[inline]
    #[must_use]
    pub fn has_empty_uv(&self) -> bool {
        let (dx, dy) = self.uv_delta_xy();
        dx.abs() <= 1e-6 || dy.abs() <= 1e-6
    }

    #[inline]
    #[must_use]
    pub fn effective_alpha(&self) -> f32 {
        let opacity = self.opacity();
        let [_, _, _, a] = self.rgba();
        (a * opacity).clamp(0.0, 1.0)
    }
    #[inline]
    #[must_use]
    pub fn visible_alpha(&self) -> Option<f32> {
        let alpha = self.effective_alpha();
        (alpha > 0.0).then_some(alpha)
    }

    #[inline]
    #[must_use]
    pub fn grad_dx(&self) -> f32 {
        self.gradient.angle.sin()
    }
    #[inline]
    #[must_use]
    pub fn grad_dy(&self) -> f32 {
        -self.gradient.angle.cos()
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn grad_dxy(&self) -> (f32, f32) {
        (self.grad_dx(), self.grad_dy())
    }
    #[inline]
    #[must_use]
    pub fn grad_length(&self) -> f32 {
        let (w, h) = self.wh();
        let (dx, dy) = self.grad_dxy();
        (w * dx).abs() + (h * dy).abs()
    }
    #[inline]
    #[must_use]
    pub fn grad_origin_x(&self) -> f32 {
        self.gradient.origin[0] * self.width()
    }
    #[inline]
    #[must_use]
    pub fn grad_origin_y(&self) -> f32 {
        self.gradient.origin[1] * self.height()
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn grad_origin_xy(&self) -> (f32, f32) {
        (self.grad_origin_x(), self.grad_origin_y())
    }

    #[inline]
    #[must_use]
    pub fn max_radius(&self) -> f32 {
        self.half_w().min(self.half_h()).max(0.0)
    }
    #[inline]
    #[must_use]
    pub fn radius(&self) -> [f32; 4] {
        let raw_radii = self.radius_byte();
        let max_radius = self.max_radius();
        let r = |i: usize| raw_radii[i].min(max_radius).max(0.0);
        [r(0), r(1), r(2), r(3)]
    }

    #[inline]
    #[must_use]
    pub fn radius_byte(&self) -> [f32; 4] {
        self.corner_radius.byte_cast()
    }
    #[inline]
    #[must_use]
    pub fn border_lengths_byte(&self) -> [f32; 4] {
        self.border_lengths.byte_cast()
    }
    #[inline]
    #[must_use]
    pub fn outline_lengths_byte(&self) -> [f32; 4] {
        self.outline_lengths.byte_cast()
    }
    #[inline]
    #[must_use]
    pub fn border_width_byte(&self) -> [f32; 4] {
        self.border_width.byte_cast()
    }
    #[inline]
    #[must_use]
    pub fn outline_width_byte(&self) -> [f32; 4] {
        self.outline_width.byte_cast()
    }
    /// `[r, g, b]`
    #[inline]
    #[must_use]
    pub fn rgb(&self) -> [f32; 3] {
        let [r, g, b, _] = self.rgba();
        [r, g, b]
    }
    /// `[r, g, b, a]`
    #[inline]
    #[must_use]
    pub fn rgba(&self) -> [f32; 4] {
        self.color.byte_cast()
    }
    /// `[r, g, b, a]`
    #[inline]
    #[must_use]
    pub fn border_rgba(&self) -> [f32; 4] {
        self.border_color.byte_cast()
    }
    /// `[r, g, b, a]`
    #[inline]
    #[must_use]
    pub fn outline_rgba(&self) -> [f32; 4] {
        self.outline_color.byte_cast()
    }
    /// `[r, g, b, a]`
    #[inline]
    #[must_use]
    pub fn shadow_rgba(&self) -> [f32; 4] {
        self.shadow_color.byte_cast()
    }
    #[inline]
    #[must_use]
    pub fn raw_gradient(&self) -> RawLinearGradient {
        self.gradient.byte_cast()
    }

    #[inline]
    #[must_use]
    pub fn has_border(&self) -> bool {
        let b_color = self.border_rgba();
        b_color[3] > 0.0 && self.total_border_width() > 0.0
    }
    #[inline]
    #[must_use]
    pub fn has_outline(&self) -> bool {
        let o_color = self.outline_rgba();
        o_color[3] > 0.0 && self.total_outline_width() > 0.0
    }
    #[inline]
    #[must_use]
    pub fn has_stroke(&self) -> bool {
        self.has_border() || self.has_outline()
    }
    #[inline]
    #[must_use]
    pub fn has_shadow(&self) -> bool {
        let shadow_srgb = self.shadow_rgba();
        shadow_srgb[3] > 0.0
    }

    #[inline]
    #[must_use]
    pub fn transform_sx(&self) -> f32 {
        self.transform[0][0]
    }
    #[inline]
    #[must_use]
    pub fn transform_sy(&self) -> f32 {
        self.transform[1][1]
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn transform_sxy(&self) -> (f32, f32) {
        (self.transform_sx(), self.transform_sy())
    }
    #[inline]
    #[must_use]
    pub fn transform_kx(&self) -> f32 {
        self.transform[1][0]
    }
    #[inline]
    #[must_use]
    pub fn transform_ky(&self) -> f32 {
        self.transform[0][1]
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn transform_kxy(&self) -> (f32, f32) {
        (self.transform_kx(), self.transform_ky())
    }
    #[inline]
    #[must_use]
    pub fn transform_tx(&self) -> f32 {
        self.transform[2][0]
    }
    #[inline]
    #[must_use]
    pub fn transform_ty(&self) -> f32 {
        self.transform[2][1]
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn transform_txy(&self) -> (f32, f32) {
        (self.transform_tx(), self.transform_ty())
    }
    #[inline]
    #[must_use]
    pub fn local_tx(&self) -> f32 {
        let sx = self.transform_sx();
        let kx = self.transform_kx();
        let m_tx = self.transform_tx();
        let (ox, oy) = self.origin_xy();
        ox - (sx * ox + kx * oy) + m_tx
    }
    #[inline]
    #[must_use]
    pub fn local_ty(&self) -> f32 {
        let ky = self.transform_ky();
        let sy = self.transform_sy();
        let m_ty = self.transform_ty();
        let (ox, oy) = self.origin_xy();
        oy - (ky * ox + sy * oy) + m_ty
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn local_txy(&self) -> (f32, f32) {
        (self.local_tx(), self.local_ty())
    }
    #[inline]
    #[must_use]
    pub fn tx(&self) -> f32 {
        self.x() + self.local_tx()
    }
    #[inline]
    #[must_use]
    pub fn ty(&self) -> f32 {
        self.y() + self.local_ty()
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn txy(&self) -> (f32, f32) {
        (self.tx(), self.ty())
    }
    #[inline]
    #[must_use]
    pub fn transform_determinant(&self) -> f32 {
        self.transform_sx() * self.transform_sy() - self.transform_kx() * self.transform_ky()
    }
    #[inline]
    #[must_use]
    pub fn non_zero_determinant(&self) -> Option<f32> {
        let det = self.transform_determinant();
        (det.abs() > f32::EPSILON).then_some(det)
    }
    #[inline]
    #[must_use]
    #[expect(clippy::float_cmp)]
    pub fn is_identity_transform(&self) -> bool {
        let t = self.transform;
        t[0][1] == 0.0
            && t[1][0] == 0.0
            && t[0][0] == 1.0
            && t[1][1] == 1.0
            && t[2][0] == 0.0
            && t[2][1] == 0.0
    }
    #[inline]
    #[must_use]
    pub fn origin_x(&self) -> f32 {
        self.transform_origin[0] * self.width()
    }
    #[inline]
    #[must_use]
    pub fn origin_y(&self) -> f32 {
        self.transform_origin[1] * self.height()
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn origin_xy(&self) -> (f32, f32) {
        (self.origin_x(), self.origin_y())
    }

    #[inline]
    #[must_use]
    pub fn shadow_offset_x(&self) -> f32 {
        self.shadow_params[0]
    }
    #[inline]
    #[must_use]
    pub fn shadow_offset_y(&self) -> f32 {
        self.shadow_params[1]
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn shadow_offset_xy(&self) -> (f32, f32) {
        (self.shadow_offset_x(), self.shadow_offset_y())
    }
    #[inline]
    #[must_use]
    pub fn shadow_blur(&self) -> f32 {
        self.shadow_params[2]
    }
    #[inline]
    #[must_use]
    pub fn shadow_spread(&self) -> f32 {
        self.shadow_params[3]
    }
    #[inline]
    #[must_use]
    pub fn shadow_cx(&self, local_cx: f32) -> f32 {
        local_cx - self.shadow_offset_x()
    }
    #[inline]
    #[must_use]
    pub fn shadow_cy(&self, local_cy: f32) -> f32 {
        local_cy - self.shadow_offset_y()
    }
    /// `(x, y)`
    #[inline]
    #[must_use]
    pub fn shadow_cxy(&self, local_cx: f32, local_cy: f32) -> (f32, f32) {
        (self.shadow_cx(local_cx), self.shadow_cy(local_cy))
    }
    #[inline]
    #[must_use]
    pub fn shadow_bw(&self) -> f32 {
        self.half_w() + self.shadow_spread()
    }
    #[inline]
    #[must_use]
    pub fn shadow_bh(&self) -> f32 {
        self.half_h() + self.shadow_spread()
    }
    /// `(width, height)`
    #[inline]
    #[must_use]
    pub fn shadow_bwh(&self) -> (f32, f32) {
        (self.shadow_bw(), self.shadow_bh())
    }
    #[inline]
    #[must_use]
    pub fn shadow_radius(&self) -> [f32; 4] {
        let s = self.shadow_spread();
        let r = self.radius();
        [r[0] + s, r[1] + s, r[2] + s, r[3] + s]
    }
    #[inline]
    #[must_use]
    pub fn shadow_margin(&self) -> f32 {
        let off_x = self.shadow_offset_x().abs();
        let off_y = self.shadow_offset_y().abs();
        let blur = self.shadow_blur().max(0.0);
        let spread = self.shadow_spread().max(0.0);
        // smoothstep(-blur, blur, ...) は dist >= blur で厳密に 0 になるため blur + 1.5 で十分
        spread + blur + off_x.max(off_y) + 1.5
    }

    #[inline]
    #[must_use]
    pub fn total_border_width(&self) -> f32 {
        let b_width = self.border_width_byte();
        b_width[0] + b_width[1] + b_width[2] + b_width[3]
    }
    #[inline]
    #[must_use]
    pub fn total_outline_width(&self) -> f32 {
        let o_width = self.outline_width_byte();
        o_width[0] + o_width[1] + o_width[2] + o_width[3]
    }
    #[inline]
    #[must_use]
    pub fn max_outline_width(&self) -> f32 {
        let o_width = self.outline_width_byte();
        o_width[0].max(o_width[1]).max(o_width[2]).max(o_width[3])
    }
    #[inline]
    #[must_use]
    pub fn outline_margin(&self) -> f32 {
        let max_o_width = self.max_outline_width();
        let o_offset = self.outline_offset();
        max_o_width + o_offset.max(0.0)
    }

    #[inline]
    #[must_use]
    pub fn sdf_margin(&self) -> f32 {
        let mut margin = 0.0_f32;
        if self.has_shadow() {
            margin = margin.max(self.shadow_margin());
        }
        if self.has_outline() {
            margin = margin.max(self.outline_margin());
        }
        margin
    }
}

impl Default for QuadInstance {
    fn default() -> Self {
        Self {
            rect: LayoutRect::default(),
            transform: QuadInstance::IDENTITY_MATRIX,
            transform_origin: [0.5, 0.5],
            color: Color::default(),
            corner_radius: CornerRadius::default(),
            border_width: EdgeInsets::default(),
            border_color: Color::default(),
            opacity_mode_sizing_border: [1.0, 0.0, 0.0, 0.0],
            uv_min: [0.0; 2],
            uv_max: [0.0; 2],
            gradient: LinearGradientInner::default(),
            is_color_atlas_pad: [0.0; 2],
            shadow_color: Color::default(),
            shadow_params: [0.0; 4],
            border_lengths: EdgeInsets::default(),
            outline_width: EdgeInsets::default(),
            outline_color: Color::default(),
            outline_lengths: EdgeInsets::default(),
            outline_offset_and_flags: [0.0; 4],
            alpha_mode_y_flip_srgb_gamma: [0.0; 4],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchType {
    Normal,
    Punchout,
}

/// A group of instances that can be drawn within the same clip range
#[derive(Debug, Clone, PartialEq)]
pub struct DrawBatch {
    pub scissor_rect: LayoutRect,
    // フラットバッファ上のインデックス範囲
    pub instance_offset: usize,
    pub instance_count: usize,
    pub batch_type: BatchType,
}

#[derive(Debug)]
pub enum RenderQueue<'a> {
    Gpu(&'a wgpu::Queue),
    Cpu,
}

#[derive(Debug)]
pub struct RendererView<'a> {
    pub render_data: &'a mut RenderData,
    pub atlases: &'a mut Atlases,
    pub queue: &'a RenderQueue<'a>,
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct RenderData {
    pub batches: Vec<DrawBatch>,
    // 1フレーム分の全インスタンス
    pub instances: Vec<QuadInstance>,
    pub entity_ids: Vec<Entity>,
}

impl RenderData {
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        Self {
            batches: Vec::new(),
            instances: Vec::new(),
            entity_ids: Vec::new(),
        }
    }
    #[inline]
    pub fn clear(&mut self) {
        self.batches.clear();
        self.instances.clear();
        self.entity_ids.clear();
    }
    #[inline]
    pub fn push(&mut self, id: Entity, instance: QuadInstance) {
        self.instances.push(instance);
        self.entity_ids.push(id);
    }
}

#[expect(clippy::field_reassign_with_default, clippy::unwrap_used)]
#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::FRAC_PI_2;

    const EPS: f32 = 1e-5;

    fn assert_approx(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() <= EPS,
            "expected {expected}, got {actual}"
        );
    }

    fn assert_approx_4(actual: [f32; 4], expected: [f32; 4]) {
        for i in 0..4 {
            assert!(
                (actual[i] - expected[i]).abs() <= EPS,
                "index {i}: expected {}, got {}",
                expected[i],
                actual[i]
            );
        }
    }

    #[test]
    fn default_values_and_identity_transform() {
        let inst = QuadInstance::default();

        assert!(inst.is_identity_transform());
        assert_approx(inst.opacity(), 1.0);
        assert!(!inst.is_transparent());
        assert!(inst.is_empty());
        assert!(inst.is_culled());
        assert_approx(inst.sdf_margin(), 0.0);

        let mut modified = inst;
        modified.transform[2][0] = 10.0;
        assert!(!modified.is_identity_transform());
    }

    #[test]
    fn rect_and_dimensions() {
        let mut inst = QuadInstance::default();
        inst.rect = LayoutRect::new(10.0, 20.0, 100.0, 50.0);

        assert_approx(inst.x(), 10.0);
        assert_approx(inst.y(), 20.0);
        assert_eq!(inst.xy(), (10.0, 20.0));
        assert_approx(inst.width(), 100.0);
        assert_approx(inst.height(), 50.0);
        assert_eq!(inst.wh(), (100.0, 50.0));
        assert_approx(inst.half_w(), 50.0);
        assert_approx(inst.half_h(), 25.0);
        assert_eq!(inst.half_wh(), (50.0, 25.0));
        assert!(!inst.is_empty());

        inst.rect = LayoutRect::new(0.0, 0.0, 0.0, 50.0);
        assert!(inst.is_empty());

        inst.rect = LayoutRect::new(0.0, 0.0, 50.0, -1.0);
        assert!(inst.is_empty());
    }

    #[test]
    fn opacity_alpha_and_gamma() {
        let mut inst = QuadInstance::default();
        inst.rect = LayoutRect::new(0.0, 0.0, 10.0, 10.0);
        inst.color = Color::rgba_f32(0.2, 0.4, 0.6, 0.5);

        // クランプ確認
        inst.opacity_mode_sizing_border[0] = 1.5;
        assert_approx(inst.opacity(), 1.0);
        assert_approx(inst.effective_alpha(), 0.5);
        assert!(inst.visible_alpha().is_some());

        inst.opacity_mode_sizing_border[0] = -0.2;
        assert_approx(inst.opacity(), 0.0);
        assert!(inst.is_transparent());
        assert!(inst.is_culled());
        assert!(inst.visible_opacity().is_none());
        assert!(inst.effective_opacity().is_none());
        assert!(inst.visible_alpha().is_none());

        // gamma 補正 (gamma = 2.0 -> 0.5^2 = 0.25)
        inst.opacity_mode_sizing_border[0] = 0.5;
        inst.alpha_mode_y_flip_srgb_gamma[3] = 2.0;
        assert_approx(inst.effective_opacity().unwrap(), 0.25);

        // gamma == 1.0 や <= 0.0 では生値をそのまま返す
        inst.alpha_mode_y_flip_srgb_gamma[3] = 1.0;
        assert_approx(inst.effective_opacity().unwrap(), 0.5);

        inst.alpha_mode_y_flip_srgb_gamma[3] = 0.0;
        assert_approx(inst.effective_opacity().unwrap(), 0.5);

        // color の alpha が 0 なら effective_alpha も 0 になり visible_alpha は None
        inst.color = Color::rgba_f32(1.0, 1.0, 1.0, 0.0);
        assert_approx(inst.effective_alpha(), 0.0);
        assert!(inst.visible_alpha().is_none());
    }

    #[test]
    fn modes_and_flags() {
        let mut inst = QuadInstance::default();

        // srgb / y_flip
        inst.alpha_mode_y_flip_srgb_gamma[1] = 1.0;
        inst.alpha_mode_y_flip_srgb_gamma[2] = 1.0;
        assert!(inst.is_y_flipped());
        assert!(inst.is_srgb());

        inst.alpha_mode_y_flip_srgb_gamma[1] = 0.4;
        inst.alpha_mode_y_flip_srgb_gamma[2] = 0.5;
        assert!(!inst.is_y_flipped());
        assert!(!inst.is_srgb());

        // mode 判定
        inst.opacity_mode_sizing_border[1] = QuadInstance::MODE_LINEAR_GRADIENT;
        assert!(inst.is_linear_grad());
        assert!(!inst.is_atlas());

        inst.opacity_mode_sizing_border[1] = QuadInstance::MODE_ATLAS;
        assert!(inst.is_atlas());

        inst.opacity_mode_sizing_border[1] = QuadInstance::MODE_EXTERNAL_TEXTURE;
        assert!(inst.is_external_texture());

        inst.opacity_mode_sizing_border[1] = QuadInstance::MODE_FOUR_CORNER_GRADIENT;
        assert!(inst.is_four_corner_grad());

        // atlas_type 境界値 (0.5, 1.5)
        inst.is_color_atlas_pad[0] = 0.0;
        assert!(inst.is_color_emoji());
        assert!(!inst.is_text_mask());

        inst.is_color_atlas_pad[0] = 0.5;
        assert!(!inst.is_color_emoji());
        assert!(inst.is_text_mask());

        inst.is_color_atlas_pad[0] = 1.5;
        assert!(!inst.is_color_emoji());
        assert!(!inst.is_text_mask());

        // border_flags / outline_flags
        inst.opacity_mode_sizing_border[3] = 5.9;
        inst.outline_offset_and_flags[1] = -3.0;
        assert_eq!(inst.border_flags(), 5);
        assert_eq!(inst.outline_flags(), 0);
    }

    #[test]
    fn uv_coordinates_and_empty_check() {
        let mut inst = QuadInstance::default();
        inst.uv_min = [0.25, 0.5];
        inst.uv_max = [0.75, 0.25]; // V方向が反転

        assert_eq!(inst.uv_min_xy(), (0.25, 0.5));
        assert_eq!(inst.uv_max_xy(), (0.75, 0.25));
        assert_approx(inst.uv_delta_x(), 0.5);
        assert_approx(inst.uv_delta_y(), -0.25);
        assert!(!inst.has_empty_uv());

        // 極小値・ゼロは空とみなす
        inst.uv_max = [0.25 + 1e-7, 0.25];
        assert!(inst.has_empty_uv());
    }

    #[test]
    fn corner_radius_clamping_and_flags() {
        let mut inst = QuadInstance::default();
        inst.rect = LayoutRect::new(0.0, 0.0, 100.0, 40.0); // max_radius = 20.0
        inst.corner_radius = CornerRadius::radius(10.0, 30.0, -5.0, 20.0);

        assert_approx(inst.max_radius(), 20.0);
        assert_approx_4(inst.radius(), [10.0, 20.0, 0.0, 20.0]);
        assert!(inst.has_rounded_corners());
        assert!(inst.has_radius());

        // mode が MODE_DECORATION_THRESHOLD 未満なら has_radius は false
        inst.opacity_mode_sizing_border[1] = -1.0;
        assert!(!inst.has_radius());
        assert!(inst.has_rounded_corners());

        // 負のサイズでは max_radius が 0 になる
        inst.rect = LayoutRect::new(0.0, 0.0, -10.0, 40.0);
        assert_approx(inst.max_radius(), 0.0);
    }

    #[test]
    fn gradient_calculations() {
        let mut inst = QuadInstance::default();
        inst.rect = LayoutRect::new(0.0, 0.0, 100.0, 200.0);
        inst.gradient.angle = FRAC_PI_2; // 90度 -> dx=1, dy=0
        inst.gradient.origin = [0.5, 0.25];

        assert_approx(inst.grad_dx(), 1.0);
        assert_approx(inst.grad_dy(), 0.0);
        assert_approx(inst.grad_length(), 100.0);
        assert_approx(inst.grad_origin_x(), 50.0);
        assert_approx(inst.grad_origin_y(), 50.0);
    }

    #[test]
    fn border_outline_shadow_and_sdf_margin() {
        let mut inst = QuadInstance::default();
        inst.rect = LayoutRect::new(0.0, 0.0, 100.0, 60.0);
        inst.corner_radius = CornerRadius::radius(4.0, 8.0, 12.0, 16.0);

        // 初期状態は何もなし
        assert!(!inst.has_border());
        assert!(!inst.has_outline());
        assert!(!inst.has_stroke());
        assert!(!inst.has_shadow());
        assert_approx(inst.sdf_margin(), 0.0);

        // Border (alpha > 0 かつ width > 0)
        inst.border_color = Color::rgba_f32(1.0, 0.0, 0.0, 1.0);
        inst.border_width = EdgeInsets::px(1.0, 2.0, 3.0, 4.0);
        assert!(inst.has_border());
        assert!(inst.has_stroke());
        assert_approx(inst.total_border_width(), 10.0);

        // Outline
        inst.outline_color = Color::rgba_f32(0.0, 1.0, 0.0, 0.5);
        inst.outline_width = EdgeInsets::px(2.0, 6.0, 2.0, 4.0);
        inst.outline_offset_and_flags[0] = 3.0;
        assert!(inst.has_outline());
        assert_approx(inst.total_outline_width(), 14.0);
        assert_approx(inst.max_outline_width(), 6.0);
        assert_approx(inst.outline_margin(), 9.0); // 6.0 + 3.0
        assert_approx(inst.sdf_margin(), 9.0);

        // 負の outline_offset は 0 として扱われる
        inst.outline_offset_and_flags[0] = -4.0;
        assert_approx(inst.outline_margin(), 6.0);

        // Shadow (outline より大きい場合、大きい方が選ばれる)
        inst.shadow_color = Color::rgba_f32(0.0, 0.0, 0.0, 0.5);
        inst.shadow_params = [3.0, -5.0, 10.0, 2.0]; // off_x=3, off_y=-5, blur=10, spread=2
        assert!(inst.has_shadow());
        assert_approx(inst.shadow_cx(50.0), 47.0);
        assert_approx(inst.shadow_cy(30.0), 35.0);
        assert_approx(inst.shadow_bw(), 52.0); // 50 + 2
        assert_approx(inst.shadow_bh(), 32.0); // 30 + 2
        assert_approx_4(inst.shadow_radius(), [6.0, 10.0, 14.0, 18.0]);
        // spread(2) + blur(10) + max(|3|, |-5|)(5) + 1.5 = 18.5
        assert_approx(inst.shadow_margin(), 18.5);
        assert_approx(inst.sdf_margin(), 18.5);

        // Outline の方が大きい場合は Outline 側が選ばれる
        inst.outline_offset_and_flags[0] = 20.0; // outline_margin = 26.0
        assert_approx(inst.sdf_margin(), 26.0);
    }

    #[test]
    fn transform_origin_and_determinant() {
        let mut inst = QuadInstance::default();
        inst.rect = LayoutRect::new(10.0, 20.0, 100.0, 50.0);
        // transform_origin = [0.5, 0.5] -> origin = (50.0, 25.0)
        // 中心基準で2倍拡大 + (5, -5) 平行移動
        inst.transform = [
            [2.0, 0.0, 0.0, 0.0],
            [0.0, 2.0, 0.0, 0.0],
            [5.0, -5.0, 1.0, 0.0],
        ];

        assert_approx(inst.origin_x(), 50.0);
        assert_approx(inst.origin_y(), 25.0);
        // local_tx = 50 - 2 * 50 + 5 = -45
        // local_ty = 25 - 2 * 25 - 5 = -30
        assert_approx(inst.local_tx(), -45.0);
        assert_approx(inst.local_ty(), -30.0);
        assert_approx(inst.tx(), -35.0); // 10 + (-45)
        assert_approx(inst.ty(), -10.0); // 20 + (-30)

        assert_approx(inst.transform_determinant(), 4.0);
        assert_approx(inst.non_zero_determinant().unwrap(), 4.0);

        // 縮退行列 (det == 0)
        inst.transform = [
            [1.0, 2.0, 0.0, 0.0],
            [2.0, 4.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
        ];
        assert_approx(inst.transform_determinant(), 0.0);
        assert!(inst.non_zero_determinant().is_none());
    }

    #[test]
    fn render_data_operations() {
        let mut data = RenderData::new();
        assert_eq!(data.batches, [] as [DrawBatch; 0]);
        assert_eq!(data.instances, [] as [QuadInstance; 0]);
        assert_eq!(data.entity_ids, [] as [Entity; 0]);

        let e1 = Entity::dummy();
        let e2 = Entity::dummy();

        let mut inst1 = QuadInstance::default();
        inst1.rect = LayoutRect::new(0.0, 0.0, 50.0, 50.0);

        let mut inst2 = QuadInstance::default();
        inst2.rect = LayoutRect::new(10.0, 20.0, 100.0, 80.0);

        data.push(e1, inst1);
        data.push(e2, inst2);

        assert_eq!(data.instances.len(), 2);
        assert_eq!(data.entity_ids.len(), 2);
        assert_eq!(data.instances[0], inst1);
        assert_eq!(data.instances[1], inst2);
        assert_eq!(data.entity_ids[0], e1);
        assert_eq!(data.entity_ids[1], e2);

        data.batches.push(DrawBatch {
            scissor_rect: LayoutRect::new(0.0, 0.0, 100.0, 100.0),
            instance_offset: 0,
            instance_count: 2,
            batch_type: BatchType::Normal,
        });

        data.clear();
        assert_eq!(data.batches, [] as [DrawBatch; 0]);
        assert_eq!(data.instances, [] as [QuadInstance; 0]);
        assert_eq!(data.entity_ids, [] as [Entity; 0]);
    }
}
