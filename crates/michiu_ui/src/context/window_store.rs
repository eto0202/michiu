use crate::{Entity, LayoutRect, LayoutSize};
use michiu_view::{DodStore, dod_cols};
use windows::Win32::UI::Input::Ime::HIMC;

dod_cols! {
    #[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
    pub WindowScaleFactor(pub f32);

    #[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
    pub IsWindowResized(pub bool);

    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    pub LastWindowSize(pub Option<LayoutSize>);

    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    pub DefaultWindowHimc(pub Option<HIMC>);

    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    pub WindowVisibilityMargin(pub Option<LayoutSize>);
}

#[derive(Clone, DodStore)]
pub struct WindowStore {
    pub(crate) win_scale_factor: WindowScaleFactor,
    pub(crate) win_is_resized: IsWindowResized,
    pub(crate) win_last_size: LastWindowSize,
    pub(crate) win_default_himc: DefaultWindowHimc,
    pub(crate) win_visibility_margin: WindowVisibilityMargin,
}

impl Default for WindowStore {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            win_scale_factor: 1.0.into(),
            win_is_resized: false.into(),
            win_last_size: None.into(),
            win_default_himc: None.into(),
            win_visibility_margin: Some(LayoutSize::all(200.0)).into(),
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.win_scale_factor.0 = 1.0;
        self.win_is_resized.0 = false;
        self.win_last_size.0 = None;
        self.win_default_himc.0 = None;
    }

    #[expect(clippy::unused_self)]
    #[inline]
    pub(crate) fn despawn(&mut self, _id: Entity) {}
}

impl WindowStore {
    /// 与えられたコンテナ矩形の、現在のウィンドウ領域において実際に画面上に見えている物理的な可視サイズを算出
    #[inline]
    pub(crate) fn calc_visible_size(
        container_rect: LayoutRect,
        win_last_size: Option<LayoutSize>,
    ) -> LayoutSize {
        let window_size = win_last_size.unwrap_or_default();

        // 幅または高さにおける可視領域の長さを計算
        let calc_visible_len = |pos: f32, size: f32, max_dim: f32| -> f32 {
            if max_dim > 0.0 {
                let start = pos.max(0.0);
                let end = (pos + size).min(max_dim);
                (end - start).max(0.0)
            } else {
                size
            }
        };

        let width = calc_visible_len(container_rect.x, container_rect.width, window_size.width);
        let height = calc_visible_len(container_rect.y, container_rect.height, window_size.height);

        LayoutSize::new(width, height)
    }

    #[inline]
    #[must_use]
    pub fn scale_factor(&self) -> f32 {
        self.win_scale_factor.0
    }
    #[inline]
    #[must_use]
    pub fn default_himc(&self) -> Option<HIMC> {
        self.win_default_himc.0
    }
    #[inline]
    #[must_use]
    pub fn is_resized(&self) -> bool {
        self.win_is_resized.0
    }
    #[inline]
    #[must_use]
    pub fn last_size(&self) -> Option<LayoutSize> {
        self.win_last_size.0
    }

    #[inline]
    pub fn scale_factor_mut(&mut self) -> &mut f32 {
        &mut self.win_scale_factor
    }
    #[inline]
    pub fn default_himc_mut(&mut self) -> &mut Option<HIMC> {
        &mut self.win_default_himc
    }
    #[inline]
    pub fn is_resized_mut(&mut self) -> &mut bool {
        &mut self.win_is_resized
    }
    #[inline]
    pub fn last_size_mut(&mut self) -> &mut Option<LayoutSize> {
        &mut self.win_last_size
    }
}

#[cfg(test)]
mod tests {}
