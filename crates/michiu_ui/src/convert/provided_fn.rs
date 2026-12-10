use crate::Context;

/// Context から型指定で値を取得して実行する DI コールバック（1〜10引数）。
/// 0引数の動的評価は通常の `Fn()` として扱う。
pub trait ProvidedFn<Args>: Send + Sync + 'static {
    type Output;
    fn call(&self, cx: &mut Context) -> Self::Output;
}

macro_rules! impl_provided_fn {
    ($($P:ident : $p:ident),+ $(,)?) => {
        impl<$($P,)+ Out, F> ProvidedFn<($($P,)+)> for F
        where
            $($P: 'static,)+
            F: Fn($(&$P),+) -> Out + Send + Sync + 'static,
        {
            type Output = Out;

            fn call(&self, cx: &mut Context) -> Out {
                let f = self;
                // 先にすべてのシグナルを取り出して cx の可変借用を終わらせる
                $(let $p = cx.use_r_provided::<$P>();)+
                impl_provided_fn!(@nest f, []; $($p),+)
            }
        }
    };

    (@nest $f:ident, [$($acc:ident),*]; $head_p:ident, $($tail_p:ident),+) => {
        $head_p.with(|$head_p| {
            impl_provided_fn!(@nest $f, [$($acc,)* $head_p]; $($tail_p),+)
        })
    };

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
