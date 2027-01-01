#![allow(clippy::type_complexity, clippy::doc_markdown, clippy::print_stdout)]

use crate::data::{
    Children, DfsSorted, DirtyFlag, DirtyFlags, Entities, Entity, Event, FrameCount, Parents, Rect,
    Rects, RenderData, RenderView, RgbColor, Size, Sizes, poll_dummy_event,
};
use data::{EventQueue, FocusState, LayoutStore, OutputStore, StyleStore, TopologyStore};
use michiu_view::{ViewStore, prelude::*, view_borrow, view_fn, view_split, view_struct};
use smallvec::SmallVec;

mod data;

#[derive(Debug, Default, ViewStore)]
struct Ui {
    frame: FrameCount,
    events: EventQueue,
    flags: DirtyFlags,
    #[view(sub)]
    focus: FocusState,
    #[view(sub)]
    topology: TopologyStore,
    #[view(sub)]
    layouts: LayoutStore,
    #[view(sub)]
    styles: StyleStore,
    #[view(sub)]
    outputs: OutputStore,
}

fn main() {
    let mut ui = Ui::default();

    ui.run(spawn);
    dfs_sort(ui.borrow());

    event_loop(&mut ui);
}

// 初期構築
// 1 Entities の初期化
// 2. Parents と Children の初期化。シンプルにするために以下の形に固定し、追加や削除は無し。
//   - 親0 (root)
//     - 子0-0 (child_0)
//       - 孫0-0-0
//       - 孫0-0-1
//     - 子0-1 (child_1)
//       - 孫0-1-0
//       - 孫0-1-1
// 3. Parent と Children から深さ優先探索でフラットな配列を構築。
// 初期構築（初期フォーカス・レイアウト初期値・スタイル初期値もあわせて挿入）
#[view_fn]
fn spawn(
    mut view: ViewMut<(
        Entities,
        Parents,
        Children,
        FocusState,
        DirtyFlags,
        LayoutStore,
        StyleStore,
    )>,
) {
    let root = add_child(None, view.narrow());
    view.focus_state.target(root);

    let child_0 = add_child(Some(root), view.narrow());
    let _ = add_child(Some(child_0), view.narrow()); // 孫0-0-0
    let _ = add_child(Some(child_0), view.narrow()); // 孫0-0-1

    let child_1 = add_child(Some(root), view.narrow());
    let _ = add_child(Some(child_1), view.narrow()); // 孫0-1-0
    let _ = add_child(Some(child_1), view.narrow()); // 孫0-1-1
}

#[view_fn]
fn add_child(
    parent: Option<Entity>,
    mut view: ViewMut<(
        Entities,
        Parents,
        Children,
        DirtyFlags,
        LayoutStore,
        StyleStore,
    )>,
) -> Entity {
    let key = view.entities.insert(());
    view.parents.insert(key, parent);
    view.children.insert(key, SmallVec::new());
    if let Some(p) = parent
        && let Some(siblings) = view.children.get_mut(p)
    {
        siblings.push(key);
    }

    // 初期値（Spawn時はイベントの確認のため dirty = false にしておく）
    let mut flag = DirtyFlag::new();
    flag.clear_all();
    view.dirty_flags.insert(key, flag);

    view.layout_store
        .padding
        .insert(key, Rect::new(10.0, 10.0, 10.0, 10.0));
    view.layout_store.size.insert(key, Size::new(10.0, 10.0));

    view.style_store
        .bg_colors
        .insert(key, RgbColor::new(0, 0, 0));
    view.style_store
        .text_colors
        .insert(key, RgbColor::new(255, 255, 255));

    key
}

// この関数は初期化時と、その後は ReDraw イベントの EventQueue 消費後に実行される（他イベントで要素の追加や削除が行われたと仮定）。
#[view_fn]
fn dfs_sort(view: View<(Mut<DfsSorted>, Ref<(Parents, Children)>)>) {
    let mut stack = Vec::new();

    view.dfs_sorted.clear();

    // ルート要素（parent が None）を逆順でスタックに積む
    for (entity, parent) in &view.parents.0 {
        if parent.is_none() {
            stack.push(entity);
        }
    }
    stack.reverse();

    while let Some(curr) = stack.pop() {
        view.dfs_sorted.push(curr);

        // 子要素を後ろから積むことで、追加順（child_1 -> child_2）に取り出せる
        if let Some(kids) = view.children.get(curr) {
            for &child in kids.iter().rev() {
                stack.push(child);
            }
        }
    }
}

const ONE_FRAME: usize = 64;

