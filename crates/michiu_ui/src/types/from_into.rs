#![expect(clippy::cast_precision_loss)]

use crate::{
    AlignContent, AlignItems, AlignSelf, Auto, BoxSizing, Content, Context, CornerRadius,
    Direction, Display, Entity, FitContent, FitContentPercent, FitContentPx, FlexDirection,
    FlexWrap, FocusTrigger, Focusable, FontFamily, FontWeight, InputContents, JustifyContent,
    LayoutOverflow, LayoutPoint, Length, LetterSpacing, LinearGradient, MaxContent, MinContent,
    ModValue, Modifier, Overflow, Percent, Pixel, Point, Position, Prop, ReadSignal, Rect, Size,
    Stretch, TextAlign, Transform, Val,
};
use std::borrow::Cow;
use taffy::{ExpandedDimension, ExpandedLengthPercentage, ExpandedLengthPercentageAuto};

impl<T, U> From<Size<T>> for taffy::Size<U>
where
    U: From<T>,
{
    #[inline]
    fn from(size: Size<T>) -> Self {
        Self {
            width: U::from(size.width),
            height: U::from(size.height),
        }
    }
}

impl<T, U> From<taffy::Size<T>> for Size<U>
where
    U: From<T>,
{
    #[inline]
    fn from(size: taffy::Size<T>) -> Self {
        Self {
            width: U::from(size.width),
            height: U::from(size.height),
        }
    }
}

impl<T, U> From<Rect<T>> for taffy::Rect<U>
where
    U: From<T>,
{
    #[inline]
    fn from(rect: Rect<T>) -> Self {
        Self {
            top: U::from(rect.top),
            right: U::from(rect.right),
            bottom: U::from(rect.bottom),
            left: U::from(rect.left),
        }
    }
}

impl<T, U> From<taffy::Rect<T>> for Rect<U>
where
    U: From<T>,
{
    #[inline]
    fn from(rect: taffy::Rect<T>) -> Self {
        Self {
            top: U::from(rect.top),
            right: U::from(rect.right),
            bottom: U::from(rect.bottom),
            left: U::from(rect.left),
        }
    }
}

impl<T, U> From<Point<T>> for taffy::Point<U>
where
    U: From<T>,
{
    #[inline]
    fn from(point: Point<T>) -> Self {
        Self {
            x: U::from(point.x),
            y: U::from(point.y),
        }
    }
}

impl<T, U> From<taffy::Point<T>> for Point<U>
where
    U: From<T>,
{
    #[inline]
    fn from(point: taffy::Point<T>) -> Self {
        Self {
            x: U::from(point.x),
            y: U::from(point.y),
        }
    }
}

impl From<Length> for f32 {
    fn from(length: Length) -> Self {
        match length {
            Length::Px(val) | Length::Percent(val) => val,
        }
    }
}

impl From<f32> for Length {
    #[inline]
    fn from(val: f32) -> Self {
        Self::Px(val)
    }
}

impl From<Length> for taffy::LengthPercentage {
    #[inline]
    fn from(len: Length) -> Self {
        match len {
            Length::Px(val) => Self::length(val),
            Length::Percent(val) => Self::percent(val / 100.0),
        }
    }
}

impl From<taffy::LengthPercentage> for Length {
    #[inline]
    fn from(t: taffy::style::LengthPercentage) -> Self {
        match t.expand() {
            ExpandedLengthPercentage::Percent(v) => Self::Percent(v * 100.0),
            ExpandedLengthPercentage::Length(v) => Self::Px(v),
            ExpandedLengthPercentage::Calc(_) => Self::Px(0.0),
        }
    }
}

impl From<f32> for Val {
    #[inline]
    fn from(val: f32) -> Self {
        Self::Px(val)
    }
}

impl From<Val> for taffy::Dimension {
    #[inline]
    fn from(val: Val) -> Self {
        match val {
            Val::Auto => Self::auto(),
            Val::Px(v) => Self::length(v),
            Val::Percent(v) => Self::percent(v / 100.0),
            Val::Stretch => Self::stretch(),
            Val::MinContent => Self::min_content(),
            Val::MaxContent => Self::max_content(),
            Val::FitContentPx(v) => Self::fit_content_px(v),
            Val::FitContentPercent(v) => Self::fit_content_percent(v / 100.0),
            Val::FitContent => Self::fit_content(),
            Val::Content => Self::content(),
        }
    }
}

impl From<taffy::Dimension> for Val {
    #[inline]
    fn from(t: taffy::Dimension) -> Self {
        match t.expand() {
            ExpandedDimension::Percent(v) => Self::Percent(v * 100.0),
            ExpandedDimension::Length(v) => Self::Px(v),
            ExpandedDimension::Stretch => Self::Stretch,
            ExpandedDimension::MinContent => Self::MinContent,
            ExpandedDimension::MaxContent => Self::MaxContent,
            ExpandedDimension::FitContentPx(v) => Self::FitContentPx(v),
            ExpandedDimension::FitContentPercent(v) => Self::FitContentPercent(v * 100.0),
            ExpandedDimension::FitContent => Self::FitContent,
            ExpandedDimension::Content => Self::Content,
            _ => Self::Auto,
        }
    }
}

impl From<Val> for taffy::LengthPercentage {
    #[inline]
    fn from(val: Val) -> Self {
        match val {
            Val::Px(v) => Self::length(v),
            Val::Percent(v) => Self::percent(v / 100.0),
            _ => Self::length(0.0),
        }
    }
}

impl From<taffy::LengthPercentage> for Val {
    #[inline]
    fn from(t: taffy::LengthPercentage) -> Self {
        match t.expand() {
            ExpandedLengthPercentage::Percent(v) => Self::Percent(v * 100.0),
            ExpandedLengthPercentage::Length(v) => Self::Px(v),
            ExpandedLengthPercentage::Calc(_) => Self::Auto,
        }
    }
}

impl From<Val> for taffy::LengthPercentageAuto {
    #[inline]
    fn from(val: Val) -> Self {
        match val {
            Val::Px(v) => Self::length(v),
            Val::Percent(v) => Self::percent(v / 100.0),
            _ => Self::auto(),
        }
    }
}

impl From<taffy::LengthPercentageAuto> for Val {
    #[inline]
    fn from(t: taffy::LengthPercentageAuto) -> Self {
        match t.expand() {
            ExpandedLengthPercentageAuto::Percent(v) => Self::Percent(v * 100.0),
            ExpandedLengthPercentageAuto::Length(v) => Self::Px(v),
            _ => Self::Auto,
        }
    }
}

impl From<Display> for taffy::Display {
    #[inline]
    fn from(d: Display) -> Self {
        match d {
            Display::Flex => Self::Flex,
            Display::Grid => Self::Grid,
            Display::Block => Self::Block,
            Display::None => Self::None,
        }
    }
}

impl From<taffy::Display> for Display {
    #[inline]
    fn from(t: taffy::Display) -> Self {
        match t {
            taffy::Display::Flex => Self::Flex,
            taffy::Display::Grid => Self::Grid,
            taffy::Display::Block | taffy::Display::FlowRoot => Self::Block,
            taffy::Display::None => Self::None,
        }
    }
}

impl From<Position> for taffy::Position {
    #[inline]
    fn from(p: Position) -> Self {
        match p {
            Position::Relative => Self::Relative,
            Position::Absolute => Self::Absolute,
            Position::Static => Self::Static,
            Position::Fixed => Self::Fixed,
            Position::Sticky => Self::Sticky,
        }
    }
}

impl From<taffy::Position> for Position {
    #[inline]
    fn from(t: taffy::Position) -> Self {
        match t {
            taffy::Position::Relative => Self::Relative,
            taffy::Position::Absolute => Self::Absolute,
            taffy::Position::Static => Self::Static,
            taffy::Position::Fixed => Self::Fixed,
            taffy::Position::Sticky => Self::Sticky,
        }
    }
}

