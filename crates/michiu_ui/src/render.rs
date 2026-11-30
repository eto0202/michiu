use crate::{Atlases, Color, CornerRadius, EdgeInsets, Entity, LayoutRect, LinearGradientInner};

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
    #[inline]
    #[must_use]
    pub fn opacity(&self) -> f32 {
        self.opacity_mode_sizing_border[0].clamp(0.0, 1.0)
    }
    #[inline]
    #[must_use]
    pub fn opacity_gamma(&self) -> f32 {
        self.alpha_mode_y_flip_srgb_gamma[3]
    }
    #[inline]
    #[must_use]
    pub fn y_flip(&self) -> f32 {
        self.alpha_mode_y_flip_srgb_gamma[1]
    }
    #[inline]
    #[must_use]
    pub fn mode(&self) -> f32 {
        self.opacity_mode_sizing_border[1]
    }
    #[inline]
    #[must_use]
    pub fn outline_offset(&self) -> f32 {
        self.outline_offset_and_flags[0]
    }
    #[inline]
    #[must_use]
    #[expect(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
    pub fn flags(&self) -> u32 {
        self.opacity_mode_sizing_border[3].max(0.0) as u32
    }
    #[inline]
    #[must_use]
    pub fn is_transparent(&self) -> bool {
        self.opacity().clamp(0.0, 1.0) <= 0.0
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
    pub fn uv_min_x(&self) -> f32 {
        self.uv_min[0]
    }
    #[inline]
    #[must_use]
    pub fn uv_min_y(&self) -> f32 {
        self.uv_min[1]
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
    #[inline]
    #[must_use]
    pub fn has_empty_uv(&self) -> bool {
        let dx = self.uv_delta_x();
        let dy = self.uv_delta_y();
        dx.abs() <= 1e-6 || dy.abs() <= 1e-6
    }

    #[inline]
    #[must_use]
    pub fn effective_alpha(&self) -> f32 {
        let opacity = self.opacity();
        let [_, _, _, a] = self.color.byte_cast();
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
    #[inline]
    #[must_use]
    pub fn grad_length(&self) -> f32 {
        let w = self.width();
        let h = self.height();
        let dx = self.grad_dx();
        let dy = self.grad_dy();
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

    #[inline]
    #[must_use]
    pub fn max_radius(&self) -> f32 {
        self.half_w().min(self.half_h()).max(0.0)
    }
    #[inline]
    #[must_use]
    pub fn radius(&self) -> [f32; 4] {
        let raw_radii = self.corner_radius.byte_cast();
        let max_radius = self.max_radius();
        let r = |i: usize| raw_radii[i].min(max_radius).max(0.0);
        [r(0), r(1), r(2), r(3)]
    }

    #[inline]
    #[must_use]
    pub fn has_border(&self) -> bool {
        let b_width = self.border_width.byte_cast();
        let b_color = self.border_color.byte_cast();
        b_color[3] > 0.0 && (b_width[0] + b_width[1] + b_width[2] + b_width[3]) > 0.0
    }
    #[inline]
    #[must_use]
    pub fn has_outline(&self) -> bool {
        let o_width = self.outline_width.byte_cast();
        let o_color = self.outline_color.byte_cast();
        o_color[3] > 0.0 && (o_width[0] + o_width[1] + o_width[2] + o_width[3]) > 0.0
    }
    #[inline]
    #[must_use]
    pub fn has_shadow(&self) -> bool {
        let shadow_srgb = self.shadow_color.byte_cast();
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
    #[inline]
    #[must_use]
    pub fn local_tx(&self) -> f32 {
        let sx = self.transform_sx();
        let kx = self.transform_kx();
        let m_tx = self.transform_tx();
        let ox = self.origin_x();
        let oy = self.origin_y();
        ox - (sx * ox + kx * oy) + m_tx
    }
    #[inline]
    #[must_use]
    pub fn local_ty(&self) -> f32 {
        let ky = self.transform_ky();
        let sy = self.transform_sy();
        let m_ty = self.transform_ty();
        let ox = self.origin_x();
        let oy = self.origin_y();
        oy - (ky * ox + sy * oy) + m_ty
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
    #[inline]
    #[must_use]
    pub fn shadow_radius(&self) -> [f32; 4] {
        let calc = |i: usize| self.radius()[i] + self.shadow_spread();
        [calc(0), calc(1), calc(2), calc(3)]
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
        let b_width = self.border_width.byte_cast();
        b_width[0] + b_width[1] + b_width[2] + b_width[3]
    }
    #[inline]
    #[must_use]
    pub fn total_outline_width(&self) -> f32 {
        let o_width = self.outline_width.byte_cast();
        o_width[0] + o_width[1] + o_width[2] + o_width[3]
    }
    #[inline]
    #[must_use]
    pub fn max_outline_width(&self) -> f32 {
        let o_width = self.outline_width.byte_cast();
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

        let s_color = self.shadow_color.byte_cast();
        if s_color[3] > 0.0 {
            margin = self.shadow_margin();
        }

        let o_color = self.outline_color.byte_cast();
        let total_o_width = self.total_outline_width();
        if o_color[3] > 0.0 && total_o_width > 0.0 {
            margin = self.outline_margin();
        }

        margin
    }
}

impl Default for QuadInstance {
    fn default() -> Self {
        Self {
            rect: LayoutRect::ZERO,
            transform: [[0.0; 4]; 3],
            transform_origin: [0.5, 0.5],
            color: Color::TRANSPARENT,
            corner_radius: CornerRadius::ZERO,
            border_width: EdgeInsets::ZERO,
            border_color: Color::TRANSPARENT,
            opacity_mode_sizing_border: [1.0, 0.0, 0.0, 0.0],
            uv_min: [0.0; 2],
            uv_max: [0.0; 2],
            gradient: LinearGradientInner::default(),
            is_color_atlas_pad: [0.0; 2],
            shadow_color: Color::TRANSPARENT,
            shadow_params: [0.0; 4],
            border_lengths: EdgeInsets::ZERO,
            outline_width: EdgeInsets::ZERO,
            outline_color: Color::TRANSPARENT,
            outline_lengths: EdgeInsets::ZERO,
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

/// 同じクリップ範囲で描画できるインスタンスの塊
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
