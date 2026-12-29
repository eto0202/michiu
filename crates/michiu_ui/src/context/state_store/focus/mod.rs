use crate::Entity;
use michiu_view::{ViewStore, view_cols};

mod system;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum FocusTrigger {
    Mouse,
    Keyboard,
    #[default]
    Both,
}

/// 実際に発生したフォーカスイベントの物理入力ソース
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActiveFocusTrigger {
    Mouse,
    Keyboard,
}

/// フォーカスを受け入れる際の挙動およびスタイルの継承ポリシー
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum Focusable {
    #[default]
    None, // フォーカス不可能
    SelfStyle(FocusTrigger), // フォーカス可能。ただし自身の focused スタイルのみを適用
    Inherit(FocusTrigger), // フォーカス可能。自身に focused スタイルが無い場合、親先祖の focused スタイルを自動継承
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FocusScrollRequest {
    pub target: Entity,
    pub margin: f32,
    pub alignment: ScrollAlignment,
}
impl FocusScrollRequest {
    #[inline]
    #[must_use]
    pub fn new(e: Entity) -> Self {
        Self {
            target: e,
            margin: 0.0,
            alignment: ScrollAlignment::default(),
        }
    }
    #[inline]
    #[must_use]
    pub fn margin(mut self, m: f32) -> Self {
        self.margin = m;
        self
    }
    #[inline]
    #[must_use]
    pub fn alignment(mut self, a: ScrollAlignment) -> Self {
        self.alignment = a;
        self
    }
    /// Does not scroll if the target is already completely within the viewport;
    /// otherwise, scrolls the minimum distance required to bring it into view.
    #[inline]
    #[must_use]
    pub fn nearest(mut self) -> Self {
        self.alignment = ScrollAlignment::Nearest;
        self
    }
    /// Centers the target within the viewport.
    #[inline]
    #[must_use]
    pub fn center(mut self) -> Self {
        self.alignment = ScrollAlignment::Center;
        self
    }
    /// Aligns the target with the start edge (top or left) of the viewport.
    #[inline]
    #[must_use]
    pub fn start(mut self) -> Self {
        self.alignment = ScrollAlignment::Start;
        self
    }
    /// Aligns the target with the end edge (bottom or right) of the viewport.
    #[inline]
    #[must_use]
    pub fn end(mut self) -> Self {
        self.alignment = ScrollAlignment::End;
        self
    }
}

/// Specifies how a target element is aligned within a scroll container's viewport when scrolling it into view (e.g., via [`FocusScrollRequest`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ScrollAlignment {
    /// Does not scroll if the target is already completely within the viewport;
    /// otherwise, scrolls the minimum distance required to bring it into view.
    #[default]
    Nearest,
    /// Aligns the target with the start edge (top or left) of the viewport.
    Start,
    /// Centers the target within the viewport.
    Center,
    /// Aligns the target with the end edge (bottom or right) of the viewport.
    End,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FocusOptions {
    pub scroll_into_view: bool,
}

view_cols! {
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub FocusCurrentScrollReq(pub Option<FocusScrollRequest>);
}

#[derive(ViewStore)]
pub(crate) struct FocusStore {
    pub(crate) focus_pending_scroll_into_view: FocusCurrentScrollReq,
}
impl Default for FocusStore {
    fn default() -> Self {
        Self::new()
    }
}
impl FocusStore {
    #[inline]
    pub(crate) fn new() -> Self {
        Self {
            focus_pending_scroll_into_view: None.into(),
        }
    }
    #[inline]
    pub(crate) fn clear(&mut self) {
        self.focus_pending_scroll_into_view = None.into();
    }
}
