use crate::{Entity, LayoutSize};
use michiu_view::{ViewStore, view_cols};
use windows::Win32::UI::Input::Ime::HIMC;

mod system;

view_cols! {
    #[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
    pub WindowScaleFactor(pub f32);

    #[derive(Debug, Clone, Copy, Default, PartialEq, PartialOrd)]
    pub WindowIsResized(pub bool);

    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    pub WindowLastSize(pub Option<LayoutSize>);

    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    pub WindowDefaultHimc(pub Option<HIMC>);

    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    pub WindowVisibilityMargin(pub Option<LayoutSize>);
}

#[derive(Clone, ViewStore)]
pub struct WindowStore {
    pub(crate) win_scale_factor: WindowScaleFactor,
    pub(crate) win_is_resized: WindowIsResized,
    pub(crate) win_last_size: WindowLastSize,
    pub(crate) win_default_himc: WindowDefaultHimc,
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