// イベントループ
// 発生したイベントは一度 EventQueue に蓄積され、その後 ReDraw で消費される。Click と Hover は ReDraw を呼ぶ。
fn event_loop(ui: &mut Ui) {
    for step in 0..ONE_FRAME {
        let event = poll_dummy_event(step);
        println!("[{step:>2}回目] イベント受信: {event:?}");

        muts!(ui, FrameCount).0 = step;

        let Some(target) = refs!(ui, FocusState).target else {
            return;
        };

        match event {
            // Click と Hover はキューに積む
            Event::Click => {
                muts!(ui, EventQueue).push(event);
                // layout フラグを true に
                if let Some(f) = muts!(ui, DirtyFlags).get_mut(target) {
                    f.set_layout();
                }
            }
            Event::Hover => {
                muts!(ui, EventQueue).push(event);
                // style フラグ を trueに
                if let Some(f) = muts!(ui, DirtyFlags).get_mut(target) {
                    f.set_style();
                }
            }
            // ReDraw で溜まったイベントをまとめて消費する
            Event::ReDraw => {
                println!(
                    "  => ReDraw: キュー({}件)をまとめて消費",
                    refs!(ui, EventQueue).len()
                );
                ui.run(handle_redraw);
                ui.run(create_render_view);

                // view_borrow! （単体 ref なら &Ui のまま borrow_ref のように呼べる）
                view_borrow!(ui => render: ref RenderView);
                println!(
                    "     [RenderView len={}] first={:?}",
                    render.len(),
                    render.first()
                );

                // 全てのフラグを false に戻す
                for (_, f) in muts!(ui, DirtyFlags).iter_mut() {
                    f.clear_all();
                }
            }
            Event::None => {}
            Event::Exit => {
                println!("終了");

                println!("===============================");
                println!(" ");
                // ViewRef のデバッグ出力
                println!("TopologyStore: {:?}", borrow_ref!(ui, TopologyStore));
                println!(" ");
                println!("-------------------------------");
                println!(" ");
                println!("LayoutStore: {:?}", borrow_ref!(ui, LayoutStore));
                println!(" ");
                println!("-------------------------------");
                println!(" ");
                println!("StyleStore: {:?}", borrow_ref!(ui, StyleStore));
                println!(" ");
                println!("-------------------------------");
                println!(" ");
                println!("OutputStore: {:?}", borrow_ref!(ui, OutputStore));
                println!(" ");
                println!("===============================");
                break;
            }
        }

        // 複数バインディングなので、内部では &mut Ui を要求する点に注意
        view_borrow!(ui => {
            focus: ref FocusState,
            layout: ref LayoutStore,
            style: ref StyleStore,
        });

        println!("フォーカス中の Entity: {:?}", focus.target);
        if let Some(curr) = focus.target {
            println!("    Padding: {:?}", layout.padding.get(curr));
            println!("    Size: {:?}", layout.size.get(curr));
            println!("    BackGround Color: {:?}", style.bg_colors.get(curr));
            println!("    Text Color: {:?}", style.text_colors.get(curr));
        }

        let view = borrow_ref!(ui, (Entities, DfsSorted));
        // タプルを分解する際、unpack だと並び順を揃えないといけない。
        let (_entities, _dfs_sorted) = view.unpack();
        // マクロの場合、並び順を気にする必要がない
        view_split!(view => { _dfs_sorted: ref DfsSorted, _entities: ref Entities });

        // ViewRef / ViewMut が混ざっているとき
        let (view_ref, mut view_mut): (ViewRef<(Entities, DfsSorted)>, ViewMut<(Rects, Sizes)>) =
            ui.borrow();

        // let (_entities, _dfs_sorted) = view_ref.unpack();
        // let (_rect, _sizes) = view_mut.unpack();

        view_split!((&mut view_mut, view_ref) => {
            _dfs_sorted: ref DfsSorted,
            _entities: ref Entities,
            _sizes: mut Sizes,
            // 使わないものは書かなくても問題ない
            // _rects: mut Rects,
        });
    }
}

// ReDraw
// 1. イベントキューを消費して、各 Entity のフラグを変更する。
//    処理をシンプルにするために、以下のルールに固定して状態を更新する。
//   - Click イベント: layout を true に。発生するたびに、フォーカス対象を DfsSroted 順に回す。
//   - Hover イベント: style を true に。
//
// 2. update_layout で、フラグを見て以下のルールに固定して配列を更新する。
//   - layout が true: DfsSroted を再ソートし、LayoutStore の padding と size を更新（両方 += 10.0 に更新）。
//   - style が true: StyleStore の bg_color と text_color を更新（両者の rgb を入れ替えた値に更新）。
//
// 3. RenderView を構築し println で確認
//   - DfsSorted をイテレートして、Entity ごとの RenderData を構築する。
//   - rect は自身と子要素の padding と size の合計。
//   - bg_color と text_color はそのまま。