impl From<BoxSizing> for taffy::BoxSizing {
    #[inline]
    fn from(b: BoxSizing) -> Self {
        match b {
            BoxSizing::BorderBox => Self::BorderBox,
            BoxSizing::ContentBox => Self::ContentBox,
        }
    }
}

impl From<taffy::BoxSizing> for BoxSizing {
    #[inline]
    fn from(t: taffy::BoxSizing) -> Self {
        match t {
            taffy::BoxSizing::BorderBox => Self::BorderBox,
            taffy::BoxSizing::ContentBox => Self::ContentBox,
        }
    }
}

impl From<Direction> for taffy::Direction {
    #[inline]
    fn from(d: Direction) -> Self {
        match d {
            Direction::Ltr => Self::Ltr,
            Direction::Rtl => Self::Rtl,
        }
    }
}

impl From<taffy::Direction> for Direction {
    #[inline]
    fn from(t: taffy::Direction) -> Self {
        match t {
            taffy::Direction::Ltr => Self::Ltr,
            taffy::Direction::Rtl => Self::Rtl,
        }
    }
}

impl From<Overflow> for taffy::Overflow {
    #[inline]
    fn from(o: Overflow) -> Self {
        match o {
            Overflow::Visible => Self::Visible,
            Overflow::Hidden => Self::Hidden,
            Overflow::Scroll => Self::Scroll,
            Overflow::Clip => Self::Clip,
        }
    }
}

impl From<taffy::Overflow> for Overflow {
    #[inline]
    fn from(t: taffy::Overflow) -> Self {
        match t {
            taffy::Overflow::Visible => Self::Visible,
            taffy::Overflow::Hidden => Self::Hidden,
            taffy::Overflow::Scroll => Self::Scroll,
            taffy::Overflow::Clip => Self::Clip,
        }
    }
}

impl From<LayoutOverflow> for taffy::Point<taffy::Overflow> {
    #[inline]
    fn from(lo: LayoutOverflow) -> Self {
        Self {
            x: lo.x.into(),
            y: lo.y.into(),
        }
    }
}

impl From<taffy::Point<taffy::Overflow>> for LayoutOverflow {
    #[inline]
    fn from(t: taffy::Point<taffy::Overflow>) -> Self {
        Self {
            x: t.x.into(),
            y: t.y.into(),
        }
    }
}

impl From<FlexDirection> for taffy::FlexDirection {
    #[inline]
    fn from(fd: FlexDirection) -> Self {
        match fd {
            FlexDirection::Row => Self::Row,
            FlexDirection::Column => Self::Column,
            FlexDirection::RowReverse => Self::RowReverse,
            FlexDirection::ColumnReverse => Self::ColumnReverse,
        }
    }
}

impl From<taffy::FlexDirection> for FlexDirection {
    #[inline]
    fn from(t: taffy::FlexDirection) -> Self {
        match t {
            taffy::FlexDirection::Row => Self::Row,
            taffy::FlexDirection::Column => Self::Column,
            taffy::FlexDirection::RowReverse => Self::RowReverse,
            taffy::FlexDirection::ColumnReverse => Self::ColumnReverse,
        }
    }
}

impl From<FlexWrap> for taffy::FlexWrap {
    #[inline]
    fn from(fw: FlexWrap) -> Self {
        match fw {
            FlexWrap::NoWrap => Self::NoWrap,
            FlexWrap::Wrap => Self::Wrap,
            FlexWrap::WrapReverse => Self::WrapReverse,
            FlexWrap::Balance => Self::Balance,
            FlexWrap::BalanceReverse => Self::BalanceReverse,
        }
    }
}

impl From<taffy::FlexWrap> for FlexWrap {
    #[inline]
    fn from(t: taffy::FlexWrap) -> Self {
        match t {
            taffy::FlexWrap::NoWrap => Self::NoWrap,
            taffy::FlexWrap::Wrap => Self::Wrap,
            taffy::FlexWrap::WrapReverse => Self::WrapReverse,
            taffy::FlexWrap::Balance => Self::Balance,
            taffy::FlexWrap::BalanceReverse => Self::BalanceReverse,
        }
    }
}

impl From<AlignItems> for taffy::AlignItems {
    #[inline]
    fn from(ai: AlignItems) -> Self {
        match ai {
            AlignItems::Normal => Self::NORMAL,
            AlignItems::Start => Self::START,
            AlignItems::End => Self::END,
            AlignItems::FlexStart => Self::FLEX_START,
            AlignItems::FlexEnd => Self::FLEX_END,
            AlignItems::Center => Self::CENTER,
            AlignItems::Baseline => Self::BASELINE,
            AlignItems::Stretch => Self::STRETCH,
            AlignItems::SafeStart => Self::SAFE_START,
            AlignItems::SafeEnd => Self::SAFE_END,
            AlignItems::SafeFlexStart => Self::SAFE_FLEX_START,
            AlignItems::SafeFlexEnd => Self::SAFE_FLEX_END,
            AlignItems::SafeCenter => Self::SAFE_CENTER,
            AlignItems::SelfStart => Self::SELF_START,
            AlignItems::SelfEnd => Self::SELF_END,
        }
    }
}

impl From<taffy::AlignItems> for AlignItems {
    #[inline]
    fn from(t: taffy::AlignItems) -> Self {
        match t {
            taffy::AlignItems::NORMAL => Self::Normal,
            taffy::AlignItems::START => Self::Start,
            taffy::AlignItems::END => Self::End,
            taffy::AlignItems::FLEX_START => Self::FlexStart,
            taffy::AlignItems::FLEX_END => Self::FlexEnd,
            taffy::AlignItems::CENTER => Self::Center,
            taffy::AlignItems::BASELINE => Self::Baseline,
            taffy::AlignItems::SAFE_START => Self::SafeStart,
            taffy::AlignItems::SAFE_END => Self::SafeEnd,
            taffy::AlignItems::SAFE_FLEX_START => Self::SafeFlexStart,
            taffy::AlignItems::SAFE_FLEX_END => Self::SafeFlexEnd,
            taffy::AlignItems::SAFE_CENTER => Self::SafeCenter,
            taffy::AlignItems::SELF_START => Self::SelfStart,
            taffy::AlignItems::SELF_END => Self::SelfEnd,
            _ => Self::Stretch,
        }
    }
}

impl From<AlignSelf> for taffy::AlignSelf {
    #[inline]
    fn from(asf: AlignSelf) -> Self {
        match asf {
            AlignSelf::Start => Self::START,
            AlignSelf::End => Self::END,
            AlignSelf::Center => Self::CENTER,
            AlignSelf::Baseline => Self::BASELINE,
            AlignSelf::Stretch => Self::STRETCH,
            AlignSelf::FlexStart => Self::FLEX_START,
            AlignSelf::FlexEnd => Self::FLEX_END,
            AlignSelf::SafeStart => Self::SAFE_START,
            AlignSelf::SafeEnd => Self::SAFE_END,
            AlignSelf::SafeFlexStart => Self::SAFE_FLEX_START,
            AlignSelf::SafeFlexEnd => Self::SAFE_FLEX_END,
            AlignSelf::SafeCenter => Self::SAFE_CENTER,
            AlignSelf::SelfStart => Self::SELF_START,
            AlignSelf::SelfEnd => Self::SELF_END,
        }
    }
}

