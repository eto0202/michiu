use derive_more::{Deref, DerefMut};
use michiu_view::{ViewCol, ViewStore, impl_view_store, impl_view_target, view_cols, view_store};
use slotmap::{SecondaryMap, SlotMap, new_key_type};
use smallvec::SmallVec;

new_key_type! {
    pub struct Entity;
}

#[derive(Debug, Clone, Copy)]
pub struct DirtyFlag {
    pub layout: bool,
    pub style: bool,
}
impl DirtyFlag {
    pub fn new() -> Self {
        Self {
            layout: true,
            style: true,
        }
    }
    pub fn set_layout(&mut self) {
        self.layout = true;
    }
    pub fn set_style(&mut self) {
        self.style = true;
    }
    pub fn set_all(&mut self) {
        self.set_layout();
        self.set_style();
    }
    pub fn clear_layout(&mut self) {
        self.layout = false;
    }
    pub fn clear_style(&mut self) {
        self.style = false;
    }
    pub fn clear_all(&mut self) {
        self.clear_layout();
        self.clear_style();
    }
}
impl Default for DirtyFlag {
    fn default() -> Self {
        Self::new()
    }
}

view_cols! {
    #[derive(Debug)]
    pub FrameCount(usize);

    #[derive(Debug)]
    pub DirtyFlags(SecondaryMap<Entity, DirtyFlag>);

    /// Entity の生存管理マップ
    #[derive(Debug)]
    pub Entities(SlotMap<Entity, ()>);

    /// Entity が持つ親要素の配列
    #[derive(Debug)]
    pub Parents(SecondaryMap<Entity, Option<Entity>>);

    /// Entity が持つ子要素の配列
    #[derive(Debug)]
    pub Children(SecondaryMap<Entity, SmallVec<[Entity; 3]>>);

    /// Parents と Children をもとに、深さ優先探索でソートしたフラットな配列
    #[derive(Debug)]
    pub DfsSorted(Vec<Entity>);
}
impl FrameCount {
    pub fn new(v: usize) -> Self {
        Self(v)
    }
    #[allow(clippy::cast_precision_loss)]
    pub fn count(&self) -> f32 {
        self.0 as f32
    }
}
impl Default for FrameCount {
    fn default() -> Self {
        Self::new(0)
    }
}
impl DirtyFlags {
    pub fn new() -> Self {
        Self(SecondaryMap::new())
    }
}
impl Default for DirtyFlags {
    fn default() -> Self {
        Self::new()
    }
}
impl Entities {
    pub fn new() -> Self {
        Self(SlotMap::with_key())
    }
}
impl Default for Entities {
    fn default() -> Self {
        Self::new()
    }
}
impl Parents {
    pub fn new() -> Self {
        Self(SecondaryMap::new())
    }
}
impl Default for Parents {
    fn default() -> Self {
        Self::new()
    }
}
impl Children {
    pub fn new() -> Self {
        Self(SecondaryMap::new())
    }
}
impl Default for Children {
    fn default() -> Self {
        Self::new()
    }
}
impl DfsSorted {
    pub fn new() -> Self {
        Self(Vec::new())
    }
}
impl Default for DfsSorted {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Default, ViewStore)]
pub struct TopologyStore {
    pub entities: Entities,
    pub parents: Parents,
    pub children: Children,
    pub dfs: DfsSorted,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}
impl Rect {
    pub const ZERO: Self = Self {
        top: 0.0,
        right: 0.0,
        bottom: 0.0,
        left: 0.0,
    };
    pub fn new(t: f32, r: f32, b: f32, l: f32) -> Self {
        Self {
            top: t,
            right: r,
            bottom: b,
            left: l,
        }
    }
    pub fn set_all(&mut self, t: f32, r: f32, b: f32, l: f32) {
        self.top = t;
        self.right = r;
        self.bottom = b;
        self.left = l;
    }
    pub fn clear(&mut self) {
        *self = Self::ZERO;
    }
}
impl Default for Rect {
    fn default() -> Self {
        Self::ZERO
    }
}

