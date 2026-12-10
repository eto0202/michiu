use crate::{
    CornerRadius, IntoCornerRadius, IntoPoint, IntoRect, IntoSize, IntoUnit, ModValue, Point,
    ProvidedFn, ReadSignal, Rect, Size, with_context,
};
use std::marker::PhantomData;

pub trait IntoMod<T, M> {
    fn into_mod(self) -> ModValue<T>;
}

pub struct ModValueMarker;

pub struct DirectMarker;
pub struct SignalDirectMarker;
pub struct ClosureDirectMarker;
pub struct ProvidedDirectMarker<Args>(PhantomData<Args>);

pub struct UnitMarker;
pub struct SignalUnitMarker;
pub struct ClosureUnitMarker;
pub struct ProvidedUnitMarker<Args>(PhantomData<Args>);

pub struct RectMarker;
pub struct SignalRectMarker;
pub struct ClosureRectMarker;
pub struct ProvidedRectMarker<Args>(PhantomData<Args>);

pub struct SizeMarker;
pub struct SignalSizeMarker;
pub struct ClosureSizeMarker;
pub struct ProvidedSizeMarker<Args>(PhantomData<Args>);

pub struct PointMarker;
pub struct SignalPointMarker;
pub struct ClosurePointMarker;
pub struct ProvidedPointMarker<Args>(PhantomData<Args>);

pub struct CornerRadiusMarker;
pub struct SignalCornerRadiusMarker;
pub struct ClosureCornerRadiusMarker;
pub struct ProvidedCornerRadiusMarker<Args>(PhantomData<Args>);

// -------------------------------------------------------------
// ModValue<T> そのまま
// -------------------------------------------------------------

impl<T> IntoMod<T, ModValueMarker> for ModValue<T> {
    #[inline]
    fn into_mod(self) -> ModValue<T> {
        self
    }
}

// -------------------------------------------------------------
// 任意の型 T（静的値 / Signal / 0引数クロージャ / DI注入）
// -------------------------------------------------------------

impl<T> IntoMod<T, DirectMarker> for T {
    #[inline]
    fn into_mod(self) -> ModValue<T> {
        ModValue::Static(self)
    }
}

impl<T: Clone + Send + Sync + 'static> IntoMod<T, SignalDirectMarker> for ReadSignal<T> {
    #[inline]
    fn into_mod(self) -> ModValue<T> {
        ModValue::Dynamic(Box::new(move || self.get()))
    }
}

impl<F, T> IntoMod<T, ClosureDirectMarker> for F
where
    F: Fn() -> T + Send + Sync + 'static,
{
    #[inline]
    fn into_mod(self) -> ModValue<T> {
        ModValue::Dynamic(Box::new(self))
    }
}

impl<F, Args, T> IntoMod<T, ProvidedDirectMarker<Args>> for F
where
    F: ProvidedFn<Args, Output = T>,
    T: 'static,
{
    #[inline]
    fn into_mod(self) -> ModValue<T> {
        ModValue::Dynamic(Box::new(move || with_context(|cx| self.call(cx))))
    }
}

// -------------------------------------------------------------
// 汎用展開マクロ：変換トレイトを経由する4パターン（静的 / Signal / 0引数 / DI）
// -------------------------------------------------------------

macro_rules! impl_into_mod_via {
    (
        target: $target:ty,
        trait_bound: $bound:path,
        method: $method:ident,
        markers: ($m_static:ident, $m_sig:ident, $m_fn:ident, $m_di:ident)
        $(, generics: [$($gen:ident),+])?
    ) => {
        impl<S, $($($gen,)+)?> IntoMod<$target, $m_static> for S
        where
            S: $bound,
        {
            #[inline]
            fn into_mod(self) -> ModValue<$target> {
                ModValue::Static(self.$method())
            }
        }

        impl<S, $($($gen,)+)?> IntoMod<$target, $m_sig> for ReadSignal<S>
        where
            S: $bound + Clone + Send + Sync + 'static,
            $($($gen: 'static,)+)?
        {
            #[inline]
            fn into_mod(self) -> ModValue<$target> {
                ModValue::Dynamic(Box::new(move || self.get().$method()))
            }
        }

        impl<F, S, $($($gen,)+)?> IntoMod<$target, $m_fn> for F
        where
            F: Fn() -> S + Send + Sync + 'static,
            S: $bound,
            $($($gen: 'static,)+)?
        {
            #[inline]
            fn into_mod(self) -> ModValue<$target> {
                ModValue::Dynamic(Box::new(move || self().$method()))
            }
        }

        impl<F, Args, $($($gen,)+)?> IntoMod<$target, $m_di<Args>> for F
        where
            F: ProvidedFn<Args>,
            F::Output: $bound,
            $($($gen: 'static,)+)?
        {
            #[inline]
            fn into_mod(self) -> ModValue<$target> {
                ModValue::Dynamic(Box::new(move || with_context(|cx| self.call(cx).$method())))
            }
        }
    };
}

impl_into_mod_via!(
    target: T,
    trait_bound: IntoUnit<T>,
    method: into_unit,
    markers: (UnitMarker, SignalUnitMarker, ClosureUnitMarker, ProvidedUnitMarker),
    generics: [T]
);

impl_into_mod_via!(
    target: Rect<T>,
    trait_bound: IntoRect<T>,
    method: into_rect,
    markers: (RectMarker, SignalRectMarker, ClosureRectMarker, ProvidedRectMarker),
    generics: [T]
);

impl_into_mod_via!(
    target: Size<T>,
    trait_bound: IntoSize<T>,
    method: into_size,
    markers: (SizeMarker, SignalSizeMarker, ClosureSizeMarker, ProvidedSizeMarker),
    generics: [T]
);

impl_into_mod_via!(
    target: Point<T>,
    trait_bound: IntoPoint<T>,
    method: into_point,
    markers: (PointMarker, SignalPointMarker, ClosurePointMarker, ProvidedPointMarker),
    generics: [T]
);

impl_into_mod_via!(
    target: CornerRadius,
    trait_bound: IntoCornerRadius,
    method: into_corner_radius,
    markers: (CornerRadiusMarker, SignalCornerRadiusMarker, ClosureCornerRadiusMarker, ProvidedCornerRadiusMarker)
);