impl From<taffy::style::AlignSelf> for AlignSelf {
    #[inline]
    fn from(t: taffy::style::AlignSelf) -> Self {
        match t {
            taffy::AlignSelf::START => Self::Start,
            taffy::AlignSelf::END => Self::End,
            taffy::AlignSelf::CENTER => Self::Center,
            taffy::AlignSelf::BASELINE => Self::Baseline,
            taffy::AlignSelf::FLEX_START => Self::FlexStart,
            taffy::AlignSelf::FLEX_END => Self::FlexEnd,
            taffy::AlignSelf::SAFE_START => Self::SafeStart,
            taffy::AlignSelf::SAFE_END => Self::SafeEnd,
            taffy::AlignSelf::SAFE_FLEX_START => Self::SafeFlexStart,
            taffy::AlignSelf::SAFE_FLEX_END => Self::SafeFlexEnd,
            taffy::AlignSelf::SAFE_CENTER => Self::SafeCenter,
            taffy::AlignSelf::SELF_START => Self::SelfStart,
            taffy::AlignSelf::SELF_END => Self::SelfEnd,
            _ => Self::Stretch,
        }
    }
}

impl From<JustifyContent> for taffy::JustifyContent {
    #[inline]
    fn from(jc: JustifyContent) -> Self {
        match jc {
            JustifyContent::Normal => Self::NORMAL,
            JustifyContent::Start => Self::START,
            JustifyContent::End => Self::END,
            JustifyContent::Center => Self::CENTER,
            JustifyContent::Stretch => Self::STRETCH,
            JustifyContent::SpaceBetween => Self::SPACE_BETWEEN,
            JustifyContent::SpaceAround => Self::SPACE_AROUND,
            JustifyContent::SpaceEvenly => Self::SPACE_EVENLY,
            JustifyContent::FlexStart => Self::FLEX_START,
            JustifyContent::FlexEnd => Self::FLEX_END,
            JustifyContent::SafeStart => Self::SAFE_START,
            JustifyContent::SafeEnd => Self::SAFE_END,
            JustifyContent::SafeFlexStart => Self::SAFE_FLEX_START,
            JustifyContent::SafeFlexEnd => Self::SAFE_FLEX_END,
            JustifyContent::SafeCenter => Self::SAFE_CENTER,
        }
    }
}

impl From<taffy::JustifyContent> for JustifyContent {
    #[inline]
    fn from(t: taffy::JustifyContent) -> Self {
        match t {
            taffy::JustifyContent::NORMAL => Self::Normal,
            taffy::JustifyContent::START => Self::Start,
            taffy::JustifyContent::END => Self::End,
            taffy::JustifyContent::CENTER => Self::Center,
            taffy::JustifyContent::SAFE_CENTER => Self::SafeCenter,
            taffy::JustifyContent::SPACE_BETWEEN => Self::SpaceBetween,
            taffy::JustifyContent::SPACE_AROUND => Self::SpaceAround,
            taffy::JustifyContent::SPACE_EVENLY => Self::SpaceEvenly,
            taffy::JustifyContent::SAFE_START => Self::SafeStart,
            taffy::JustifyContent::SAFE_END => Self::SafeEnd,
            taffy::JustifyContent::SAFE_FLEX_START => Self::SafeFlexStart,
            taffy::JustifyContent::SAFE_FLEX_END => Self::SafeFlexEnd,
            taffy::JustifyContent::FLEX_START => Self::FlexStart,
            taffy::JustifyContent::FLEX_END => Self::FlexEnd,
            _ => Self::Stretch,
        }
    }
}

impl From<AlignContent> for taffy::AlignContent {
    #[inline]
    fn from(ac: AlignContent) -> Self {
        match ac {
            AlignContent::Normal => Self::NORMAL,
            AlignContent::Start => Self::START,
            AlignContent::End => Self::END,
            AlignContent::Center => Self::CENTER,
            AlignContent::Stretch => Self::STRETCH,
            AlignContent::SpaceBetween => Self::SPACE_BETWEEN,
            AlignContent::SpaceAround => Self::SPACE_AROUND,
            AlignContent::SpaceEvenly => Self::SPACE_EVENLY,
            AlignContent::FlexStart => Self::FLEX_START,
            AlignContent::FlexEnd => Self::FLEX_END,
            AlignContent::SafeStart => Self::SAFE_START,
            AlignContent::SafeEnd => Self::SAFE_END,
            AlignContent::SafeFlexStart => Self::SAFE_FLEX_START,
            AlignContent::SafeFlexEnd => Self::SAFE_FLEX_END,
            AlignContent::SafeCenter => Self::SAFE_CENTER,
        }
    }
}

impl From<taffy::AlignContent> for AlignContent {
    #[inline]
    fn from(t: taffy::AlignContent) -> Self {
        match t {
            taffy::AlignContent::NORMAL => Self::Normal,
            taffy::AlignContent::START => Self::Start,
            taffy::AlignContent::END => Self::End,
            taffy::AlignContent::CENTER => Self::Center,
            taffy::AlignContent::SAFE_CENTER => Self::SafeCenter,
            taffy::AlignContent::SPACE_BETWEEN => Self::SpaceBetween,
            taffy::AlignContent::SPACE_AROUND => Self::SpaceAround,
            taffy::AlignContent::SPACE_EVENLY => Self::SpaceEvenly,
            taffy::AlignContent::SAFE_START => Self::SafeStart,
            taffy::AlignContent::SAFE_END => Self::SafeEnd,
            taffy::AlignContent::SAFE_FLEX_START => Self::SafeFlexStart,
            taffy::AlignContent::SAFE_FLEX_END => Self::SafeFlexEnd,
            taffy::AlignContent::FLEX_START => Self::FlexStart,
            taffy::AlignContent::FLEX_END => Self::FlexEnd,
            _ => Self::Stretch,
        }
    }
}

impl From<TextAlign> for taffy::TextAlign {
    #[inline]
    fn from(ta: TextAlign) -> Self {
        match ta {
            TextAlign::Auto => Self::Auto,
            TextAlign::Left => Self::LegacyLeft,
            TextAlign::Right => Self::LegacyRight,
            TextAlign::Center => Self::LegacyCenter,
        }
    }
}

impl From<taffy::TextAlign> for TextAlign {
    #[inline]
    fn from(t: taffy::TextAlign) -> Self {
        match t {
            taffy::TextAlign::Auto => Self::Auto,
            taffy::TextAlign::LegacyLeft => Self::Left,
            taffy::TextAlign::LegacyRight => Self::Right,
            taffy::TextAlign::LegacyCenter => Self::Center,
        }
    }
}

impl<T> From<Option<T>> for Prop<T> {
    fn from(opt: Option<T>) -> Self {
        match opt {
            Some(v) => Self::Static(v),
            None => Self::None,
        }
    }
}

// 文字列リテラル用
impl From<&'static str> for Prop<Cow<'static, str>> {
    fn from(s: &'static str) -> Self {
        Self::Static(s.into())
    }
}

// String用
impl From<String> for Prop<Cow<'static, str>> {
    fn from(s: String) -> Self {
        Self::Static(s.into())
    }
}

// Cowそのもの
impl From<Cow<'static, str>> for Prop<Cow<'static, str>> {
    fn from(s: Cow<'static, str>) -> Self {
        Self::Static(s)
    }
}

// &str から Prop<Option<Cow<'static, str>>> へ
impl From<&'static str> for Prop<Option<Cow<'static, str>>> {
    fn from(s: &'static str) -> Self {
        Prop::Static(Some(Cow::Borrowed(s)))
    }
}

// String から Prop<Option<Cow<'static, str>>> へ
impl From<String> for Prop<Option<Cow<'static, str>>> {
    fn from(s: String) -> Self {
        Prop::Static(Some(Cow::Owned(s)))
    }
}

// Displayを実装している型のSignal (u32, i32など)
impl<T: std::fmt::Display + Clone + Send + 'static> From<ReadSignal<T>>
    for Prop<Cow<'static, str>>
{
    fn from(sig: ReadSignal<T>) -> Self {
        Self::Dynamic(Box::new(move || sig.get().to_string().into()))
    }
}