/// Entity が持つ矩形データ
#[derive(Debug, ViewCol, Deref, DerefMut)]
pub struct Rects(SecondaryMap<Entity, Rect>);
impl Rects {
    pub fn new() -> Self {
        Self(SecondaryMap::new())
    }
}
impl Default for Rects {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Size {
    pub width: f32,
    pub height: f32,
}
impl Size {
    pub const ZERO: Self = Self {
        width: 0.0,
        height: 0.0,
    };
    pub fn new(w: f32, h: f32) -> Self {
        Self {
            width: w,
            height: h,
        }
    }
    pub fn set_all(&mut self, w: f32, h: f32) {
        self.width = w;
        self.height = h;
    }
    pub fn clear(&mut self) {
        *self = Self::ZERO;
    }
}
impl Default for Size {
    fn default() -> Self {
        Self::ZERO
    }
}

/// Entity が持つサイズデータ
#[derive(Debug, ViewCol, Deref, DerefMut)]
pub struct Sizes(SecondaryMap<Entity, Size>);
impl Sizes {
    pub fn new() -> Self {
        Self(SecondaryMap::new())
    }
}
impl Default for Sizes {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Default, ViewStore)]
pub struct LayoutStore {
    pub padding: Rects, // 初期値は 全て 10.0
    pub size: Sizes,    // 初期値は 全て 10.0
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RgbColor(pub u8, pub u8, pub u8);
impl RgbColor {
    pub const ZERO: Self = Self(0, 0, 0);
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self(r, g, b)
    }
    pub fn set(&mut self, r: u8, g: u8, b: u8) {
        self.0 = r;
        self.1 = g;
        self.2 = b;
    }
}
impl Default for RgbColor {
    fn default() -> Self {
        Self::ZERO
    }
}

view_store! {
    #[derive(Debug, Default)]
    pub struct StyleStore in mod style {
        // 初期値は Color(0, 0, 0)
        #[derive(Debug)]
        pub bg_colors: new BgColors(SecondaryMap<Entity, RgbColor>),
        // 初期値は Color(255, 255, 255)
        #[derive(Debug)]
        pub text_colors: new TextColors(SecondaryMap<Entity, RgbColor>),
    }
}
impl style::BgColors {
    pub fn new() -> Self {
        Self(SecondaryMap::new())
    }
}
impl Default for style::BgColors {
    fn default() -> Self {
        Self::new()
    }
}
impl style::TextColors {
    pub fn new() -> Self {
        Self(SecondaryMap::new())
    }
}
impl Default for style::TextColors {
    fn default() -> Self {
        Self::new()
    }
}

/// 描画エンジンへ渡されるデータ
#[derive(Debug, ViewStore)]
pub struct RenderData {
    #[view(opaque)]
    pub rect: Rect,
    #[view(opaque)]
    pub bg_color: RgbColor,
    #[view(opaque)]
    pub text_color: RgbColor,
}
impl RenderData {
    pub fn new() -> Self {
        Self {
            rect: Rect::default(),
            bg_color: RgbColor::new(0, 0, 0),
            text_color: RgbColor::new(255, 255, 255),
        }
    }
}
impl Default for RenderData {
    fn default() -> Self {
        Self::new()
    }
}

/// 描画エンジンへ渡されるフラットな描画データの配列
#[derive(Debug, ViewCol, Deref, DerefMut)]
pub struct RenderView(Vec<RenderData>);
impl RenderView {
    pub fn new() -> Self {
        Self(Vec::new())
    }
}
impl Default for RenderView {
    fn default() -> Self {
        Self::new()
    }
}

view_store! {
    #[derive(Debug, Default)]
    pub struct OutputStore {
        pub buffer: opaque RenderView,
        pub render_view: RenderView,
    }
}

#[derive(Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Event {
    #[default]
    None,
    Click,
    Hover,
    ReDraw,
    Exit,
}

#[derive(Debug, Deref, DerefMut)]
pub struct EventQueue(Vec<Event>);
impl_view_target!(EventQueue);
impl EventQueue {
    pub fn new() -> Self {
        Self(Vec::new())
    }
    pub fn push(&mut self, event: Event) {
        self.0.push(event);
    }
}
impl Default for EventQueue {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug)]
pub struct FocusState {
    pub target: Option<Entity>,
}
// 今は中身を個別公開しないが、将来サブ Store にするかもしれない場合のマクロ。基本使わない。
impl_view_store!(FocusState {
    target: opaque Option<Entity>,
});
impl FocusState {
    pub fn new() -> Self {
        Self { target: None }
    }
    pub fn target(&mut self, target: Entity) {
        self.target = Some(target);
    }
    pub fn clear(&mut self) {
        self.target = None;
    }
}
impl Default for FocusState {
    fn default() -> Self {
        Self::new()
    }
}

