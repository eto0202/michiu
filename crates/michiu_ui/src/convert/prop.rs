use smallvec::SmallVec;

use crate::{
    DebugStore, EffectCategory, Entity, MichiuTrace, MichiuUiError, ModValue, Modifier, Prop,
    ProvidedFn, ReadSignal, Transform, trace_error, with_context,
};
use std::{borrow::Cow, fmt::Display, marker::PhantomData, rc::Rc};

// =============================================================
// IntoProp<T, M>（汎用：静的 / Option / ModValue / Signal / 0引数 / DI）
pub trait IntoProp<T, M> {
    fn into_prop(self) -> Prop<T>;
}

pub struct PropSelfMarker;
pub struct PropValueMarker;
pub struct PropOptionMarker;
pub struct PropModValueMarker;
pub struct PropSignalMarker;
pub struct PropClosureMarker;
pub struct PropProvidedMarker<Args>(PhantomData<Args>);

// 型固有ショートカット用マーカー
pub struct PropRefModifierMarker;
pub struct PropMatrixMarker;
pub struct PropStrMarker;
pub struct PropStringMarker;

impl<T> IntoProp<T, PropSelfMarker> for Prop<T> {
    #[inline]
    fn into_prop(self) -> Prop<T> {
        self
    }
}

impl<T> IntoProp<T, PropValueMarker> for T {
    #[inline]
    fn into_prop(self) -> Prop<T> {
        Prop::Static(self)
    }
}

impl<T> IntoProp<T, PropOptionMarker> for Option<T> {
    #[inline]
    fn into_prop(self) -> Prop<T> {
        match self {
            Some(v) => Prop::Static(v),
            None => Prop::None,
        }
    }
}

impl<T: 'static> IntoProp<T, PropModValueMarker> for ModValue<T> {
    #[inline]
    fn into_prop(self) -> Prop<T> {
        match self {
            ModValue::Static(v) => Prop::Static(v),
            ModValue::Dynamic(getter) => Prop::Dynamic(Box::new(getter)),
        }
    }
}

impl<T: Clone + 'static> IntoProp<T, PropSignalMarker> for ReadSignal<T> {
    #[inline]
    fn into_prop(self) -> Prop<T> {
        Prop::Dynamic(Box::new(move || self.get()))
    }
}

impl<F, T> IntoProp<T, PropClosureMarker> for F
where
    F: Fn() -> T + 'static,
{
    #[inline]
    fn into_prop(self) -> Prop<T> {
        Prop::Dynamic(Box::new(self))
    }
}

impl<F, Args, T> IntoProp<T, PropProvidedMarker<Args>> for F
where
    F: ProvidedFn<Args, Output = T>,
    T: 'static,
{
    #[inline]
    fn into_prop(self) -> Prop<T> {
        Prop::Dynamic(Box::new(move || with_context(|cx| self.call(cx))))
    }
}

// 便利変換（&Modifier, [[f32; 4]; 4], &str, String）
impl IntoProp<Modifier, PropRefModifierMarker> for &Modifier {
    #[inline]
    fn into_prop(self) -> Prop<Modifier> {
        Prop::Static(self.clone())
    }
}

impl IntoProp<Transform, PropMatrixMarker> for [[f32; 4]; 4] {
    #[inline]
    fn into_prop(self) -> Prop<Transform> {
        Prop::Static(Transform { matrix: self })
    }
}

impl IntoProp<Cow<'static, str>, PropStrMarker> for &'static str {
    #[inline]
    fn into_prop(self) -> Prop<Cow<'static, str>> {
        Prop::Static(Cow::Borrowed(self))
    }
}

impl IntoProp<Cow<'static, str>, PropStringMarker> for String {
    #[inline]
    fn into_prop(self) -> Prop<Cow<'static, str>> {
        Prop::Static(Cow::Owned(self))
    }
}