// クロージャ用 (戻り値が Cow に変換可能なもの)
impl<F, S> From<F> for Prop<Cow<'static, str>>
where
    F: Fn() -> S + 'static,
    S: Into<Cow<'static, str>>,
{
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(move || f().into()))
    }
}

impl<F, S> From<F> for Prop<Option<Cow<'static, str>>>
where
    F: Fn() -> S + 'static,
    S: Into<Option<Cow<'static, str>>>,
{
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(move || f().into()))
    }
}

impl From<Option<()>> for Prop<Option<Cow<'static, str>>> {
    fn from(_: Option<()>) -> Self {
        Prop::None
    }
}

impl From<Modifier> for Prop<Modifier> {
    fn from(s: Modifier) -> Self {
        Self::Static(s)
    }
}

impl From<ReadSignal<Modifier>> for Prop<Modifier> {
    fn from(sig: ReadSignal<Modifier>) -> Self {
        Self::Dynamic(Box::new(move || sig.get()))
    }
}

impl<F> From<F> for Prop<Modifier>
where
    F: Fn() -> Modifier + 'static,
{
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(f))
    }
}

impl From<Entity> for Prop<Entity> {
    fn from(e: Entity) -> Self {
        Self::Static(e)
    }
}

impl From<ReadSignal<Entity>> for Prop<Entity> {
    fn from(sig: ReadSignal<Entity>) -> Self {
        Self::Dynamic(Box::new(move || sig.get()))
    }
}

impl<F> From<F> for Prop<Entity>
where
    F: Fn() -> Entity + 'static,
{
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(f))
    }
}

impl From<Transform> for Prop<Transform> {
    #[inline]
    fn from(t: Transform) -> Self {
        Self::Static(t)
    }
}
impl From<[[f32; 4]; 4]> for Prop<Transform> {
    #[inline]
    fn from(m: [[f32; 4]; 4]) -> Self {
        Self::Static(Transform { matrix: m })
    }
}
impl From<ReadSignal<Transform>> for Prop<Transform> {
    #[inline]
    fn from(sig: ReadSignal<Transform>) -> Self {
        Self::Dynamic(Box::new(move || sig.get()))
    }
}
impl<F> From<F> for Prop<Transform>
where
    F: Fn() -> Transform + 'static,
{
    #[inline]
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(f))
    }
}

impl From<LinearGradient> for Prop<LinearGradient> {
    #[inline]
    fn from(g: LinearGradient) -> Self {
        Self::Static(g)
    }
}
impl From<ReadSignal<LinearGradient>> for Prop<LinearGradient> {
    #[inline]
    fn from(sig: ReadSignal<LinearGradient>) -> Self {
        Self::Dynamic(Box::new(move || sig.get()))
    }
}
impl<F> From<F> for Prop<LinearGradient>
where
    F: Fn() -> LinearGradient + 'static,
{
    #[inline]
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(f))
    }
}

impl From<ReadSignal<u32>> for Prop<u32> {
    #[inline]
    fn from(sig: ReadSignal<u32>) -> Self {
        Self::Dynamic(Box::new(move || sig.get()))
    }
}
impl<F> From<F> for Prop<u32>
where
    F: Fn() -> u32 + 'static,
{
    #[inline]
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(f))
    }
}

impl From<InputContents> for Prop<InputContents> {
    #[inline]
    fn from(c: InputContents) -> Self {
        Self::Static(c)
    }
}

impl From<ReadSignal<InputContents>> for Prop<InputContents> {
    #[inline]
    fn from(sig: ReadSignal<InputContents>) -> Self {
        Self::Dynamic(Box::new(move || sig.get()))
    }
}

impl<F> From<F> for Prop<InputContents>
where
    F: Fn() -> InputContents + 'static,
{
    #[inline]
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(f))
    }
}

impl From<&Modifier> for Prop<Modifier> {
    #[inline]
    fn from(s: &Modifier) -> Self {
        Self::Static(s.clone())
    }
}

/// ModValue（スレッド安全なクロージャ付き）から Prop への透過変換をサポート
impl<T: 'static> From<ModValue<T>> for Prop<T> {
    #[inline]
    fn from(val: ModValue<T>) -> Self {
        match val {
            ModValue::Static(v) => Prop::Static(v),
            ModValue::Dynamic(getter) => {
                // スレッド安全な動的ゲッターを実行時に評価する Prop::Dynamic に変換
                Prop::Dynamic(Box::new(getter))
            }
        }
    }
}

impl From<bool> for Prop<bool> {
    #[inline]
    fn from(b: bool) -> Self {
        Self::Static(b)
    }
}

impl From<ReadSignal<bool>> for Prop<bool> {
    #[inline]
    fn from(sig: ReadSignal<bool>) -> Self {
        Self::Dynamic(Box::new(move || sig.get()))
    }
}

impl<F> From<F> for Prop<bool>
where
    F: Fn() -> bool + 'static,
{
    #[inline]
    fn from(f: F) -> Self {
        Self::Dynamic(Box::new(f))
    }
}

pub trait IntoModValue<T> {
    fn into_mod_value(self) -> ModValue<T>;
}

impl<T: Send + Sync + 'static> IntoModValue<T> for T {
    fn into_mod_value(self) -> ModValue<T> {
        ModValue::Static(self)
    }
}

impl<T: Send + Sync + 'static> IntoModValue<T> for ModValue<T> {
    fn into_mod_value(self) -> ModValue<T> {
        self
    }
}

pub trait IntoModRect<T> {
    fn into_mod_rect(self) -> ModValue<Rect<T>>;
}

impl<T: Send + Sync + 'static> IntoModRect<T> for ModValue<Rect<T>> {
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        self
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for Rect<T> {
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self)
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for f32
where
    f32: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for i32
where
    i32: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for Pixel
where
    Pixel: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for Percent
where
    Percent: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for Auto
where
    Auto: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for Stretch
where
    Stretch: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for MinContent
where
    MinContent: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for MaxContent
where
    MaxContent: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for FitContentPx
where
    FitContentPx: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for FitContentPercent
where
    FitContentPercent: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for FitContent
where
    FitContent: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for Content
where
    Content: IntoRect<T>,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<V, H, T> IntoModRect<T> for (V, H)
where
    (V, H): IntoRect<T> + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

impl<Top, Right, Bottom, Left, T> IntoModRect<T> for (Top, Right, Bottom, Left)
where
    (Top, Right, Bottom, Left): IntoRect<T> + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Static(self.into_rect())
    }
}

pub trait IntoModSize<T> {
    fn into_mod_size(self) -> ModValue<Size<T>>;
}

impl<T: Send + Sync + 'static> IntoModSize<T> for ModValue<Size<T>> {
    fn into_mod_size(self) -> ModValue<Size<T>> {
        self
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for Size<T> {
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self)
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for f32
where
    f32: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for i32
where
    i32: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for Pixel
where
    Pixel: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for Percent
where
    Percent: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for Auto
where
    Auto: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for Stretch
where
    Stretch: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for MinContent
where
    MinContent: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for MaxContent
where
    MaxContent: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for FitContentPx
where
    FitContentPx: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for FitContentPercent
where
    FitContentPercent: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for FitContent
where
    FitContent: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for Content
where
    Content: IntoSize<T>,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

impl<W, H, T> IntoModSize<T> for (W, H)
where
    (W, H): IntoSize<T> + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Static(self.into_size())
    }
}

pub trait IntoModPoint<T> {
    fn into_mod_point(self) -> ModValue<Point<T>>;
}

