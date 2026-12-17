use crate::{
    ActiveMasksSecondary, BasicLayoutsSecondary, CapacityConfig, ChildrenSecondary, ComponentMask,
    ContentVisibility, DEFAULT_BASIC, DebugStore, Display, Entity, EventAction,
    EventListenersSparse, InputContentsSparse, MichiuSoA, MichiuTaskSender, Overflow,
    RectsSecondary, ResolvedBasicSecondary, TextContentsSparse, define_sparse_secondary,
};
use accesskit::{
    Action, ActionHandler, ActionRequest, ActivationHandler, Node, NodeId, Role, Toggled, TreeId,
    TreeInfo, TreeUpdate,
};
use accesskit_windows::SubclassingAdapter;
use michiu_view::{DodStore, dod_cols};
use slotmap::SparseSecondaryMap;
use std::{
    borrow::Cow,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{Receiver, Sender, channel},
    },
};
use windows::Win32::Foundation::HWND;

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
    task_sender: MichiuTaskSender,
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
    pub(crate) fn new(task_sender: MichiuTaskSender) -> Self {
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

define_sparse_secondary!(pub struct AccessibilitySparse(Option<Node>));

dod_cols! {
    #[derive(Debug, Clone, Default)]
    pub A11yWorkerSender(pub Option<Sender<AccessibilitySnapshot>>);

    #[derive(Default)]
    pub A11yBuffer(pub Option<Vec<NodeSnapshot>>);

    #[derive(Default)]
    pub A11yAdapter(pub Option<SubclassingAdapter>);

    #[derive(Debug, Clone, Default)]
    pub A11yIsActive(pub Arc<AtomicBool>);
}

#[derive(DodStore)]
pub struct AccessibilityStore {
    pub(crate) acce_worker_sender: A11yWorkerSender,
    pub(crate) acce_buffer: A11yBuffer,
    pub(crate) acce_adapter: A11yAdapter,
    pub(crate) acce_is_active: A11yIsActive,
    pub(crate) acce_accessibility: AccessibilitySparse,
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
            acce_accessibility: AccessibilitySparse(SparseSecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(c: &CapacityConfig) -> Self {
        Self {
            acce_accessibility: AccessibilitySparse(SparseSecondaryMap::with_capacity(
                c.acce_accessibility,
            )),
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
    pub(crate) fn init(hwnd: HWND, sys_task_sender: MichiuTaskSender) -> Self {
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
            acce_accessibility: AccessibilitySparse(SparseSecondaryMap::new()),
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn is_active(&self) -> bool {
        self.acce_is_active.load(Ordering::Acquire)
    }

    /// 支援技術がアクティブかつワーカー未起動の場合にスレッドを立ち上げる
    #[inline]
    pub(crate) fn ensure_worker_spawned(&mut self, sys_task_sender: MichiuTaskSender) {
        if !self.is_active() || self.acce_worker_sender.is_some() {
            return;
        }

        let (to_worker_tx, to_worker_rx) = channel::<AccessibilitySnapshot>();

        std::thread::Builder::new()
            .name("michiu_accessibility_worker".into())
            .spawn(move || {
                Self::worker_loop(to_worker_rx, sys_task_sender);
            })
            .ok();

        self.acce_worker_sender.0 = Some(to_worker_tx);
    }

    /// `TreeUpdate` の構築とタスク送信
    #[expect(clippy::needless_pass_by_value)]
    fn worker_loop(rx: Receiver<AccessibilitySnapshot>, task_sender: MichiuTaskSender) {
        while let Ok(mut snapshot) = rx.recv() {
            // ノードが空の場合は OS のツリーを破壊しないようスキップ
            if snapshot.nodes.is_empty() {
                let buffer = snapshot.nodes;
                let _ = task_sender.send(move |context| {
                    context.acce.acce_buffer.0 = Some(buffer);
                });
                continue;
            }

            let mut update_nodes = Vec::with_capacity(snapshot.nodes.len());

            for node_data in snapshot.nodes.drain(..) {
                // ユーザー定義があればそれをベースにし、無ければデフォルト推論で作成
                let mut node = if let Some(user_node) = node_data.user_node {
                    user_node
                } else {
                    let role = node_data.role.unwrap_or({
                        if node_data.pressed.is_some() {
                            Role::Button
                        } else if node_data.value.is_some() {
                            Role::TextInput
                        } else if node_data.label.is_some() {
                            Role::Label
                        } else {
                            Role::GenericContainer
                        }
                    });
                    Node::new(role)
                };

                // ユーザーノードの Role が Unknown のままならフォールバック
                if node.role() == Role::Unknown {
                    let fallback_role = node_data.role.unwrap_or(if node_data.pressed.is_some() {
                        Role::Button
                    } else {
                        Role::GenericContainer
                    });
                    node.set_role(fallback_role);
                }

                node.set_bounds(node_data.bounds);
                node.set_children(node_data.children);

                if node.label().is_none()
                    && let Some(name) = node_data.label
                {
                    node.set_label(name.to_string());
                }
                if node.value().is_none()
                    && let Some(value) = node_data.value
                {
                    node.set_value(value.to_string());
                }
                if node.placeholder().is_none()
                    && let Some(holder) = node_data.placeholder
                {
                    node.set_placeholder(holder.to_string());
                }

                if node_data.is_hidden {
                    node.set_hidden();
                }

                if let Some(_is_on) = node_data.pressed {
                    node.add_action(Action::Click);
                    node.set_keyboard_shortcut("Enter");
                }

                if let Some(_is_on) = node_data.focused {
                    node.add_action(Action::Focus);
                }

                if let Some(is_on) = node_data.actived {
                    if is_on {
                        node.set_toggled(Toggled::True);
                    } else {
                        node.set_toggled(Toggled::False);
                    }
                }

                if node_data.blur {
                    node.add_action(Action::Blur);
                }

                if let Some(is_on) = node_data.selected {
                    if is_on {
                        node.set_selected(true);
                    } else {
                        node.set_selected(false);
                    }
                }

                if let Some(is_on) = node_data.disabled {
                    if is_on {
                        node.set_disabled();
                    } else {
                        node.clear_disabled();
                    }
                }

                if node_data.is_scrollable {
                    node.set_role(Role::ScrollView);
                    node.add_action(Action::ScrollIntoView);
                }
                if node_data.scrollbar {
                    node.set_role(Role::ScrollBar);
                    node.add_action(Action::Click);
                }
                if node_data.is_text {
                    node.set_role(Role::TextInput);
                    node.add_action(Action::Click);
                    node.add_action(Action::Focus);
                    node.add_action(Action::SetValue);
                }
                if node_data.is_numeric {
                    node.set_role(Role::TextInput);
                    node.add_action(Action::Click);
                    node.add_action(Action::Focus);
                    node.add_action(Action::SetValue);
                }
                if node_data.is_password {
                    node.set_role(Role::PasswordInput);
                    node.add_action(Action::Click);
                    node.add_action(Action::Focus);
                    node.add_action(Action::SetValue);
                }

                // ユーザーが明示的に role を指定していた場合は最優先
                if let Some(explicit_role) = node_data.role {
                    node.set_role(explicit_role);
                }

                update_nodes.push((node_data.id, node));
            }

            let mut window_node = Node::new(Role::Window);
            window_node.set_children(vec![snapshot.root_id]);
            update_nodes.push((ROOT_ID, window_node));

            let tree = TreeInfo::new(ROOT_ID);

            let update = TreeUpdate {
                nodes: update_nodes,
                tree: Some(tree),
                tree_id: TreeId::ROOT,
                focus: snapshot.focused_id.unwrap_or(ROOT_ID),
            };

            let buffer = snapshot.nodes; // drain済み（len: 0, cap: 保持）

            // メインスレッドへタスクとして送信
            let _ = task_sender.send(move |cx| {
                if let Some(ref mut adapter) = cx.acce.acce_adapter.0
                    && let Some(events) = adapter.update_if_active(|| update)
                {
                    events.raise();
                }
                // 空バッファを返却して次回フレームで再利用
                cx.acce.acce_buffer.0 = Some(buffer);
            });
        }
    }

    /// 再利用可能なバッファを取り出す（存在しなければ新規確保）
    #[inline]
    pub(crate) fn take_buffer(&mut self) -> Vec<NodeSnapshot> {
        self.acce_buffer
            .take()
            .unwrap_or_else(|| Vec::with_capacity(128))
    }

    /// スナップショットをワーカーへ送信
    #[inline]
    pub(crate) fn send_snapshot(&mut self, snapshot: AccessibilitySnapshot) {
        if let Some(ref sender) = self.acce_worker_sender.0 {
            let _ = sender.send(snapshot);
        }
    }

    /// `TreeUpdate` 用のデータ収集
    #[inline]
    pub(crate) fn build_accessibility_snapshot(
        buffer: &mut Vec<NodeSnapshot>,
        id: Entity,
        user_node: Option<Node>,
        topo_children: &ChildrenSecondary,
        topo_active_masks: &ActiveMasksSecondary,
        evt_listeners: &EventListenersSparse,
        cont_text_contents: &TextContentsSparse,
        cont_input_contents: &InputContentsSparse,
        lay_basic: &BasicLayoutsSecondary,
        lay_resolved_basic: &ResolvedBasicSecondary,
        out_rects: &RectsSecondary,
        debug: &DebugStore,
        acce_accessibility: &AccessibilitySparse,
    ) {
        let rect = out_rects.find_or_default(id, debug);
        let basic = lay_resolved_basic.find_or(id, &DEFAULT_BASIC, debug);

        let children = topo_children
            .find(id)
            .map_or_else(Vec::new, |children_small| {
                children_small
                    .iter()
                    .copied()
                    .filter(|&c_id| {
                        if let Some(c_basic) = lay_basic.find(c_id) {
                            // Display::None または Hidden の子は A11y ツリーから除外
                            c_basic.display != Display::None
                                && c_basic.content_visibility != ContentVisibility::Hidden
                        } else {
                            true
                        }
                    })
                    .map(Into::into)
                    .collect()
            });

        let mask = topo_active_masks.find_or_default(id, debug);
        let listeners = evt_listeners.find(id);

        let is_pressed = mask.has(ComponentMask::STATE_PRESSED);
        let pressed = if is_pressed || listeners.is_some_and(|l| l.on_click.is_some()) {
            Some(is_pressed)
        } else {
            None
        };

        let is_focused = mask.has(ComponentMask::STATE_FOCUSED)
            || mask.has(ComponentMask::STATE_FOCUSED_VISIBLE);

        let is_focusable = is_focused
            || listeners.is_some_and(|l| l.on_focus.is_some())
            || mask.has(ComponentMask::STYLE_FOCUSABLE);

        let mut focused = if is_focusable { Some(is_focused) } else { None };

        let is_actived = mask.has(ComponentMask::STATE_ACTIVED);
        let actived = if is_actived || listeners.is_some_and(|l| l.on_active.is_some()) {
            Some(is_actived)
        } else {
            None
        };

        let is_selected = mask.has(ComponentMask::STATE_SELECTED);
        let selected = if is_selected || listeners.is_some_and(|l| l.on_select.is_some()) {
            Some(is_selected)
        } else {
            None
        };

        let is_disabled = mask.has(ComponentMask::STATE_DISABLED);
        let disabled = if is_disabled || listeners.is_some_and(|l| l.on_disable.is_some()) {
            Some(is_disabled)
        } else {
            None
        };

        let blur = listeners.is_some_and(|l| l.on_blur.is_some());

        let is_scrollable = if mask.has(ComponentMask::STYLE_OVERFLOW) {
            matches!(
                (basic.overflow.x, basic.overflow.y),
                (_, Overflow::Scroll) | (Overflow::Scroll, _)
            )
        } else {
            false
        };

        let display = if mask.has(ComponentMask::STYLE_DISPLAY) {
            basic.display == Display::None
        } else {
            false
        };

        let is_content_hidden = basic.content_visibility == ContentVisibility::Hidden;
        let is_hidden = display || is_content_hidden || rect.width == 0.0 || rect.height == 0.0;
        let scrollbar = mask.has(ComponentMask::STYLE_SCROLLBAR);

        let base_node = acce_accessibility
            .find(id)
            .map(|f| f.clone().unwrap_or(Node::new(Role::Unknown)));

        // 指定がある場合はそれを、無い場合は自身のテキストコンテンツ、それもない場合は子要素のラベル
        let label = if let Some(node) = &base_node {
            node.label().map(|f| Arc::new(f.to_owned().into()))
        } else if mask.has_text_content() {
            cont_text_contents.find(id).map(|t| Arc::new(t.0.clone()))
        } else if let Some(children) = topo_children.find(id) {
            children.iter().find_map(|c| {
                cont_text_contents
                    .find(*c)
                    .map(|text| Arc::new(text.0.clone()))
            })
        } else {
            None
        };

        let mut is_text = false;
        let mut is_numeric = false;
        let mut is_password = false;
        let mut placeholder = None;

        let value = if mask.has_input_content() {
            // 入力要素はデフォルトでフォーカス可能
            focused = Some(true);
            if let Some(contents) = cont_input_contents.find(id) {
                if contents.numeric_only {
                    is_numeric = true;
                } else if contents.mask_text.is_some() {
                    is_password = true;
                } else {
                    is_text = true;
                }
                placeholder = contents.placeholder.clone().map(Arc::new);
                Some(Arc::new(contents.to_michiu().0))
            } else {
                None
            }
        } else if let Some(children) = topo_children.find(id) {
            children.iter().find_map(|child| {
                if let Some(contents) = cont_input_contents.find(*child) {
                    if contents.numeric_only {
                        is_numeric = true;
                    } else if contents.mask_text.is_some() {
                        is_password = true;
                    } else {
                        is_text = true;
                    }
                    placeholder = contents.placeholder.clone().map(Arc::new);
                    Some(Arc::new(contents.to_michiu().0))
                } else {
                    None
                }
            })
        } else {
            None
        };

        // disabled が Some(true) なら入力要素も含め全てフォーカス不可
        if disabled == Some(true) {
            focused = None; // Some(false) は Action::Focus が付く
        }

        // 推論タグ経由の Node をベースにして推論用 Node を構築
        let mut user_node = user_node;
        let mut role = None;
        if let Some(node) = base_node {
            role = Some(node.role());
            user_node = Some(node);
        }

        buffer.push(NodeSnapshot {
            id: id.into(),
            children,
            user_node,
            bounds: rect.into(),
            role,
            is_scrollable,
            is_hidden,
            label,
            value,
            placeholder,
            is_text,
            is_numeric,
            is_password,
            scrollbar,
            pressed,
            selected,
            disabled,
            focused,
            blur,
            actived,
        });
    }

    #[inline]
    #[must_use]
    pub fn acce_accessibility(&self) -> &AccessibilitySparse {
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
    pub fn acce_accessibility_mut(&mut self) -> &mut AccessibilitySparse {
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

impl Default for AccessibilityStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