// ModValue -> Prop の From が引き続き必要な箇所向け
impl<T: 'static> From<ModValue<T>> for Prop<T> {
    #[inline]
    fn from(val: ModValue<T>) -> Self {
        match val {
            ModValue::Static(v) => Self::Static(v),
            ModValue::Dynamic(getter) => Self::Dynamic(Box::new(getter)),
        }
    }
}

// =============================================================
// IntoTextProp<M>（テキスト専用：Display Signal・Into<Cow> クロージャ/DI 対応）
pub trait IntoTextProp<M> {
    fn into_text_prop(self) -> Prop<Cow<'static, str>>;
}

pub struct TextPropMarker;
pub struct TextOptionMarker;
pub struct TextModValueMarker;
pub struct TextIntoMarker;
pub struct TextSignalMarker;
pub struct TextClosureMarker;
pub struct TextProvidedMarker<Args>(PhantomData<Args>);

impl IntoTextProp<TextPropMarker> for Prop<Cow<'static, str>> {
    #[inline]
    fn into_text_prop(self) -> Prop<Cow<'static, str>> {
        self
    }
}

impl IntoTextProp<TextOptionMarker> for Option<Cow<'static, str>> {
    #[inline]
    fn into_text_prop(self) -> Prop<Cow<'static, str>> {
        match self {
            Some(v) => Prop::Static(v),
            None => Prop::None,
        }
    }
}

impl IntoTextProp<TextModValueMarker> for ModValue<Cow<'static, str>> {
    #[inline]
    fn into_text_prop(self) -> Prop<Cow<'static, str>> {
        self.into()
    }
}

impl<S: Into<Cow<'static, str>>> IntoTextProp<TextIntoMarker> for S {
    #[inline]
    fn into_text_prop(self) -> Prop<Cow<'static, str>> {
        Prop::Static(self.into())
    }
}

impl<D: Display + Clone + 'static> IntoTextProp<TextSignalMarker> for ReadSignal<D> {
    #[inline]
    fn into_text_prop(self) -> Prop<Cow<'static, str>> {
        Prop::Dynamic(Box::new(move || self.get().to_string().into()))
    }
}

impl<F, S> IntoTextProp<TextClosureMarker> for F
where
    F: Fn() -> S + 'static,
    S: Into<Cow<'static, str>>,
{
    #[inline]
    fn into_text_prop(self) -> Prop<Cow<'static, str>> {
        Prop::Dynamic(Box::new(move || self().into()))
    }
}

impl<F, Args> IntoTextProp<TextProvidedMarker<Args>> for F
where
    F: ProvidedFn<Args>,
    F::Output: Into<Cow<'static, str>>,
{
    #[inline]
    fn into_text_prop(self) -> Prop<Cow<'static, str>> {
        Prop::Dynamic(Box::new(move || with_context(|cx| self.call(cx).into())))
    }
}

// =============================================================
// IntoOptionProp<T, M>（Option<T> 用：a11y 等）
pub trait IntoOptionProp<T, M> {
    fn into_option_prop(self) -> Prop<Option<T>>;
}

pub struct OptDirectMarker;
pub struct OptValueMarker;
pub struct OptNoneMarker;
pub struct OptPropMarker;
pub struct OptPropValueMarker;
pub struct OptModMarker;
pub struct OptModValueMarker;
pub struct OptSignalMarker;
pub struct OptSignalValueMarker;
pub struct OptClosureMarker;
pub struct OptClosureValueMarker;
pub struct OptProvidedMarker<Args>(PhantomData<Args>);
pub struct OptProvidedValueMarker<Args>(PhantomData<Args>);

impl<T: 'static> IntoOptionProp<T, OptDirectMarker> for Option<T> {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Static(self)
    }
}

impl<T: 'static> IntoOptionProp<T, OptValueMarker> for T {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Static(Some(self))
    }
}

impl<T: 'static> IntoOptionProp<T, OptNoneMarker> for () {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Static(None)
    }
}