impl<T: Send + Sync + 'static> IntoModPoint<T> for ModValue<Point<T>> {
    fn into_mod_point(self) -> ModValue<Point<T>> {
        self
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for Point<T> {
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self)
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for f32
where
    f32: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for i32
where
    i32: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for Pixel
where
    Pixel: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for Percent
where
    Percent: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for Auto
where
    Auto: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for Stretch
where
    Stretch: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for MinContent
where
    MinContent: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for MaxContent
where
    MaxContent: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for FitContentPx
where
    FitContentPx: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for FitContentPercent
where
    FitContentPercent: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for FitContent
where
    FitContent: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModPoint<T> for Content
where
    Content: IntoPoint<T>,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

impl<W, H, T> IntoModPoint<T> for (W, H)
where
    (W, H): IntoPoint<T> + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    fn into_mod_point(self) -> ModValue<Point<T>> {
        ModValue::Static(self.into_point())
    }
}

pub trait IntoModWeight {
    fn into_mod_wight(self) -> ModValue<FontWeight>;
}

impl IntoModWeight for ModValue<FontWeight> {
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        self
    }
}

impl IntoModWeight for FontWeight {
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Static(self)
    }
}

impl IntoModWeight for u16 {
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Static(FontWeight(self))
    }
}

impl IntoModWeight for u32 {
    #[expect(clippy::cast_possible_truncation)]
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Static(FontWeight(self as u16))
    }
}

impl IntoModWeight for i16 {
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Static(FontWeight(self.cast_unsigned()))
    }
}

impl IntoModWeight for i32 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Static(FontWeight(self as u16))
    }
}

impl IntoModWeight for ReadSignal<FontWeight> {
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl IntoModWeight for ReadSignal<u16> {
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Dynamic(Box::new(move || FontWeight(self.get())))
    }
}

impl IntoModWeight for ReadSignal<u32> {
    #[expect(clippy::cast_possible_truncation)]
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Dynamic(Box::new(move || FontWeight(self.get() as u16)))
    }
}

impl IntoModWeight for ReadSignal<i16> {
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Dynamic(Box::new(move || FontWeight(self.get().cast_unsigned())))
    }
}

impl IntoModWeight for ReadSignal<i32> {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    #[inline]
    fn into_mod_wight(self) -> ModValue<FontWeight> {
        ModValue::Dynamic(Box::new(move || FontWeight(self.get() as u16)))
    }
}

pub trait IntoModSpacing {
    fn into_mod_spacing(self) -> ModValue<LetterSpacing>;
}

impl IntoModSpacing for ModValue<LetterSpacing> {
    #[inline]
    fn into_mod_spacing(self) -> ModValue<LetterSpacing> {
        self
    }
}

impl IntoModSpacing for LetterSpacing {
    #[inline]
    fn into_mod_spacing(self) -> ModValue<LetterSpacing> {
        ModValue::Static(self)
    }
}

impl IntoModSpacing for f32 {
    #[inline]
    fn into_mod_spacing(self) -> ModValue<LetterSpacing> {
        ModValue::Static(LetterSpacing(self))
    }
}

impl IntoModSpacing for ReadSignal<LetterSpacing> {
    #[inline]
    fn into_mod_spacing(self) -> ModValue<LetterSpacing> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl IntoModSpacing for ReadSignal<f32> {
    #[inline]
    fn into_mod_spacing(self) -> ModValue<LetterSpacing> {
        ModValue::Dynamic(Box::new(move || LetterSpacing(self.get())))
    }
}

pub trait IntoModFamily {
    fn into_mod_family(self) -> ModValue<FontFamily>;
}

impl IntoModFamily for ModValue<FontFamily> {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        self
    }
}

impl IntoModFamily for FontFamily {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        ModValue::Static(self)
    }
}

impl IntoModFamily for &'static str {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        ModValue::Static(FontFamily::Name(self.into()))
    }
}

impl IntoModFamily for Cow<'static, str> {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        ModValue::Static(FontFamily::Name(self))
    }
}

impl IntoModFamily for String {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        ModValue::Static(FontFamily::Name(self.into()))
    }
}

impl IntoModFamily for ReadSignal<FontFamily> {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl IntoModFamily for ReadSignal<&'static str> {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        ModValue::Dynamic(Box::new(move || FontFamily::Name(self.get().into())))
    }
}

impl IntoModFamily for ReadSignal<Cow<'static, str>> {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        ModValue::Dynamic(Box::new(move || FontFamily::Name(self.get())))
    }
}

impl From<&'static str> for FontFamily {
    #[inline]
    fn from(s: &'static str) -> Self {
        FontFamily::Name(Cow::Borrowed(s))
    }
}

impl From<String> for FontFamily {
    #[inline]
    fn from(s: String) -> Self {
        FontFamily::Name(Cow::Owned(s))
    }
}

impl IntoModFamily for ReadSignal<String> {
    #[inline]
    fn into_mod_family(self) -> ModValue<FontFamily> {
        ModValue::Dynamic(Box::new(move || FontFamily::Name(self.get().into())))
    }
}

pub trait IntoModCornerRadius {
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius>;
}

impl IntoModCornerRadius for ModValue<CornerRadius> {
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        self
    }
}

impl IntoModCornerRadius for CornerRadius {
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Static(self)
    }
}

impl IntoModCornerRadius for f32 {
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Static(self.into_corner_radius())
    }
}

impl IntoModCornerRadius for i32 {
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Static(self.into_corner_radius())
    }
}

impl<V, H> IntoModCornerRadius for (V, H)
where
    (V, H): IntoCornerRadius + Send + Sync + 'static,
{
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Static(self.into_corner_radius())
    }
}

impl<TL, TR, BR, BL> IntoModCornerRadius for (TL, TR, BR, BL)
where
    (TL, TR, BR, BL): IntoCornerRadius + Send + Sync + 'static,
{
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Static(self.into_corner_radius())
    }
}

pub trait IntoModConvert<T> {
    fn into_mod_convert(self) -> ModValue<T>;
}

impl IntoModConvert<Val> for ModValue<Val> {
    fn into_mod_convert(self) -> ModValue<Val> {
        self
    }
}
impl IntoModConvert<Val> for Val {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(self)
    }
}
impl IntoModConvert<Val> for f32 {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}
impl IntoModConvert<Val> for i32 {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}
impl IntoModConvert<Val> for Pixel {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}
impl IntoModConvert<Val> for Percent {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}
impl IntoModConvert<Val> for Auto {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}

impl IntoModConvert<Val> for Stretch {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}

impl IntoModConvert<Val> for MinContent {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}

impl IntoModConvert<Val> for MaxContent {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}

impl IntoModConvert<Val> for FitContentPx {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}

impl IntoModConvert<Val> for FitContentPercent {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}

impl IntoModConvert<Val> for FitContent {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}

impl IntoModConvert<Val> for Content {
    fn into_mod_convert(self) -> ModValue<Val> {
        ModValue::Static(<Self as Convert<Val>>::convert(self))
    }
}

impl IntoModConvert<Length> for ModValue<Length> {
    fn into_mod_convert(self) -> ModValue<Length> {
        self
    }
}
impl IntoModConvert<Length> for Length {
    fn into_mod_convert(self) -> ModValue<Length> {
        ModValue::Static(self)
    }
}
impl IntoModConvert<Length> for f32 {
    fn into_mod_convert(self) -> ModValue<Length> {
        ModValue::Static(<Self as Convert<Length>>::convert(self))
    }
}
impl IntoModConvert<Length> for i32 {
    fn into_mod_convert(self) -> ModValue<Length> {
        ModValue::Static(<Self as Convert<Length>>::convert(self))
    }
}
impl IntoModConvert<Length> for Pixel {
    fn into_mod_convert(self) -> ModValue<Length> {
        ModValue::Static(<Self as Convert<Length>>::convert(self))
    }
}
impl IntoModConvert<Length> for Percent {
    fn into_mod_convert(self) -> ModValue<Length> {
        ModValue::Static(<Self as Convert<Length>>::convert(self))
    }
}

