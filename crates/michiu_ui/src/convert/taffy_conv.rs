use crate::{
    AlignContent, AlignItems, AlignSelf, BoxSizing, Direction, Display, FlexDirection, FlexWrap,
    JustifyContent, LayoutOverflow, Length, Overflow, Point, Position, Rect, Size, TextAlign, Val,
};
use taffy::{ExpandedDimension, ExpandedLengthPercentage, ExpandedLengthPercentageAuto};

macro_rules! impl_taffy_enum {
    // 1対1の完全一致 enum
    ($local:ty => $taffy:ty { $($variant:ident),+ $(,)? }) => {
        impl From<$local> for $taffy {
            #[inline]
            fn from(v: $local) -> Self {
                match v {
                    $(<$local>::$variant => Self::$variant,)+
                }
            }
        }

        impl From<$taffy> for $local {
            #[inline]
            fn from(t: $taffy) -> Self {
                match t {
                    $(<$taffy>::$variant => Self::$variant,)+
                }
            }
        }
    };

    // associated const 形式（taffy::AlignItems 等）＋フォールバック付き
    ($local:ty => $taffy:ty, fallback: $l_fallback:ident => $t_fallback:ident {
        $($l_var:ident => $t_const:ident),+ $(,)?
    }) => {
            impl From<$local> for $taffy {
                #[inline]
                fn from(v: $local) -> Self {
                    match v {
                        $(<$local>::$l_var => Self::$t_const,)+
                        <$local>::$l_fallback => Self::$t_fallback,
                    }
                }
            }

            impl From<$taffy> for $local {
                #[inline]
                fn from(t: $taffy) -> Self {
                    match t {
                        $(<$taffy>::$t_const => Self::$l_var,)+
                        _ => Self::$l_fallback,
                    }
                }
            }
        };
}

impl<T, U: From<T>> From<Size<T>> for taffy::Size<U> {
    #[inline]
    fn from(s: Size<T>) -> Self {
        Self {
            width: U::from(s.width),
            height: U::from(s.height),
        }
    }
}

impl<T, U: From<T>> From<taffy::Size<T>> for Size<U> {
    #[inline]
    fn from(s: taffy::Size<T>) -> Self {
        Self {
            width: U::from(s.width),
            height: U::from(s.height),
        }
    }
}

impl<T, U: From<T>> From<Rect<T>> for taffy::Rect<U> {
    #[inline]
    fn from(r: Rect<T>) -> Self {
        Self {
            top: U::from(r.top),
            right: U::from(r.right),
            bottom: U::from(r.bottom),
            left: U::from(r.left),
        }
    }
}

impl<T, U: From<T>> From<taffy::Rect<T>> for Rect<U> {
    #[inline]
    fn from(r: taffy::Rect<T>) -> Self {
        Self {
            top: U::from(r.top),
            right: U::from(r.right),
            bottom: U::from(r.bottom),
            left: U::from(r.left),
        }
    }
}

impl<T, U: From<T>> From<Point<T>> for taffy::Point<U> {
    #[inline]
    fn from(p: Point<T>) -> Self {
        Self {
            x: U::from(p.x),
            y: U::from(p.y),
        }
    }
}

impl<T, U: From<T>> From<taffy::Point<T>> for Point<U> {
    #[inline]
    fn from(p: taffy::Point<T>) -> Self {
        Self {
            x: U::from(p.x),
            y: U::from(p.y),
        }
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
    fn from(t: taffy::LengthPercentage) -> Self {
        match t.expand() {
            ExpandedLengthPercentage::Percent(v) => Self::Percent(v * 100.0),
            ExpandedLengthPercentage::Length(v) => Self::Px(v),
            ExpandedLengthPercentage::Calc(_) => Self::Px(0.0),
        }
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

impl_taffy_enum!(Position => taffy::Position { Relative, Absolute, Static, Fixed, Sticky });
impl_taffy_enum!(BoxSizing => taffy::BoxSizing { BorderBox, ContentBox });
impl_taffy_enum!(Direction => taffy::Direction { Ltr, Rtl });
impl_taffy_enum!(Overflow => taffy::Overflow { Visible, Hidden, Scroll, Clip });
impl_taffy_enum!(FlexDirection => taffy::FlexDirection { Row, Column, RowReverse, ColumnReverse });
impl_taffy_enum!(FlexWrap => taffy::FlexWrap { NoWrap, Wrap, WrapReverse, Balance, BalanceReverse });

impl_taffy_enum!(AlignItems => taffy::AlignItems, fallback: Stretch => STRETCH {
    Normal => NORMAL,
    Start => START,
    End => END,
    FlexStart => FLEX_START,
    FlexEnd => FLEX_END,
    Center => CENTER,
    Baseline => BASELINE,
    SafeStart => SAFE_START,
    SafeEnd => SAFE_END,
    SafeFlexStart => SAFE_FLEX_START,
    SafeFlexEnd => SAFE_FLEX_END,
    SafeCenter => SAFE_CENTER,
    SelfStart => SELF_START,
    SelfEnd => SELF_END,
});

impl_taffy_enum!(AlignSelf => taffy::AlignSelf, fallback: Stretch => STRETCH {
    Start => START,
    End => END,
    Center => CENTER,
    Baseline => BASELINE,
    FlexStart => FLEX_START,
    FlexEnd => FLEX_END,
    SafeStart => SAFE_START,
    SafeEnd => SAFE_END,
    SafeFlexStart => SAFE_FLEX_START,
    SafeFlexEnd => SAFE_FLEX_END,
    SafeCenter => SAFE_CENTER,
    SelfStart => SELF_START,
    SelfEnd => SELF_END,
});

impl_taffy_enum!(JustifyContent => taffy::JustifyContent, fallback: Stretch => STRETCH {
    Normal => NORMAL,
    Start => START,
    End => END,
    Center => CENTER,
    SpaceBetween => SPACE_BETWEEN,
    SpaceAround => SPACE_AROUND,
    SpaceEvenly => SPACE_EVENLY,
    FlexStart => FLEX_START,
    FlexEnd => FLEX_END,
    SafeStart => SAFE_START,
    SafeEnd => SAFE_END,
    SafeFlexStart => SAFE_FLEX_START,
    SafeFlexEnd => SAFE_FLEX_END,
    SafeCenter => SAFE_CENTER,
});

impl_taffy_enum!(AlignContent => taffy::AlignContent, fallback: Stretch => STRETCH {
    Normal => NORMAL,
    Start => START,
    End => END,
    Center => CENTER,
    SpaceBetween => SPACE_BETWEEN,
    SpaceAround => SPACE_AROUND,
    SpaceEvenly => SPACE_EVENLY,
    FlexStart => FLEX_START,
    FlexEnd => FLEX_END,
    SafeStart => SAFE_START,
    SafeEnd => SAFE_END,
    SafeFlexStart => SAFE_FLEX_START,
    SafeFlexEnd => SAFE_FLEX_END,
    SafeCenter => SAFE_CENTER,
});