impl<T: 'static> IntoOptionProp<T, OptPropMarker> for Prop<Option<T>> {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        self
    }
}

impl<T: 'static> IntoOptionProp<T, OptPropValueMarker> for Prop<T> {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        match self {
            Prop::None => Prop::None,
            Prop::Static(val) => Prop::Static(Some(val)),
            Prop::Dynamic(f) => Prop::Dynamic(Box::new(move || Some(f()))),
        }
    }
}

impl<T: 'static> IntoOptionProp<T, OptModMarker> for ModValue<Option<T>> {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        self.into()
    }
}

impl<T: 'static> IntoOptionProp<T, OptModValueMarker> for ModValue<T> {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        match self {
            ModValue::Static(val) => Prop::Static(Some(val)),
            ModValue::Dynamic(f) => Prop::Dynamic(Box::new(move || Some(f()))),
        }
    }
}

impl<T: Clone + 'static> IntoOptionProp<T, OptSignalMarker> for ReadSignal<Option<T>> {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(move || self.get()))
    }
}

impl<T: Clone + 'static> IntoOptionProp<T, OptSignalValueMarker> for ReadSignal<T> {
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(move || Some(self.get())))
    }
}

impl<T: 'static, F> IntoOptionProp<T, OptClosureMarker> for F
where
    F: Fn() -> Option<T> + 'static,
{
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(self))
    }
}

impl<T: 'static, F> IntoOptionProp<T, OptClosureValueMarker> for F
where
    F: Fn() -> T + 'static,
{
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(move || Some(self())))
    }
}

impl<T: 'static, F, Args> IntoOptionProp<T, OptProvidedMarker<Args>> for F
where
    F: ProvidedFn<Args, Output = Option<T>>,
{
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(move || with_context(|cx| self.call(cx))))
    }
}

impl<T: 'static, F, Args> IntoOptionProp<T, OptProvidedValueMarker<Args>> for F
where
    F: ProvidedFn<Args, Output = T>,
{
    #[inline]
    fn into_option_prop(self) -> Prop<Option<T>> {
        Prop::Dynamic(Box::new(move || Some(with_context(|cx| self.call(cx)))))
    }
}

// =============================================================
// IntoEffectProp<T, M>（T がジェネリックな effect_with / create_effect_with 用）
pub trait IntoEffectProp<T, M> {
    fn into_effect_prop(self) -> Prop<T>;
}

impl<T> IntoEffectProp<T, PropSelfMarker> for Prop<T> {
    #[inline]
    fn into_effect_prop(self) -> Prop<T> {
        self
    }
}

impl<T> IntoEffectProp<T, PropOptionMarker> for Option<T> {
    #[inline]
    fn into_effect_prop(self) -> Prop<T> {
        match self {
            Some(v) => Prop::Static(v),
            None => Prop::None,
        }
    }
}

impl<T: 'static> IntoEffectProp<T, PropModValueMarker> for ModValue<T> {
    #[inline]
    fn into_effect_prop(self) -> Prop<T> {
        self.into()
    }
}

impl<T: Clone + 'static> IntoEffectProp<T, PropSignalMarker> for ReadSignal<T> {
    #[inline]
    fn into_effect_prop(self) -> Prop<T> {
        Prop::Dynamic(Box::new(move || self.get()))
    }
}

impl<F, T> IntoEffectProp<T, PropClosureMarker> for F
where
    F: Fn() -> T + 'static,
{
    #[inline]
    fn into_effect_prop(self) -> Prop<T> {
        Prop::Dynamic(Box::new(self))
    }
}

impl<F, Args, T> IntoEffectProp<T, PropProvidedMarker<Args>> for F
where
    F: ProvidedFn<Args, Output = T>,
    T: 'static,
{
    #[inline]
    fn into_effect_prop(self) -> Prop<T> {
        Prop::Dynamic(Box::new(move || with_context(|cx| self.call(cx))))
    }
}

