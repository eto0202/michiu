use crate::{
    A11ySparse, AccessibilitySnapshot, AccessibilityStore, ComponentMask, ContInputSparse,
    ContTextSparse, ContentVisibility, DEFAULT_BASIC, DebugStore, Display, Entity,
    EventListenersSparse, LayoutBasicSecondary, LayoutResolvedBasicSecondary, MichiuSoA,
    NodeSnapshot, OutRectsSecondary, Overflow, ROOT_ID, SysTaskSender, TopoChildrenSecondary,
    TopoMasksSecondary,
};
use accesskit::{Action, Node, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use std::sync::{
    Arc,
    atomic::Ordering,
    mpsc::{Receiver, channel},
};

impl AccessibilityStore {
    #[inline]
    #[must_use]
    pub(crate) fn is_active(&self) -> bool {
        self.acce_is_active.load(Ordering::Acquire)
    }

    /// 支援技術がアクティブかつワーカー未起動の場合にスレッドを立ち上げる
    #[inline]
    pub(crate) fn ensure_worker_spawned(&mut self, sys_task_sender: SysTaskSender) {
        if !self.is_active() || self.acce_worker_sender.is_some() {
            return;
        }

        let (to_worker_tx, to_worker_rx) = channel::<AccessibilitySnapshot>();

        std::thread::Builder::new()
            .name("michiu_accessibility_worker".into())
            .spawn(move || {
                AccessibilityStore::worker_loop(to_worker_rx, sys_task_sender);
            })
            .ok();

        self.acce_worker_sender.0 = Some(to_worker_tx);
    }

    /// `TreeUpdate` の構築とタスク送信
    #[expect(clippy::needless_pass_by_value)]
    fn worker_loop(rx: Receiver<AccessibilitySnapshot>, task_sender: SysTaskSender) {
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
        topo_children: &TopoChildrenSecondary,
        topo_active_masks: &TopoMasksSecondary,
        evt_listeners: &EventListenersSparse,
        cont_text_contents: &ContTextSparse,
        cont_input_contents: &ContInputSparse,
        lay_basic: &LayoutBasicSecondary,
        lay_resolved_basic: &LayoutResolvedBasicSecondary,
        out_rects: &OutRectsSecondary,
        acce_accessibility: &A11ySparse,
        debug: &DebugStore,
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
}