impl IntoModConvert<f32> for ModValue<f32> {
    fn into_mod_convert(self) -> ModValue<f32> {
        self
    }
}
impl IntoModConvert<f32> for f32 {
    fn into_mod_convert(self) -> ModValue<f32> {
        ModValue::Static(self)
    }
}
impl IntoModConvert<f32> for i32 {
    fn into_mod_convert(self) -> ModValue<f32> {
        ModValue::Static(<Self as Convert<f32>>::convert(self))
    }
}
impl IntoModConvert<f32> for bool {
    fn into_mod_convert(self) -> ModValue<f32> {
        ModValue::Static(<Self as Convert<f32>>::convert(self))
    }
}

impl IntoModValue<Option<AlignItems>> for AlignItems {
    fn into_mod_value(self) -> ModValue<Option<AlignItems>> {
        ModValue::Static(Some(self))
    }
}

impl IntoModValue<Option<AlignSelf>> for AlignSelf {
    fn into_mod_value(self) -> ModValue<Option<AlignSelf>> {
        ModValue::Static(Some(self))
    }
}

impl IntoModValue<Option<AlignContent>> for AlignContent {
    fn into_mod_value(self) -> ModValue<Option<AlignContent>> {
        ModValue::Static(Some(self))
    }
}

impl IntoModValue<Option<JustifyContent>> for JustifyContent {
    fn into_mod_value(self) -> ModValue<Option<JustifyContent>> {
        ModValue::Static(Some(self))
    }
}

impl IntoModValue<Cow<'static, str>> for &'static str {
    #[inline]
    fn into_mod_value(self) -> ModValue<Cow<'static, str>> {
        ModValue::Static(Cow::Borrowed(self))
    }
}

impl IntoModValue<Cow<'static, str>> for String {
    #[inline]
    fn into_mod_value(self) -> ModValue<Cow<'static, str>> {
        ModValue::Static(Cow::Owned(self))
    }
}

pub trait IntoModResizable {
    fn into_mod_resizable(self) -> ModValue<[bool; 4]>;
}

impl IntoModResizable for ModValue<[bool; 4]> {
    #[inline]
    fn into_mod_resizable(self) -> ModValue<[bool; 4]> {
        self
    }
}

impl IntoModResizable for [bool; 4] {
    #[inline]
    fn into_mod_resizable(self) -> ModValue<[bool; 4]> {
        ModValue::Static(self)
    }
}

impl IntoModResizable for (bool, bool, bool, bool) {
    #[inline]
    fn into_mod_resizable(self) -> ModValue<[bool; 4]> {
        ModValue::Static([self.0, self.1, self.2, self.3])
    }
}

impl IntoModResizable for ReadSignal<[bool; 4]> {
    #[inline]
    fn into_mod_resizable(self) -> ModValue<[bool; 4]> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl IntoModResizable for ReadSignal<(bool, bool, bool, bool)> {
    #[inline]
    fn into_mod_resizable(self) -> ModValue<[bool; 4]> {
        ModValue::Dynamic(Box::new(move || {
            let t = self.get();
            [t.0, t.1, t.2, t.3]
        }))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModValue<T> for ReadSignal<T> {
    #[inline]
    fn into_mod_value(self) -> ModValue<T> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for ReadSignal<Rect<T>> {
    #[inline]
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for ReadSignal<Val>
where
    Val: IntoRect<T>,
{
    #[inline]
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_rect()))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for ReadSignal<Length>
where
    Length: IntoRect<T>,
{
    #[inline]
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_rect()))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModRect<T> for ReadSignal<f32>
where
    f32: IntoRect<T>,
{
    #[inline]
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_rect()))
    }
}

impl<V, H, T> IntoModRect<T> for ReadSignal<(V, H)>
where
    (V, H): IntoRect<T> + Clone + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    #[inline]
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_rect()))
    }
}

impl<Top, Right, Bottom, Left, T> IntoModRect<T> for ReadSignal<(Top, Right, Bottom, Left)>
where
    (Top, Right, Bottom, Left): IntoRect<T> + Clone + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    #[inline]
    fn into_mod_rect(self) -> ModValue<Rect<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_rect()))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for ReadSignal<Size<T>> {
    #[inline]
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for ReadSignal<Val>
where
    Val: IntoSize<T>,
{
    #[inline]
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_size()))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for ReadSignal<Length>
where
    Length: IntoSize<T>,
{
    #[inline]
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_size()))
    }
}

impl<T: Clone + Send + Sync + 'static> IntoModSize<T> for ReadSignal<f32>
where
    f32: IntoSize<T>,
{
    #[inline]
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_size()))
    }
}

impl<W, H, T> IntoModSize<T> for ReadSignal<(W, H)>
where
    (W, H): IntoSize<T> + Clone + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    #[inline]
    fn into_mod_size(self) -> ModValue<Size<T>> {
        ModValue::Dynamic(Box::new(move || self.get().into_size()))
    }
}

impl IntoModCornerRadius for ReadSignal<CornerRadius> {
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl IntoModCornerRadius for ReadSignal<f32> {
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Dynamic(Box::new(move || self.get().into_corner_radius()))
    }
}

impl IntoModCornerRadius for ReadSignal<i32> {
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Dynamic(Box::new(move || self.get().into_corner_radius()))
    }
}

impl<V, H> IntoModCornerRadius for ReadSignal<(V, H)>
where
    (V, H): IntoCornerRadius + Clone + Send + Sync + 'static,
{
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Dynamic(Box::new(move || self.get().into_corner_radius()))
    }
}

impl<TL, TR, BR, BL> IntoModCornerRadius for ReadSignal<(TL, TR, BR, BL)>
where
    (TL, TR, BR, BL): IntoCornerRadius + Clone + Send + Sync + 'static,
{
    #[inline]
    fn into_mod_corner_radius(self) -> ModValue<CornerRadius> {
        ModValue::Dynamic(Box::new(move || self.get().into_corner_radius()))
    }
}

impl<S, T> IntoModConvert<T> for ReadSignal<S>
where
    S: Convert<T> + Clone + Send + Sync + 'static,
    T: Send + Sync + 'static,
{
    #[inline]
    fn into_mod_convert(self) -> ModValue<T> {
        ModValue::Dynamic(Box::new(move || self.get().convert()))
    }
}

pub trait IntoFocusable {
    fn into_focusable(self) -> Focusable;
}

impl IntoFocusable for Focusable {
    #[inline]
    fn into_focusable(self) -> Focusable {
        self
    }
}

impl IntoFocusable for bool {
    #[inline]
    fn into_focusable(self) -> Focusable {
        if self {
            Focusable::Inherit(FocusTrigger::Both)
        } else {
            Focusable::None
        }
    }
}

// 単位の相互キャスト用の中間トレイト
pub trait Convert<T> {
    fn convert(self) -> T;
}

// 具象型からターゲット単位へのキャスト実装
impl Convert<Val> for f32 {
    #[inline]
    fn convert(self) -> Val {
        Val::Px(self)
    }
}
impl Convert<Val> for i32 {
    #[inline]
    fn convert(self) -> Val {
        Val::Px(self as f32)
    }
}
impl Convert<Val> for Pixel {
    #[inline]
    fn convert(self) -> Val {
        Val::Px(self.0)
    }
}
impl Convert<Val> for Percent {
    #[inline]
    fn convert(self) -> Val {
        Val::Percent(self.0)
    }
}
impl Convert<Val> for Auto {
    #[inline]
    fn convert(self) -> Val {
        Val::Auto
    }
}
impl Convert<Val> for Stretch {
    #[inline]
    fn convert(self) -> Val {
        Val::Stretch
    }
}
impl Convert<Val> for MinContent {
    #[inline]
    fn convert(self) -> Val {
        Val::MinContent
    }
}
impl Convert<Val> for MaxContent {
    #[inline]
    fn convert(self) -> Val {
        Val::MaxContent
    }
}
impl Convert<Val> for FitContentPx {
    #[inline]
    fn convert(self) -> Val {
        Val::FitContentPx(self.0)
    }
}
impl Convert<Val> for FitContentPercent {
    #[inline]
    fn convert(self) -> Val {
        Val::FitContentPercent(self.0)
    }
}
impl Convert<Val> for FitContent {
    #[inline]
    fn convert(self) -> Val {
        Val::FitContent
    }
}
impl Convert<Val> for Content {
    #[inline]
    fn convert(self) -> Val {
        Val::Content
    }
}

