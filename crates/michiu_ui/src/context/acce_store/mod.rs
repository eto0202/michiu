use crate::{CapacityConfig, Entity, EventAction, SysTaskSender, define_sparse_secondary};
use accesskit::{
    ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Role, TreeId, TreeInfo,
    TreeUpdate,
};
use accesskit_windows::SubclassingAdapter;
use michiu_view::{ViewStore, view_cols};
use slotmap::SparseSecondaryMap;
use std::{
    borrow::Cow,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
};
use windows::Win32::Foundation::HWND;

mod system;

pub const ROOT_ID: NodeId = NodeId(1);

pub struct NodeSnapshot {
    pub id: NodeId,
    /// 直下の子要素リスト
    pub children: Vec<NodeId>,
    /// ユーザー定義の推論データ
    pub user_node: Option<Node>,
    /// 画面上の絶対座標
    pub bounds: accesskit::Rect,
    /// ユーザーが明示指定したロール
    pub role: Option<Role>,

    pub pressed: Option<bool>,
    pub selected: Option<bool>,
    pub disabled: Option<bool>,
    pub focused: Option<bool>,
    pub blur: bool,
    pub actived: Option<bool>,

    pub is_scrollable: bool,
    pub is_hidden: bool,
    /// テキスト入力可能か
    pub is_text: bool,
    /// 数値入力可能か
    pub is_numeric: bool,
    /// マスキングがあるならパスワード
    pub is_password: bool,

    /// アクセシブル名・表示テキスト
    pub label: Option<Arc<Cow<'static, str>>>,
    /// 入力値・現在値
    pub value: Option<Arc<Cow<'static, str>>>,
    /// プレースホルダー
    pub placeholder: Option<Arc<Cow<'static, str>>>,
    /// スクロールバー
    pub scrollbar: bool,
}

pub struct AccessibilitySnapshot {
    /// ルート要素のID
    pub root_id: NodeId,
    /// 現在フォーカスされている要素
    pub focused_id: Option<NodeId>,
    /// ソート順に並んだノードのスナップショット配列
    pub nodes: Vec<NodeSnapshot>,
}

struct MichiuActionHandler {
    task_sender: SysTaskSender,
}

impl ActionHandler for MichiuActionHandler {
    fn do_action(&mut self, request: ActionRequest) {
        // これは `bind_context(self)` の内側で実行される
        let _ = self.task_sender.send(move |cx| {
            cx.inject_action(EventAction::A11y(request));
        });
    }
}

impl MichiuActionHandler {
    #[inline]
    pub(crate) fn new(task_sender: SysTaskSender) -> Self {
        Self { task_sender }
    }
}

#[derive(Debug, Clone, derive_more::Deref, derive_more::DerefMut)]
struct MichiuActivationHandler(Arc<AtomicBool>);

impl ActivationHandler for MichiuActivationHandler {
    // 支援技術がアクセシビリティを要求したタイミングで呼び出される
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.store(true, Ordering::Release);

        let root_id = ROOT_ID;
        let root_node = Node::new(Role::Window);

        Some(TreeUpdate {
            nodes: vec![(root_id, root_node)],
            tree: Some(TreeInfo::new(root_id)),
            tree_id: TreeId::ROOT,
            focus: root_id,
        })
    }
}

define_sparse_secondary!(pub struct A11ySparse(Option<Node>));

view_cols! {
    #[derive(Debug, Clone, Default)]
    pub A11yWorkerSender(pub Option<Sender<AccessibilitySnapshot>>);

    #[derive(Default)]
    pub A11yBuffer(pub Option<Vec<NodeSnapshot>>);

    #[derive(Default)]
    pub A11yAdapter(pub Option<SubclassingAdapter>);

    #[derive(Debug, Clone, Default)]
    pub A11yIsActive(pub Arc<AtomicBool>);
}

#[derive(ViewStore)]
pub struct AccessibilityStore {
    pub(crate) acce_worker_sender: A11yWorkerSender,
    pub(crate) acce_buffer: A11yBuffer,
    pub(crate) acce_adapter: A11yAdapter,
    pub(crate) acce_is_active: A11yIsActive,
    pub(crate) acce_accessibility: A11ySparse,
}
impl Default for AccessibilityStore {
    fn default() -> Self {
        Self::new()
    }
}

impl AccessibilityStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            acce_worker_sender: None.into(),
            acce_buffer: None.into(),
            acce_adapter: None.into(),
            acce_is_active: Arc::new(AtomicBool::new(false)).into(),
            acce_accessibility: A11ySparse(SparseSecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            acce_accessibility: A11ySparse(SparseSecondaryMap::with_capacity(c.acce_accessibility)),
            ..Default::default()
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.acce_accessibility.clear();
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.acce_accessibility.remove(id);
    }

    #[inline]
    #[must_use]
    pub(crate) fn init(hwnd: HWND, sys_task_sender: SysTaskSender) -> Self {
        let is_active = Arc::new(AtomicBool::new(false));
        let activation_handler = MichiuActivationHandler(Arc::clone(&is_active));

        Self {
            acce_worker_sender: A11yWorkerSender(None),
            acce_buffer: A11yBuffer(Some(Vec::with_capacity(128))),
            acce_adapter: A11yAdapter(Some(SubclassingAdapter::new(
                hwnd,
                activation_handler,
                MichiuActionHandler::new(sys_task_sender),
            ))),
            acce_is_active: A11yIsActive(is_active),
            acce_accessibility: A11ySparse(SparseSecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub fn acce_accessibility(&self) -> &A11ySparse {
        &self.acce_accessibility
    }
    #[inline]
    #[must_use]
    pub fn acce_adapter(&self) -> Option<&SubclassingAdapter> {
        self.acce_adapter.as_ref()
    }
    #[inline]
    #[must_use]
    pub fn acce_buffer(&self) -> Option<&Vec<NodeSnapshot>> {
        self.acce_buffer.as_ref()
    }
    #[inline]
    #[must_use]
    pub fn acce_is_active(&self) -> &Arc<AtomicBool> {
        &self.acce_is_active
    }
    #[inline]
    #[must_use]
    pub fn acce_worker_sender(&self) -> Option<&Sender<AccessibilitySnapshot>> {
        self.acce_worker_sender.as_ref()
    }

    #[inline]
    pub fn acce_accessibility_mut(&mut self) -> &mut A11ySparse {
        &mut self.acce_accessibility
    }
    #[inline]
    pub fn acce_adapter_mut(&mut self) -> &mut Option<SubclassingAdapter> {
        &mut self.acce_adapter
    }
    #[inline]
    pub fn acce_buffer_mut(&mut self) -> &mut Option<Vec<NodeSnapshot>> {
        &mut self.acce_buffer
    }
    #[inline]
    pub fn acce_is_active_mut(&mut self) -> &mut Arc<AtomicBool> {
        &mut self.acce_is_active
    }
    #[inline]
    pub fn acce_worker_sender_mut(&mut self) -> &mut Option<Sender<AccessibilitySnapshot>> {
        &mut self.acce_worker_sender
    }
}

#[cfg(test)]
mod tests;
