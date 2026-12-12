use std::marker::PhantomData;

// ============================================================================
// 位置特定とコンパイル時重複検証
// ============================================================================
/// タプル内の位置を表すインデックス
pub struct Idx<const N: usize>;

pub trait FieldIdx {
    const POS: usize;
}

impl<const N: usize> FieldIdx for Idx<N> {
    const POS: usize = N;
}

pub trait FieldIdxList {
    const POSITIONS: &'static [usize];
}

// 単体・空タプル用
impl FieldIdxList for () {
    const POSITIONS: &'static [usize] = &[];
}
impl<const N: usize> FieldIdxList for Idx<N> {
    const POSITIONS: &'static [usize] = &[N];
}

/// コンパイル時重複チェックを行うためのヘルパー
#[doc(hidden)]
pub struct AssertUnique<Indices: FieldIdxList + ?Sized>(PhantomData<Indices>);

// OK の評価をマクロの外に出す
impl<Indices: FieldIdxList + ?Sized> AssertUnique<Indices> {
    pub const OK: () = assert_unique_positions(Indices::POSITIONS);
}

#[doc(hidden)]
#[expect(clippy::manual_assert, clippy::panic)]
pub const fn assert_unique_positions(positions: &[usize]) {
    let mut i = 0;
    while i < positions.len() {
        let mut j = i + 1;
        while j < positions.len() {
            if positions[i] == positions[j] {
                panic!("Duplicate mutable borrow detected in ViewMut::narrow()!");
            }
            j += 1;
        }
        i += 1;
    }
}