impl Convert<Length> for f32 {
    #[inline]
    fn convert(self) -> Length {
        Length::Px(self)
    }
}
impl Convert<Length> for i32 {
    #[inline]
    fn convert(self) -> Length {
        Length::Px(self as f32)
    }
}
impl Convert<Length> for Pixel {
    #[inline]
    fn convert(self) -> Length {
        Length::Px(self.0)
    }
}
impl Convert<Length> for Percent {
    #[inline]
    fn convert(self) -> Length {
        Length::Percent(self.0)
    }
}

impl Convert<f32> for f32 {
    #[inline]
    fn convert(self) -> f32 {
        self
    }
}
impl Convert<f32> for i32 {
    #[inline]
    fn convert(self) -> f32 {
        self as f32
    }
}

// Size<T> 用
pub trait IntoSize<T> {
    fn into_size(self) -> Size<T>;
}

// 具象型ごとの単一値(all)実装
impl<T> IntoSize<T> for f32
where
    f32: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}
impl<T> IntoSize<T> for i32
where
    i32: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}
impl<T> IntoSize<T> for Pixel
where
    Pixel: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}
impl<T> IntoSize<T> for Percent
where
    Percent: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}
impl<T> IntoSize<T> for Auto
where
    Auto: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}

impl<T> IntoSize<T> for Stretch
where
    Stretch: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}

impl<T> IntoSize<T> for MinContent
where
    MinContent: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}

impl<T> IntoSize<T> for MaxContent
where
    MaxContent: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}

impl<T> IntoSize<T> for FitContentPx
where
    FitContentPx: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}

impl<T> IntoSize<T> for FitContentPercent
where
    FitContentPercent: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}

impl<T> IntoSize<T> for FitContent
where
    FitContent: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}

impl<T> IntoSize<T> for Content
where
    Content: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        let v = self.convert();
        Size {
            width: v.clone(),
            height: v,
        }
    }
}

// 2連タプル (width, height)
impl<W, H, T> IntoSize<T> for (W, H)
where
    W: Convert<T>,
    H: Convert<T>,
{
    #[inline]
    fn into_size(self) -> Size<T> {
        Size {
            width: self.0.convert(),
            height: self.1.convert(),
        }
    }
}

// Rect<T> 用
pub trait IntoRect<T> {
    fn into_rect(self) -> Rect<T>;
}

// 具象型ごとの単一値(all)実装
impl<T> IntoRect<T> for f32
where
    f32: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let v = self.convert();
        Rect {
            top: v.clone(),
            right: v.clone(),
            bottom: v.clone(),
            left: v,
        }
    }
}
impl<T> IntoRect<T> for i32
where
    i32: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let v = self.convert();
        Rect {
            top: v.clone(),
            right: v.clone(),
            bottom: v.clone(),
            left: v,
        }
    }
}
impl<T> IntoRect<T> for Pixel
where
    Pixel: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let v = self.convert();
        Rect {
            top: v.clone(),
            right: v.clone(),
            bottom: v.clone(),
            left: v,
        }
    }
}
impl<T> IntoRect<T> for Percent
where
    Percent: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let v = self.convert();
        Rect {
            top: v.clone(),
            right: v.clone(),
            bottom: v.clone(),
            left: v,
        }
    }
}

// Auto 単一値 ➔ Rect (4方向すべてを Auto 一括設定)
impl<T> IntoRect<T> for Auto
where
    Auto: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let val = self.convert();
        Rect {
            top: val.clone(),
            right: val.clone(),
            bottom: val.clone(),
            left: val,
        }
    }
}

impl<T> IntoRect<T> for Stretch
where
    Stretch: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let val = self.convert();
        Rect {
            top: val.clone(),
            right: val.clone(),
            bottom: val.clone(),
            left: val,
        }
    }
}

impl<T> IntoRect<T> for MinContent
where
    MinContent: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let val = self.convert();
        Rect {
            top: val.clone(),
            right: val.clone(),
            bottom: val.clone(),
            left: val,
        }
    }
}

impl<T> IntoRect<T> for MaxContent
where
    MaxContent: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let val = self.convert();
        Rect {
            top: val.clone(),
            right: val.clone(),
            bottom: val.clone(),
            left: val,
        }
    }
}

impl<T> IntoRect<T> for FitContentPx
where
    FitContentPx: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let val = self.convert();
        Rect {
            top: val.clone(),
            right: val.clone(),
            bottom: val.clone(),
            left: val,
        }
    }
}

impl<T> IntoRect<T> for FitContentPercent
where
    FitContentPercent: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let val = self.convert();
        Rect {
            top: val.clone(),
            right: val.clone(),
            bottom: val.clone(),
            left: val,
        }
    }
}

impl<T> IntoRect<T> for FitContent
where
    FitContent: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let val = self.convert();
        Rect {
            top: val.clone(),
            right: val.clone(),
            bottom: val.clone(),
            left: val,
        }
    }
}

impl<T> IntoRect<T> for Content
where
    Content: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let val = self.convert();
        Rect {
            top: val.clone(),
            right: val.clone(),
            bottom: val.clone(),
            left: val,
        }
    }
}

// 2連タプル (vertical, horizontal)
impl<V, H, T> IntoRect<T> for (V, H)
where
    V: Convert<T> + Clone,
    H: Convert<T> + Clone,
    T: Clone,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        let vert = self.0.convert();
        let horiz = self.1.convert();
        Rect {
            top: vert.clone(),
            right: horiz.clone(),
            bottom: vert,
            left: horiz,
        }
    }
}

// 4連タプル (top, right, bottom, left)
impl<Top, Right, Bottom, Left, T> IntoRect<T> for (Top, Right, Bottom, Left)
where
    Top: Convert<T>,
    Right: Convert<T>,
    Bottom: Convert<T>,
    Left: Convert<T>,
{
    #[inline]
    fn into_rect(self) -> Rect<T> {
        Rect {
            top: self.0.convert(),
            right: self.1.convert(),
            bottom: self.2.convert(),
            left: self.3.convert(),
        }
    }
}

// Point<T> 用
pub trait IntoPoint<T> {
    fn into_point(self) -> Point<T>;
}

impl<T> IntoPoint<T> for f32
where
    f32: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_point(self) -> Point<T> {
        let v = self.convert();
        Point { x: v.clone(), y: v }
    }
}
impl<T> IntoPoint<T> for i32
where
    i32: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_point(self) -> Point<T> {
        let v = self.convert();
        Point { x: v.clone(), y: v }
    }
}
impl<T> IntoPoint<T> for Pixel
where
    Pixel: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_point(self) -> Point<T> {
        let v = self.convert();
        Point { x: v.clone(), y: v }
    }
}
impl<T> IntoPoint<T> for Percent
where
    Percent: Convert<T>,
    T: Clone,
{
    #[inline]
    fn into_point(self) -> Point<T> {
        let v = self.convert();
        Point { x: v.clone(), y: v }
    }
}

impl<X, Y, T> IntoPoint<T> for (X, Y)
where
    X: Convert<T>,
    Y: Convert<T>,
{
    #[inline]
    fn into_point(self) -> Point<T> {
        Point {
            x: self.0.convert(),
            y: self.1.convert(),
        }
    }
}