// =============================================================
// IntoChildren<M>
pub trait IntoChildren<M> {
    fn mount_children(self, parent: Entity);
}

pub struct IterChildrenMarker<ItemM>(PhantomData<ItemM>);
pub struct SignalChildrenMarker<ItemM>(PhantomData<ItemM>);
pub struct ClosureChildrenMarker<ItemM>(PhantomData<ItemM>);
pub struct ProvidedChildrenMarker<Args, ItemM>(PhantomData<(Args, ItemM)>);

// 1. 静的イテレータ（[a, b], Vec<Entity>, iter.map(...) など、借用もOK）
impl<I, E, ItemM> IntoChildren<IterChildrenMarker<ItemM>> for I
where
    I: IntoIterator<Item = E>,
    E: IntoProp<Entity, ItemM>,
{
    #[inline]
    fn mount_children(self, mut parent: Entity) {
        for e in self {
            parent = parent.child(e);
        }
    }
}

// 2. ReadSignal<I>
impl<I, E, ItemM> IntoChildren<SignalChildrenMarker<ItemM>> for ReadSignal<I>
where
    I: IntoIterator<Item = E> + Clone + 'static,
    E: IntoProp<Entity, ItemM>,
{
    #[inline]
    fn mount_children(self, parent: Entity) {
        mount_dynamic_children(parent, move || self.get());
    }
}

// 3. 0引数クロージャ（|| ...）
impl<F, I, E, ItemM> IntoChildren<ClosureChildrenMarker<ItemM>> for F
where
    F: Fn() -> I + 'static,
    I: IntoIterator<Item = E>,
    E: IntoProp<Entity, ItemM>,
{
    #[inline]
    fn mount_children(self, parent: Entity) {
        mount_dynamic_children(parent, self);
    }
}

// 4. DI注入（ProvidedFn: |state: &State| ...）
impl<F, Args, I, E, ItemM> IntoChildren<ProvidedChildrenMarker<Args, ItemM>> for F
where
    F: ProvidedFn<Args, Output = I>,
    I: IntoIterator<Item = E>,
    E: IntoProp<Entity, ItemM>,
{
    #[inline]
    fn mount_children(self, parent: Entity) {
        mount_dynamic_children(parent, move || with_context(|cx| self.call(cx)));
    }
}

#[expect(clippy::panic)]
#[track_caller]
fn mount_dynamic_children<I, E, ItemM>(parent: Entity, mut make_iter: impl FnMut() -> I + 'static)
where
    I: IntoIterator<Item = E>,
    E: IntoProp<Entity, ItemM>,
{
    with_context(|cx| {
        let current_children: Rc<std::cell::RefCell<Vec<Entity>>> =
            Rc::new(std::cell::RefCell::new(Vec::new()));
        let current_children_clone = current_children.clone();

        cx.create_entity_effect(parent, EffectCategory::Contents, move |cx| {
            let mut new_entities: SmallVec<[Entity; 8]> = SmallVec::new();

            for e in make_iter() {
                match e.into_prop() {
                    Prop::Static(entity) => new_entities.push(entity),
                    // Option<Entity> の None 等を安全にスキップできる
                    Prop::None => {}
                    Prop::Dynamic(_) => {
                        #[cfg(feature = "trace-error")]
                        trace_error!(Some(parent), &cx.debug, || MichiuTrace::Error {
                            detail: MichiuUiError::UnsupportedDynamicNesting {
                                caller: "children"
                            },
                            add: None,
                        });

                        #[cfg(debug_assertions)]
                        panic!(
                            "children: Not supported dynamic nested entities inside dynamic children"
                        );
                    }
                }
            }

            let mut old_children = current_children_clone.borrow_mut();
            for old_id in old_children.drain(..) {
                cx.despawn_internal(old_id);
            }

            for new_c in new_entities {
                cx.add_child(parent, new_c);
                old_children.push(new_c);
            }

            cx.mark_dirty(parent);
        });
    });
}
