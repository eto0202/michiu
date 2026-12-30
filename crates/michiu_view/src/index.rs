use std::marker::PhantomData;

// ============================================================================
// 位置特定とコンパイル時重複検証 (型 → 定数配列 → const fn の while ループでチェック)
// ============================================================================

/// タプル内の位置を表すインデックス
pub struct Idx<const N: usize>;

// 後続の拡張を同じパイプラインに乗せるためトレイトで包む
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
// `impl<I: FieldIdx> FieldIdxList for I` を書いてしまうと `impl<I0, I1> FieldIdxList for (I0, I1)` を書こうとしたときにコンパイルエラーになるので、個別に FieldIdx を実装して衝突を裂ける。
impl<const N: usize> FieldIdxList for Idx<N> {
    const POSITIONS: &'static [usize] = &[N];
}

// where 句には generic_const_exprs 無しでは Indices::POSITIONS が重複していない、という値レベルの条件を書くことができない。
//
// 1. narrow() などの関数本体の中に let () = AssertUnique::<Indices>::OK; を仕込んでおく。
// 2. トレイト解決によってコンパイラに型 Indices（例: (Idx<0>, Idx<0>)）を推論させる。
// 3. コンパイラは関数が具体的な型で呼ばれるとき、定数 OK の値 () を計算するために assert_unique_positions(&[0, 0]) をコンパイル時に強制評価する。
// 4. 重複があれば const fn 内で panic!() が発生し、コンパイルエラーとしてビルドが止まる。
//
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
                panic!(
                    "Duplicate mutable borrow detected in ViewMut::narrow() / into_narrow(): the same element cannot be borrowed mutably twice."
                );
            }
            j += 1;
        }
        i += 1;
    }
}
