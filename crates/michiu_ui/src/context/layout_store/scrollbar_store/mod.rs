use crate::{CapacityConfig, Entity, LayoutPoint, Modifier, define_sparse_secondary};
use michiu_view::ViewStore;
use slotmap::SparseSecondaryMap;

mod system;

define_sparse_secondary!(pub struct ScrollbarStylesSparse(ScrollBarState));

#[derive(ViewStore)]
pub(crate) struct ScrollbarStore {
    pub(crate) bar_styles: ScrollbarStylesSparse,
}

impl Default for ScrollbarStore {
    fn default() -> Self {
        Self::new()
    }
}

impl ScrollbarStore {
    #[must_use]
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            bar_styles: ScrollbarStylesSparse(SparseSecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            bar_styles: ScrollbarStylesSparse(SparseSecondaryMap::with_capacity(c.bar_styles)),
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.bar_styles.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.bar_styles.remove(id);
    }
}

/// スクロールバーを表示する配置モード
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollbarMode {
    /// コンテンツの横/下にレイアウト領域を確保して配置（コンテンツが狭まる）
    Layout,
    /// コンテンツの最前面に重ねて配置（コンテンツ領域を侵食しない）
    #[default]
    Overlay,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollbarDisplay {
    None,
    Always,
    #[default]
    Auto,
    Transient,
}

/// スクロールコンテナが保持するスタイリング設定
#[derive(Debug, Clone)]
pub struct ScrollbarStyle {
    /// スクロールバーの太さ（縦スクロールバー時は幅、横スクロールバー時は高さ）
    pub width: f32,
    /// 表示
    pub display: ScrollbarDisplay,
    /// スクロールバーの表示モード
    pub mode: ScrollbarMode,
    /// 縦スクロールバー（Y軸）のトラック（レール）部分のスタイル
    pub v_track: Option<Modifier>,
    /// 縦スクロールバー（Y軸）のサム（つまみ）部分のスタイル
    pub v_thumb: Option<Modifier>,
    /// 横スクロールバー（X軸）のトラック（レール）部分のスタイル
    pub h_track: Option<Modifier>,
    /// 横スクロールバー（X軸）のサム（つまみ）部分のスタイル
    pub h_thumb: Option<Modifier>,
}

impl Default for ScrollbarStyle {
    fn default() -> Self {
        Self {
            width: 10.0,
            display: ScrollbarDisplay::Auto,
            mode: ScrollbarMode::Overlay,
            v_track: None,
            v_thumb: None,
            h_track: None,
            h_thumb: None,
        }
    }
}

impl ScrollbarStyle {
    #[must_use]
    pub fn new(width: f32) -> Self {
        Self {
            width,
            display: ScrollbarDisplay::Auto,
            mode: ScrollbarMode::Overlay,
            v_track: None,
            v_thumb: None,
            h_track: None,
            h_thumb: None,
        }
    }

    #[must_use]
    pub fn mode(mut self, mode: ScrollbarMode) -> Self {
        self.mode = mode;
        self
    }

    #[must_use]
    pub fn display(mut self, display: ScrollbarDisplay) -> Self {
        self.display = display;
        self
    }

    #[must_use]
    pub fn v_track(mut self, style: Modifier) -> Self {
        self.v_track = Some(style);
        self
    }

    #[must_use]
    pub fn v_thumb(mut self, style: Modifier) -> Self {
        self.v_thumb = Some(style);
        self
    }

    #[must_use]
    pub fn h_track(mut self, style: Modifier) -> Self {
        self.h_track = Some(style);
        self
    }

    #[must_use]
    pub fn h_thumb(mut self, style: Modifier) -> Self {
        self.h_thumb = Some(style);
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ScrollbarComponent {
    VThumb,
    HThumb,
    VTrack,
    HTrack,
}

#[derive(Debug, Clone, Default)]
pub struct ScrollBarState {
    pub style: ScrollbarStyle,

    // レイアウトツリーに動的挿入される Entity の Entity
    pub v_track_id: Option<Entity>,
    pub v_thumb_id: Option<Entity>,
    pub h_track_id: Option<Entity>,
    pub h_thumb_id: Option<Entity>,

    // ホバー・ドラッグのランタイム状態
    pub v_thumb_hovered: bool,
    pub v_thumb_dragged: bool,
    pub h_thumb_hovered: bool,
    pub h_thumb_dragged: bool,

    pub drag_start_mouse: LayoutPoint,
    pub drag_start_offset: LayoutPoint,

    // 一時表示（Transient）モードの表示制御用
    pub last_scroll_time: Option<std::time::Instant>,
}

#[cfg(test)]
mod tests;
