use crate::{
    A11yNodes, AccessibilitySnapshot, A11yStore, ComponentMask, ContInputs, ContTexts,
    ContentVisibility, DEFAULT_BASIC, DebugStore, Display, Entity, EventListeners, LayoutBasics,
    LayoutResolvedBasics, MichiuSoA, NodeSnapshot, OutRects, Overflow, ROOT_ID, SysTaskSender,
    TopoChildren, TopoMasks,
};
use accesskit::{Action, Node, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use michiu_view::{ViewRef, view_fn};
use std::sync::{
    Arc,
    atomic::Ordering,
    mpsc::{Receiver, channel},
};

impl A11yStore {
    #[inline]
    #[must_use]
    pub(crate) fn is_active(&self) -> bool {
        self.a11y_is_active.load(Ordering::Acquire)
    }

    /// 支援技術がアクティブかつワーカー未起動の場合にスレッドを立ち上げる
    #[inline]
    pub(crate) fn ensure_worker_spawned(&mut self, sys_task_sender: SysTaskSender) {
        if !self.is_active() || self.a11y_worker_sender.is_some() {
            return;
        }

        let (to_worker_tx, to_worker_rx) = channel::<AccessibilitySnapshot>();

        std::thread::Builder::new()
            .name("michiu_accessibility_worker".into())
            .spawn(move || {
                A11yStore::worker_loop(to_worker_rx, sys_task_sender);
            })
            .ok();

        self.a11y_worker_sender.0 = Some(to_worker_tx);
    }

    /// `TreeUpdate` の構築とタスク送信
    #[expect(clippy::needless_pass_by_value)]
    fn worker_loop(rx: Receiver<AccessibilitySnapshot>, task_sender: SysTaskSender) {
        while let Ok(mut snapshot) = rx.recv() {
            // ノードが空の場合は OS のツリーを破壊しないようスキップ
            if snapshot.nodes.is_empty() {
                let buffer = snapshot.nodes;
                let _ = task_sender.send(move |context| {
                    context.a11y.a11y_buffer.0 = Some(buffer);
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
                if let Some(ref mut adapter) = cx.a11y.a11y_adapter.0
                    && let Some(events) = adapter.update_if_active(|| update)
                {
                    events.raise();
                }
                // 空バッファを返却して次回フレームで再利用
                cx.a11y.a11y_buffer.0 = Some(buffer);
            });
        }
    }

    /// 再利用可能なバッファを取り出す（存在しなければ新規確保）
    #[inline]
    pub(crate) fn take_buffer(&mut self) -> Vec<NodeSnapshot> {
        self.a11y_buffer
            .take()
            .unwrap_or_else(|| Vec::with_capacity(128))
    }

    /// スナップショットをワーカーへ送信
    #[inline]
    pub(crate) fn send_snapshot(&mut self, snapshot: AccessibilitySnapshot) {
        if let Some(ref sender) = self.a11y_worker_sender.0 {
            let _ = sender.send(snapshot);
        }
    }

    /// `TreeUpdate` 用のデータ収集
    #[inline]
    #[view_fn]
    pub(crate) fn build_accessibility_snapshot(
        buffer: &mut Vec<NodeSnapshot>,
        e: Entity,
        user_node: Option<Node>,
        deps: ViewRef<(
            TopoChildren,
            TopoMasks,
            EventListeners,
            ContTexts,
            ContInputs,
            LayoutBasics,
            LayoutResolvedBasics,
            OutRects,
            A11yNodes,
            DebugStore,
        )>,
    ) {
        let debug = deps.debug_store;
        let rect = deps.out_rects.find_or_default(e, debug);
        let basic = deps
            .layout_resolved_basics
            .find_or(e, &DEFAULT_BASIC, debug);

        let children = deps
            .topo_children
            .find(e)
            .map_or_else(Vec::new, |children_small| {
                children_small
                    .iter()
                    .copied()
                    .filter(|&c_id| {
                        if let Some(c_basic) = deps.layout_basics.find(c_id) {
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

        let mask = deps.topo_masks.find_or_default(e, debug);
        let listeners = deps.event_listeners.find(e);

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

        let base_node = deps
            .a11y_nodes
            .find(e)
            .map(|f| f.clone().unwrap_or(Node::new(Role::Unknown)));

        // 指定がある場合はそれを、無い場合は自身のテキストコンテンツ、それもない場合は子要素のラベル
        let label = if let Some(node) = &base_node {
            node.label().map(|f| Arc::new(f.to_owned().into()))
        } else if mask.has_text_content() {
            deps.cont_texts.find(e).map(|t| Arc::new(t.0.clone()))
        } else if let Some(children) = deps.topo_children.find(e) {
            children.iter().find_map(|c| {
                deps.cont_texts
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
            if let Some(contents) = deps.cont_inputs.find(e) {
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
        } else if let Some(children) = deps.topo_children.find(e) {
            children.iter().find_map(|child| {
                if let Some(contents) = deps.cont_inputs.find(*child) {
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
            id: e.into(),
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
