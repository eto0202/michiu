use michiu_view::ViewMut;

use crate::{LayoutRect, LayoutSize, WindowIsResized, WindowLastSize, WindowStore};

impl WindowStore {
    #[inline]
    pub(crate) fn window_resized(
        window_size: LayoutSize,
        target: ViewMut<(WindowLastSize, WindowIsResized)>,
    ) {
        let (win_last_size, win_is_resized) = target.unpack();
        let window_resized = win_last_size.replace(window_size) != Some(window_size);
        win_is_resized.0 = window_resized;
    }
    /// 与えられたコンテナ矩形の、現在のウィンドウ領域において実際に画面上に見えている物理的な可視サイズを算出
    #[inline]
    pub(crate) fn calc_visible_size(
        container_rect: LayoutRect,
        win_last_size: WindowLastSize,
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
}
