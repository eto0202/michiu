#![expect(clippy::cast_precision_loss)]

use crate::{
    AlignContent, AlignItems, AlignSelf, Auto, Content, CornerRadius, FitContent,
    FitContentPercent, FitContentPx, FocusTrigger, Focusable, FontFamily, FontWeight,
    JustifyContent, LayoutPoint, Length, LetterSpacing, MaxContent, MinContent, Percent, Pixel,
    Point, Rect, Size, Stretch, Val,
};
use std::borrow::Cow;

// -------------------------------------------------------------
// 基本 From 変換
impl From<Length> for f32 {
    #[inline]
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

impl From<f32> for Val {
    #[inline]
    fn from(val: f32) -> Self {
        Self::Px(val)
    }
}

impl From<&'static str> for FontFamily {
    #[inline]
    fn from(s: &'static str) -> Self {
        Self::Name(Cow::Borrowed(s))
    }
}

impl From<String> for FontFamily {
    #[inline]
    fn from(s: String) -> Self {
        Self::Name(Cow::Owned(s))
    }
}

impl From<bool> for Focusable {
    #[inline]
    fn from(b: bool) -> Self {
        if b {
            Self::Inherit(FocusTrigger::Both)
        } else {
            Self::None
        }
    }
}

// -------------------------------------------------------------
// スカラー・単位変換（IntoUnit / Convert）
/// A trait that represents only non-identity transformations (by not implementing `T -> T`, it prevents a conflict with the DirectMarker in `IntoMod`)
pub trait IntoUnit<T> {
    fn into_unit(self) -> T;
}

/// Traits for static unit casts that include the same conversion (for tuple conversions and static arguments such as `r_right`, etc.)
pub trait Convert<T> {
    fn convert(self) -> T;
}

macro_rules! impl_convert {
    // 非同一変換（IntoUnit と Convert の両方を実装）
    ($src:ty => $dst:ty, |$v:ident| $body:expr) => {
        impl IntoUnit<$dst> for $src {
            #[inline]
            fn into_unit(self) -> $dst {
                let $v = self;
                $body
            }
        }
        impl Convert<$dst> for $src {
            #[inline]
            fn convert(self) -> $dst {
                let $v = self;
                $body
            }
        }
    };
    // 同一変換（Convert のみ）
    (self $ty:ty) => {
        impl Convert<$ty> for $ty {
            #[inline]
            fn convert(self) -> $ty {
                self
            }
        }
    };
}

// Val
impl_convert!(self Val);
impl_convert!(f32 => Val, |v| Val::Px(v));
impl_convert!(i32 => Val, |v| Val::Px(v as f32));
impl_convert!(Pixel => Val, |v| Val::Px(v.0));
impl_convert!(Percent => Val, |v| Val::Percent(v.0));
impl_convert!(Auto => Val, |_v| Val::Auto);
impl_convert!(Stretch => Val, |_v| Val::Stretch);
impl_convert!(MinContent => Val, |_v| Val::MinContent);
impl_convert!(MaxContent => Val, |_v| Val::MaxContent);
impl_convert!(FitContentPx => Val, |v| Val::FitContentPx(v.0));
impl_convert!(FitContentPercent => Val, |v| Val::FitContentPercent(v.0));
impl_convert!(FitContent => Val, |_v| Val::FitContent);
impl_convert!(Content => Val, |_v| Val::Content);

// Length
impl_convert!(self Length);
impl_convert!(f32 => Length, |v| Length::Px(v));
impl_convert!(i32 => Length, |v| Length::Px(v as f32));
impl_convert!(Pixel => Length, |v| Length::Px(v.0));
impl_convert!(Percent => Length, |v| Length::Percent(v.0));

// f32
impl_convert!(self f32);
impl_convert!(i32 => f32, |v| v as f32);
impl_convert!(bool => f32, |v| if v { 1.0 } else { 0.0 });

// ドメイン単位・Enumの Option ラップ・文字列等
impl_convert!(self FontWeight);
impl_convert!(u16 => FontWeight, |v| FontWeight(v));

impl_convert!(self LetterSpacing);
impl_convert!(f32 => LetterSpacing, |v| LetterSpacing(v));

impl_convert!(self FontFamily);
impl_convert!(&'static str => FontFamily, |s| FontFamily::Name(Cow::Borrowed(s)));
impl_convert!(String => FontFamily, |s| FontFamily::Name(Cow::Owned(s)));
impl_convert!(Cow<'static, str> => FontFamily, |s| FontFamily::Name(s));

impl_convert!(self [bool; 4]);
impl_convert!((bool, bool, bool, bool) => [bool; 4], |t| [t.0, t.1, t.2, t.3]);

impl_convert!(AlignItems => Option<AlignItems>, |v| Some(v));
impl_convert!(AlignSelf => Option<AlignSelf>, |v| Some(v));
impl_convert!(AlignContent => Option<AlignContent>, |v| Some(v));
impl_convert!(JustifyContent => Option<JustifyContent>, |v| Some(v));

impl_convert!(&'static str => Cow<'static, str>, |s| Cow::Borrowed(s));
impl_convert!(String => Cow<'static, str>, |s| Cow::Owned(s));

// -------------------------------------------------------------
// 幾何・レイアウトコンテナ変換
pub trait IntoSize<T> {
    fn into_size(self) -> Size<T>;
}

pub trait IntoRect<T> {
    fn into_rect(self) -> Rect<T>;
}

pub trait IntoPoint<T> {
    fn into_point(self) -> Point<T>;
}

macro_rules! impl_unit_containers {
    ($($src:ty),+ $(,)?) => {
        $(
            impl<T> IntoSize<T> for $src
            where
                $src: Convert<T>,
                T: Clone,
            {
                #[inline]
                fn into_size(self) -> Size<T> {
                    let v = self.convert();
                    Size { width: v.clone(), height: v }
                }
            }

            impl<T> IntoRect<T> for $src
            where
                $src: Convert<T>,
                T: Clone,
            {
                #[inline]
                fn into_rect(self) -> Rect<T> {
                    let v = self.convert();
                    Rect { top: v.clone(), right: v.clone(), bottom: v.clone(), left: v }
                }
            }

            impl<T> IntoPoint<T> for $src
            where
                $src: Convert<T>,
                T: Clone,
            {
                #[inline]
                fn into_point(self) -> Point<T> {
                    let v = self.convert();
                    Point { x: v.clone(), y: v }
                }
            }
        )+
    };
}

// 12種類の単位型（
// TODO: Val/Length/f32 の単一値展開は IntoMod の DirectMarker / UnitMarker に任せるか、
// Val/Length を入れる場合は IntoRect<Length> 等との衝突がないためここに加えてもOK
impl_unit_containers!(
    f32,
    i32,
    Pixel,
    Percent,
    Auto,
    Stretch,
    MinContent,
    MaxContent,
    FitContentPx,
    FitContentPercent,
    FitContent,
    Content,
);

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

impl<V, H, T> IntoRect<T> for (V, H)
where
    V: Convert<T>,
    H: Convert<T>,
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
