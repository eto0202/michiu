#[macro_export]
macro_rules! __impl_view_target_tuple {
    ($(($T:ident : $idx:tt)),+ $(,)?) => {
        impl<$($T: $crate::__private::RefTarget),+> $crate::__private::RefTarget for ($($T,)+) {
            type ConstPtrs = ($($T::ConstPtrs,)+);
            type Refs<'a> = ($($T::Refs<'a>,)+) where Self: 'a;

            #[inline(always)]
            unsafe fn ptrs_to_refs<'a>(ptrs: Self::ConstPtrs) -> Self::Refs<'a> {
                unsafe { ($($T::ptrs_to_refs(ptrs.$idx),)+) }
            }

            #[inline(always)]
            fn refs_to_ptrs(refs: Self::Refs<'_>) -> Self::ConstPtrs {
                ($($T::refs_to_ptrs(refs.$idx),)+)
            }
        }

        impl<$($T: $crate::__private::MutTarget),+> $crate::__private::MutTarget for ($($T,)+) {
            type MutPtrs = ($($T::MutPtrs,)+);
            type MutRefs<'a> = ($($T::MutRefs<'a>,)+) where Self: 'a;

            #[inline(always)]
            unsafe fn ptrs_to_mut_refs<'a>(ptrs: Self::MutPtrs) -> Self::MutRefs<'a> {
                unsafe { ($($T::ptrs_to_mut_refs(ptrs.$idx),)+) }
            }

            #[inline(always)]
            fn mut_refs_to_ptrs(refs: Self::MutRefs<'_>) -> Self::MutPtrs {
                ($($T::mut_refs_to_ptrs(refs.$idx),)+)
            }

            #[inline(always)]
            fn mut_to_const_ptrs(ptrs: Self::MutPtrs) -> Self::ConstPtrs {
                ($($T::mut_to_const_ptrs(ptrs.$idx),)+)
            }
        }

        impl<'a, $($T: $crate::__private::RefTarget<ConstPtrs = *const $T>),+> From<($(&'a $T,)+)> for $crate::__private::ViewRef<'a, ($($T,)+)> {
            #[inline(always)]
            fn from(refs: ($(&'a $T,)+)) -> Self {
                unsafe { Self::from_ptrs(($(std::ptr::from_ref::<$T>(refs.$idx),)+)) }
            }
        }

        impl<'a, $($T: $crate::__private::MutTarget<MutPtrs = *mut $T>),+> From<($(&'a mut $T,)+)> for $crate::__private::ViewMut<'a, ($($T,)+)> {
            #[inline(always)]
            fn from(refs: ($(&'a mut $T,)+)) -> Self {
                unsafe { Self::from_ptrs(($(std::ptr::from_mut::<$T>(refs.$idx),)+)) }
            }
        }
    };
}

#[macro_export]
macro_rules! __for_each_tuple {
    ($cb:ident, [ $($acc:tt)* ] ; ) => {};
    ($cb:ident, [ $($acc:tt)* ] ; $head:tt $(, $tail:tt)* $(,)?) => {
        $cb!($($acc)* $head);
        $crate::__private::__for_each_tuple!($cb, [ $($acc)* $head, ] ; $($tail),*);
    };
}

#[macro_export]
macro_rules! __for_each_tuple_tiered {
    ($cb:ident, [ $($acc:tt)* ] ; ) => {};
    (
        $cb:ident, [ $($acc:tt)* ] ;
        @tier $feat:tt => [ $($item:tt),+ $(,)? ]
        $(, @tier $rest_feat:tt => [ $($rest_item:tt),+ $(,)? ])* $(,)?
    ) => {
        #[cfg(feature = $feat)]
        $crate::__private::__for_each_tuple!($cb, [ $($acc)* ] ; $($item),+);

        #[cfg(feature = $feat)]
        $crate::__private::__for_each_tuple_tiered!(
            $cb, [ $($acc)* $($item,)+ ] ;
            $(@tier $rest_feat => [ $($rest_item),+ ]),*
        );
    };
}