/// ReDraw 時にキューの中身をすべて取り出して消費する。
/// `EventQueue` だけ別引数に分けておくと、`events.drain(..)` 中に
/// 残りの `state` と `deps` を `ViewGroupExt::run` で自由に組み合わせて渡せる。
#[view_fn]
fn handle_redraw(
    mut events: ViewMut<EventQueue>,
    mut state: ViewMut<(FocusState, DfsSorted, DirtyFlags, LayoutStore, StyleStore)>,
    deps: ViewRef<(Parents, Children)>,
) {
    for queued in events.drain(..) {
        match queued {
            Event::Click => {
                println!("     - Click の描画反映（フォーカス遷移 + レイアウト更新）");

                // Click 発生ごとにフォーカス対象を DfsSorted の次へ回す
                if let Some(curr) = state.focus_state.target
                    && let Some(pos) = state.dfs_sorted.iter().position(|&e| e == curr)
                {
                    let idx = (pos + 1) % state.dfs_sorted.len();
                    let next = state.dfs_sorted[idx];
                    state.focus_state.target(next);
                }

                (&mut state.as_view(), deps.as_view()).run(update_layout);
            }
            Event::Hover => {
                println!("     - Hover の描画反映（スタイル更新）");
                (&mut state.as_view(), deps.as_view()).run(update_layout);
            }
            _ => {}
        }
    }
}

// View 版
#[view_fn]
fn update_layout(
    mut view: View<(
        Mut<(DfsSorted, DirtyFlags, LayoutStore, StyleStore)>,
        Ref<(Parents, Children)>,
    )>,
) {
    // 1つでも layout が dirty なら dfs_sort を走らせる
    let any_layout_dirty = view.dirty_flags.values().any(|f| f.layout);
    if any_layout_dirty {
        dfs_sort(view.narrow());
    }

    // DfsSorted 順に dirty な Entity を全部処理する
    for &entity in &view.dfs_sorted.0 {
        let (need_layout, need_style) = view
            .dirty_flags
            .get(entity)
            .map_or((false, false), |f| (f.layout, f.style));

        if need_layout {
            let value = 10.0;
            if let Some(pad) = view.layout_store.padding.get_mut(entity) {
                pad.top += value;
                pad.right += value;
                pad.bottom += value;
                pad.left += value;
            }
            if let Some(size) = view.layout_store.size.get_mut(entity) {
                size.width += value;
                size.height += value;
            }
        }

        if need_style
            && let (Some(bg), Some(fg)) = (
                view.style_store.bg_colors.get_mut(entity),
                view.style_store.text_colors.get_mut(entity),
            )
        {
            core::mem::swap(bg, fg);
        }

        if let Some(f) = view.dirty_flags.get_mut(entity) {
            f.clear_all();
        }
    }
}

fn create_render_view(
    out: ViewMut<RenderView>,
    view: ViewRef<(DfsSorted, Parents, Children, LayoutStore, StyleStore)>,
) {
    // #[view_fn] を使わずにローカル構造体を展開する
    view_struct!(out: mut RenderView, view: ref (DfsSorted, Parents, Children, LayoutStore, StyleStore));

    out.clear();

    for &entity in &view.dfs_sorted.0 {
        let mut total_pad = view
            .layout_store
            .padding
            .get(entity)
            .copied()
            .unwrap_or_default();
        let mut total_size = view
            .layout_store
            .size
            .get(entity)
            .copied()
            .unwrap_or_default();

        // 自身と直接の子要素（または子孫）の padding / size を合算する
        if let Some(kids) = view.children.get(entity) {
            for &child in kids {
                if let Some(p) = view.layout_store.padding.get(child) {
                    total_pad.top += p.top;
                    total_pad.right += p.right;
                    total_pad.bottom += p.bottom;
                    total_pad.left += p.left;
                }
                if let Some(s) = view.layout_store.size.get(child) {
                    total_size.width += s.width;
                    total_size.height += s.height;
                }
            }
        }

        // TODO: RenderData.rect に width/height を反映
        let _ = total_size;
        let bg = view
            .style_store
            .bg_colors
            .get(entity)
            .copied()
            .unwrap_or_default();
        let fg = view
            .style_store
            .text_colors
            .get(entity)
            .copied()
            .unwrap_or_default();

        out.push(RenderData {
            rect: total_pad,
            bg_color: bg,
            text_color: fg,
        });
    }
}