// CornerRadius 用
pub trait IntoCornerRadius {
    fn into_corner_radius(self) -> CornerRadius;
}

impl IntoCornerRadius for f32 {
    #[inline]
    fn into_corner_radius(self) -> CornerRadius {
        CornerRadius::all(self)
    }
}
impl IntoCornerRadius for i32 {
    #[inline]
    fn into_corner_radius(self) -> CornerRadius {
        CornerRadius::all(self as f32)
    }
}

impl<V, H> IntoCornerRadius for (V, H)
where
    V: Convert<f32>,
    H: Convert<f32>,
{
    #[inline]
    fn into_corner_radius(self) -> CornerRadius {
        CornerRadius::symmetric(self.0.convert(), self.1.convert())
    }
}

impl<TL, TR, BR, BL> IntoCornerRadius for (TL, TR, BR, BL)
where
    TL: Convert<f32>,
    TR: Convert<f32>,
    BR: Convert<f32>,
    BL: Convert<f32>,
{
    #[inline]
    fn into_corner_radius(self) -> CornerRadius {
        CornerRadius {
            top_left: self.0.convert(),
            top_right: self.1.convert(),
            bottom_right: self.2.convert(),
            bottom_left: self.3.convert(),
        }
    }
}

// LayoutPoint（BoxShadow 等のオフセット）用
pub trait IntoLayoutPoint {
    fn into_layout_point(self) -> LayoutPoint;
}

impl IntoLayoutPoint for f32 {
    #[inline]
    fn into_layout_point(self) -> LayoutPoint {
        LayoutPoint { x: self, y: self }
    }
}
impl IntoLayoutPoint for i32 {
    #[inline]
    fn into_layout_point(self) -> LayoutPoint {
        LayoutPoint {
            x: self as f32,
            y: self as f32,
        }
    }
}

impl<X, Y> IntoLayoutPoint for (X, Y)
where
    X: Convert<f32>,
    Y: Convert<f32>,
{
    #[inline]
    fn into_layout_point(self) -> LayoutPoint {
        LayoutPoint {
            x: self.0.convert(),
            y: self.1.convert(),
        }
    }
}

// Val 自身から Val への同一変換を実装
impl Convert<Val> for Val {
    #[inline]
    fn convert(self) -> Val {
        self
    }
}

// Length 自身から Length への同一変換を実装
impl Convert<Length> for Length {
    #[inline]
    fn convert(self) -> Length {
        self
    }
}

// bool から f32 への変換 (true ➔ 1.0f32, false ➔ 0.0f32)
impl Convert<f32> for bool {
    #[inline]
    fn convert(self) -> f32 {
        if self { 1.0 } else { 0.0 }
    }
}

// 汎用の変換トレイト（T は中身の型、M はマーカー）
pub trait IntoOptionProp<T, Marker> {
    fn into_option_prop(self) -> Prop<Option<T>>;
}

// マーカー構造体
pub struct DirectMarker;
pub struct ValueMarker;
pub struct ClosureOptMarker;
pub struct ClosureValueMarker;
pub struct SignalOptMarker;
pub struct SignalValueMarker;
pub struct PropMarker;
pub struct PropValueMarker;
pub struct NoneMarker;

// Option<T> そのまま
impl<T: 'static> IntoOptionProp<T, DirectMarker> for Option<T> {
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Static(self)
    }
}

// T 単体（自動で Some に包む）
impl<T: 'static> IntoOptionProp<T, ValueMarker> for T {
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Static(Some(self))
    }
}

// Option<T> を返すクロージャ
impl<T: 'static, F> IntoOptionProp<T, ClosureOptMarker> for F
where
    F: Fn() -> Option<T> + 'static,
{
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(self))
    }
}

// T を直接返すクロージャ
impl<T: 'static, F> IntoOptionProp<T, ClosureValueMarker> for F
where
    F: Fn() -> T + 'static,
{
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(move || Some(self())))
    }
}

// Signal<Option<T>>
impl<T: Clone + 'static> IntoOptionProp<T, SignalOptMarker> for ReadSignal<Option<T>> {
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(move || self.get()))
    }
}

// Signal<T>
impl<T: Clone + 'static> IntoOptionProp<T, SignalValueMarker> for ReadSignal<T> {
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(move || Some(self.get())))
    }
}

// Prop<Option<T>> そのまま
impl<T: 'static> IntoOptionProp<T, PropMarker> for Prop<Option<T>> {
    fn into_option_prop(self) -> Prop<Option<T>> {
        self
    }
}

// Prop<T>（Some に包む）
impl<T: 'static> IntoOptionProp<T, PropValueMarker> for Prop<T> {
    fn into_option_prop(self) -> Prop<Option<T>> {
        match self {
            Prop::None => Prop::None,
            Prop::Static(val) => Prop::Static(Some(val)),
            Prop::Dynamic(f) => Prop::Dynamic(Box::new(move || Some(f()))),
        }
    }
}

// ()（None として扱う）
impl<T: 'static> IntoOptionProp<T, NoneMarker> for () {
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Static(None)
    }
}

// =============================================================
// =============================================================
pub trait ProvidedFn<Args, Out>: Send + Sync + 'static {
    fn call(&self, cx: &mut Context) -> Out;
}

impl<Out, F> ProvidedFn<(), Out> for F
where
    F: Fn() -> Out + Send + Sync + 'static,
{
    fn call(&self, _cx: &mut Context) -> Out {
        self()
    }
}

macro_rules! impl_provided_fn {
    ($($P:ident : $p:ident),+ $(,)?) => {
        impl<$($P,)+ Out, F> ProvidedFn<($($P,)+), Out> for F
        where
            $($P: 'static,)+
            F: Fn($(&$P),+) -> Out + Send + Sync + 'static,
        {
            fn call(&self, cx: &mut Context) -> Out {
                let f = self;
                // 先にすべてのシグナルを取り出して cx の可変借用を終わらせる
                $(let $p = cx.use_r_provided::<$P>();)+
                impl_provided_fn!(@nest f, []; $($p),+)
            }
        }
    };

    // 先頭から順に .with() で開いて変数を蓄積
    (@nest $f:ident, [$($acc:ident),*]; $head_p:ident, $($tail_p:ident),+) => {
        $head_p.with(|$head_p| {
            impl_provided_fn!(@nest $f, [$($acc,)* $head_p]; $($tail_p),+)
        })
    };

    // 最後の1個を開いたらクロージャを実行
    (@nest $f:ident, [$($acc:ident),*]; $last_p:ident) => {
        $last_p.with(|$last_p| {
            $f($($acc,)* $last_p)
        })
    };
}

impl_provided_fn!(P1: p1);
impl_provided_fn!(P1: p1, P2: p2);
impl_provided_fn!(P1: p1, P2: p2, P3: p3);
impl_provided_fn!(P1: p1, P2: p2, P3: p3, P4: p4);
impl_provided_fn!(P1: p1, P2: p2, P3: p3, P4: p4, P5: p5);
impl_provided_fn!(P1: p1, P2: p2, P3: p3, P4: p4, P5: p5, P6: p6);
impl_provided_fn!(P1: p1, P2: p2, P3: p3, P4: p4, P5: p5, P6: p6, P7: p7);
impl_provided_fn!(P1: p1, P2: p2, P3: p3, P4: p4, P5: p5, P6: p6, P7: p7, P8: p8);
impl_provided_fn!(P1: p1, P2: p2, P3: p3, P4: p4, P5: p5, P6: p6, P7: p7, P8: p8, P9: p9);
impl_provided_fn!(P1: p1, P2: p2, P3: p3, P4: p4, P5: p5, P6: p6, P7: p7, P8: p8, P9: p9, P10: p10);