/// 10回分のダミーイベントを生成する
#[allow(clippy::match_same_arms)]
pub fn poll_dummy_event(step: usize) -> Event {
    match step {
        0 => Event::Click,   // 1回目: キューへ
        1 => Event::Hover,   // 2回目: キューへ
        2 => Event::ReDraw,  // 3回目: Click + Hover (2件) を消費
        3 => Event::None,    // 4回目: 何もしない
        4 => Event::Click,   // 5回目: キューへ
        5 => Event::ReDraw,  // 6回目: Click (1件) を消費
        6 => Event::Hover,   // 7回目: キューへ
        7 => Event::Hover,   // 8回目: キューへ
        8 => Event::ReDraw,  // 9回目: Hover (2件) を消費
        9 => Event::Click,   // 10回目: キューへ
        10 => Event::Hover,  // 11回目: キューへ
        11 => Event::ReDraw, // 12回目: Click + Hover (2件) を消費
        12 => Event::None,   // 13回目: 何もしない
        13 => Event::None,   // 14回目: 何もしない
        14 => Event::Click,  // 15回目: キューへ
        15 => Event::Click,  // 16回目: キューへ
        16 => Event::Hover,  // 17回目: キューへ
        17 => Event::ReDraw, // 18回目: Click 2 + Hover 1 (3件) を消費
        18 => Event::Hover,  // 19回目: キューへ
        19 => Event::None,   // 20回目: 何もしない
        20 => Event::ReDraw, // 21回目: Hover (1件) を消費
        21 => Event::Click,  // 22回目: キューへ
        22 => Event::ReDraw, // 23回目: Click (1件) を消費
        23 => Event::Hover,  // 24回目: キューへ
        24 => Event::Click,  // 25回目: キューへ
        25 => Event::Hover,  // 26回目: キューへ
        26 => Event::ReDraw, // 27回目: Hover 2 + Click 1 (3件) を消費
        27 => Event::None,   // 28回目: 何もしない
        28 => Event::Click,  // 29回目: キューへ
        29 => Event::Hover,  // 30回目: キューへ
        30 => Event::ReDraw, // 31回目: Click + Hover (2件) を消費
        31 => Event::ReDraw, // 32回目: キュー空のまま ReDraw
        32 => Event::Hover,  // 33回目: キューへ
        33 => Event::Click,  // 34回目: キューへ
        34 => Event::None,   // 35回目: 何もしない
        35 => Event::ReDraw, // 36回目: Hover + Click (2件) を消費
        36 => Event::Click,  // 37回目: キューへ
        37 => Event::Click,  // 38回目: キューへ
        38 => Event::ReDraw, // 39回目: Click (2件) を消費
        39 => Event::Hover,  // 40回目: キューへ
        40 => Event::None,   // 41回目: 何もしない
        41 => Event::Hover,  // 42回目: キューへ
        42 => Event::ReDraw, // 43回目: Hover (2件) を消費
        43 => Event::Click,  // 44回目: キューへ
        44 => Event::Hover,  // 45回目: キューへ
        45 => Event::Click,  // 46回目: キューへ
        46 => Event::ReDraw, // 47回目: Click 2 + Hover 1 (3件) を消費
        47 => Event::None,   // 48回目: 何もしない
        48 => Event::Hover,  // 49回目: キューへ
        49 => Event::ReDraw, // 50回目: Hover (1件) を消費
        50 => Event::Click,  // 51回目: キューへ
        51 => Event::Hover,  // 52回目: キューへ
        52 => Event::ReDraw, // 53回目: Click + Hover (2件) を消費
        53 => Event::None,   // 54回目: 何もしない
        54 => Event::Click,  // 55回目: キューへ
        55 => Event::Click,  // 56回目: キューへ
        56 => Event::Hover,  // 57回目: キューへ
        57 => Event::Hover,  // 58回目: キューへ
        58 => Event::ReDraw, // 59回目: Click 2 + Hover 2 (4件) を消費
        59 => Event::None,   // 60回目: 何もしない
        60 => Event::Click,  // 61回目: キューへ
        61 => Event::Hover,  // 62回目: キューへ
        62 => Event::ReDraw, // 63回目: Click + Hover (2件) を消費
        63 => Event::Exit,   // 64回目: 終了
        _ => Event::Exit,
    }
}
