use std::marker::PhantomData;

// ============================================================================
// 位置特定とコンパイル時重複検証 (型 → 定数配列 → const fn の while ループでチェック)
// ============================================================================

/// タプル内の位置を表すインデックス
pub struct Idx<const N: usize>;

pub trait FieldIdx {
    const POS: usize;
}

impl<const N: usize> FieldIdx for Idx<N> {
    const POS: usize = N;
}

/// 型として集めたインデックスの並び (`(Idx<0>, Idx<2>)` のようなタプル) を、
/// コンパイル時定数のスライス (`&'static [usize]`) に変換するトレイト
///
/// - `()` -> `&[]`
/// - `Idx<2>` -> `&[2]`
/// - `(Idx<0>, Idx<2>)` -> `&[0, 2]`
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
///
/// const の計算中に panic! が起きるとコンパイルエラーになってビルドが止まる
#[doc(hidden)]
pub struct AssertUnique<Indices: FieldIdxList + ?Sized>(PhantomData<Indices>);

// エラー表示が埋もれるため、OK の評価をマクロの外に出す
impl<Indices: FieldIdxList + ?Sized> AssertUnique<Indices> {
    pub const OK: () = assert_unique_positions(Indices::POSITIONS);
}

/// 正しいコード (例: `(Pos, Hp)` -> Indices = `(Idx<0>, Idx<2>)`) を書いたときは、
/// `assert_unique_positions(&[0, 2])` がコンパイル時に走って何も起きず () になって消える。実行時コストはゼロ。
///
/// 間違えて `(Pos, Pos)` -> Indices = `(Idx<0>, Idx<0>)` を指定すると、
/// コンパイル中に `assert_unique_positions(&[0, 0])` が走り、panic! が発生してコンパイルエラー。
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
