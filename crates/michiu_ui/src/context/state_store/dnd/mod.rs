use crate::{CapacityConfig, Entity, LayoutPoint, LayoutRect, define_sparse_secondary};
use michiu_view::{ViewStore, view_cols};
use slotmap::SparseSecondaryMap;

mod system;

/// プレースホルダーを挿入してマウントする親先祖の制御方法
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DndDragPlaceholderParent {
    Root,           // 自動的に最上位ルート要素の子としてアタッチ
    Custom(Entity), // ユーザーが指定した特定の親コンテナの子としてアタッチ（範囲制限）
}

/// ドラッグ＆ドロップ動作の論理形式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DndDragMode {
    /// ドロップ時に UI ツリーが自動的に更新される。
    Interactive,

    /// UI ツリーは変更されず、DnDイベントのみ発火する。
    Passive,
}

/// ドラッグ可能な要素が保持するスタイリング・動作設定
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DndDragProperty {
    pub placeholder_parent: DndDragPlaceholderParent,
    pub drag_mode: DndDragMode,
    // ドラッグ終了時に自動的に配置（相対並び替え／絶対座標）を更新するか
    pub update_position: bool,
}

/// ドロップ受け入れ先での取り込み形式
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DndDropTarget {
    Child,   // ドロップ先の子要素として取り込む
    Sibling, // ドロップ先の兄弟要素（隣接位置）として取り込む
}

/// ドロップ受け入れ先（ドロップゾーン）が保持するスタイリング・動作設定
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DndDropProperty {
    pub target: DndDropTarget,
    pub drag_mode: DndDragMode,
}

#[derive(Debug, Clone)]
pub struct ActiveDragState {
    pub source: Entity,                      // ドラッグ元の要素
    pub placeholder: Entity,                 // ルートまたは親に浮かせているプレースホルダー
    pub current_drop_target: Option<Entity>, // 現在ホバー侵入中のドロップターゲット要素
    pub start_mouse_pos: LayoutPoint,        // ドラッグ開始時のマウス座標
    pub start_rect: LayoutRect,              // ドラッグ元の初期サイズ・座標
    pub click_offset: LayoutPoint,           // ドラッグ開始時のマウスと要素左上端の相対的なズレ
    pub original_parent: Option<Entity>,
}

/// プレースホルダーをアタッチする際の親要素の情報
#[derive(Debug, Clone)]
pub(crate) struct PlaceholderAttachment {
    pub(crate) parent: Option<Entity>,
    pub(crate) rect: LayoutRect,
    pub(crate) border_left: f32,
    pub(crate) border_top: f32,
}

define_sparse_secondary!(pub struct DndDragProperties(DndDragProperty));
define_sparse_secondary!(pub struct DndDropProperties(DndDropProperty));

view_cols! {
    #[derive(Debug, Clone)]
    pub DndCurrentDragState(pub Option<ActiveDragState>);
}

#[derive(ViewStore)]
pub(crate) struct DndStore {
    pub(crate) dnd_drag_properties: DndDragProperties,
    pub(crate) dnd_drop_properties: DndDropProperties,
    pub(crate) dnd_active_drag_state: DndCurrentDragState,
}

impl Default for DndStore {
    fn default() -> Self {
        Self::new()
    }
}

impl DndStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            dnd_drag_properties: DndDragProperties(SparseSecondaryMap::new()),
            dnd_drop_properties: DndDropProperties(SparseSecondaryMap::new()),
            dnd_active_drag_state: None.into(),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            dnd_drag_properties: DndDragProperties(SparseSecondaryMap::with_capacity(
                c.dnd_drag_properties,
            )),
            dnd_drop_properties: DndDropProperties(SparseSecondaryMap::with_capacity(
                c.dnd_drop_properties,
            )),
            ..Default::default()
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.dnd_drag_properties.clear();
        self.dnd_drop_properties.clear();
        self.dnd_active_drag_state.0 = None;
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.dnd_drag_properties.remove(id);
        self.dnd_drop_properties.remove(id);

        if let Some(ref state) = self.dnd_active_drag_state.0
            && (state.source == id || state.placeholder == id)
        {
            self.dnd_active_drag_state.0 = None;
        }
    }
}
