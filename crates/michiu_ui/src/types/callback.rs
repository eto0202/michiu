use crate::{
    Context, ElementState, Entity, ImeState, LayoutPoint, Modifiers, MouseButton, VirtualKey,
};
use michiu_view::borrow_mut;
use std::path::PathBuf;

macro_rules! define_event_dispatchers {
    (
        $(
            $fn_name:ident, $field_name:ident $(, $arg_name:ident : $arg_type:ty)*;
        )*
    ) => {
        $(
            #[inline]
            #[allow(dead_code)]
            pub(crate) fn $fn_name(
                cx: &mut Context,
                e: Entity,
                $($arg_name : $arg_type),*
            ) {
                // events.evt_listeners から該当のハンドラを一時的に take する
                if let Some(mut handler) = borrow_mut!(cx, crate::EventListeners)
                    .get_mut(e)
                    .and_then(|l| l.$field_name.take())
                {
                    let _guard = crate::ActiveEntityGuard::new(e);
                    // コールバックを安全に実行
                    handler(cx, $($arg_name),*);
                    // 実行後コールバックを書き戻す
                    if let Some(l) = borrow_mut!(cx, crate::EventListeners).get_mut(e) {
                        l.$field_name = Some(handler);
                    }
                }
            }
        )*
    };
}

pub type ClickCallback = Box<dyn FnMut(&mut Context) + 'static>;
pub type MouseCallback =
    Box<dyn FnMut(&mut Context, MouseButton, Modifiers, ElementState) + 'static>;
pub type CursorMovedCallback = Box<dyn FnMut(&mut Context, LayoutPoint) + 'static>;
pub type MouseWheelCallback = Box<dyn FnMut(&mut Context, f32, f32) + 'static>;
pub type DragCallback = Box<dyn FnMut(&mut Context, LayoutPoint) + 'static>;
pub type KeyCallback = Box<dyn FnMut(&mut Context, VirtualKey, Modifiers, ElementState) + 'static>;
pub type CharCallback = Box<dyn FnMut(&mut Context, char) + 'static>;
pub type ImeCallback = Box<dyn FnMut(&mut Context, ImeState) + 'static>;
pub type FileDropCallback = Box<dyn FnMut(&mut Context, Vec<PathBuf>) + 'static>;
pub type FileDragCallback = Box<dyn FnMut(&mut Context) + 'static>;
pub type SimpleCallback = Box<dyn FnMut(&mut Context) + 'static>;

// 各コールバックの引数: (context, ドラッグ元のEntity, 現在ホバーまたはドロップされた対象のEntity)
// 失敗時は対象が None
pub type InteractiveDragCallback = Box<dyn FnMut(&mut Context, Entity, Option<Entity>) + 'static>;
pub type PassiveDragCallback = Box<dyn FnMut(&mut Context, Entity, Option<Entity>) + 'static>;
pub type InteractiveDropCallback = Box<dyn FnMut(&mut Context, Entity, Option<Entity>) + 'static>;
pub type PassiveDropCallback = Box<dyn FnMut(&mut Context, Entity, Option<Entity>) + 'static>;
// ドラッグ開始時のコールバック型。生成されたプレースホルダーの Entity を受け取れます。
// 引数: (context, ドラッグ元のオリジナル要素, 生成されたプレースホルダー要素)
pub type DragStartCallback = Box<dyn FnMut(&mut Context, Entity, Entity) + 'static>;

pub type A11yActionCallback = Box<dyn FnMut(&mut Context, &accesskit::ActionRequest) + 'static>;

/// Events bound to individual entities.
#[derive(Default)]
pub struct EventListener {
    pub on_click: Option<ClickCallback>,
    pub on_right_click: Option<SimpleCallback>,
    pub on_mouse_input: Option<MouseCallback>,
    pub on_mouse_enter: Option<SimpleCallback>,
    pub on_mouse_leave: Option<SimpleCallback>,
    pub on_cursor_moved: Option<CursorMovedCallback>,
    pub on_mouse_wheel: Option<MouseWheelCallback>,
    pub on_drag: Option<DragCallback>,
    pub on_hover: Option<SimpleCallback>,
    pub on_focus: Option<SimpleCallback>,
    pub on_blur: Option<SimpleCallback>,
    pub on_disable: Option<SimpleCallback>,
    pub on_active: Option<SimpleCallback>,
    pub on_select: Option<SimpleCallback>,
    pub on_keyboard_input: Option<KeyCallback>,
    pub on_char_input: Option<CharCallback>,
    pub on_ime: Option<ImeCallback>,
    pub on_file_dropped: Option<FileDropCallback>,
    pub on_file_drag_enter: Option<FileDragCallback>,
    pub on_file_drag_leave: Option<FileDragCallback>,
    pub on_dnd_drag_interactive: Option<InteractiveDragCallback>,
    pub on_dnd_drag_passive: Option<PassiveDragCallback>,
    pub on_dnd_drop_interactive: Option<InteractiveDropCallback>,
    pub on_dnd_drop_passive: Option<PassiveDropCallback>,
    pub on_dnd_drag_start: Option<DragStartCallback>,
    pub on_a11y_action: Option<A11yActionCallback>,
}

define_event_dispatchers! {
    // マウス・クリック
    handle_on_click, on_click;
    handle_on_right_click, on_right_click;
    handle_on_mouse_input, on_mouse_input, button: MouseButton, modifiers: Modifiers, state: ElementState;
    handle_on_mouse_enter, on_mouse_enter;
    handle_on_mouse_leave, on_mouse_leave;
    handle_on_cursor_moved, on_cursor_moved, pos: LayoutPoint;
    handle_on_mouse_wheel, on_mouse_wheel, delta_x: f32, delta_y: f32;
    handle_on_drag, on_drag, delta: LayoutPoint;

    // ステート変化
    handle_on_hover, on_hover;
    handle_on_focus, on_focus;
    handle_on_blur, on_blur;
    handle_on_disable, on_disable;
    handle_on_active, on_active;
    handle_on_select, on_select;

    // キーボード・入力
    handle_on_keyboard_input, on_keyboard_input, key: VirtualKey, modifiers: Modifiers, state: ElementState;
    handle_on_char_input, on_char_input, ch: char;
    handle_on_ime, on_ime, info: ImeState;

    // ファイルドロップ
    handle_on_file_dropped, on_file_dropped, paths: Vec<PathBuf>;
    handle_on_file_drag_enter, on_file_drag_enter;
    handle_on_file_drag_leave, on_file_drag_leave;

    // ドラッグ＆ドロップ
    handle_on_dnd_drag_interactive, on_dnd_drag_interactive, origin: Entity, target: Option<Entity>;
    handle_on_dnd_drag_passive, on_dnd_drag_passive, origin: Entity, target: Option<Entity>;
    handle_on_dnd_drop_interactive, on_dnd_drop_interactive, origin: Entity, target: Option<Entity>;
    handle_on_dnd_drop_passive, on_dnd_drop_passive, origin: Entity, target: Option<Entity>;
    handle_on_dnd_drag_start, on_dnd_drag_start, origin: Entity, placeholder: Entity;

    handle_on_a11y_action, on_a11y_action, req: &accesskit::ActionRequest;
}

impl std::fmt::Debug for EventListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EventListeners")
            .field("on_click", &self.on_click.as_ref().map(|_| "FnMut"))
            .field(
                "on_right_click",
                &self.on_right_click.as_ref().map(|_| "FnMut"),
            )
            .field(
                "on_mouse_input",
                &self
                    .on_mouse_input
                    .as_ref()
                    .map(|_| "FnMut(MouseButton, Modifiers, ElementState)"),
            )
            .field(
                "on_mouse_enter",
                &self.on_mouse_enter.as_ref().map(|_| "FnMut"),
            )
            .field(
                "on_mouse_leave",
                &self.on_mouse_leave.as_ref().map(|_| "FnMut"),
            )
            .field(
                "on_cursor_moved",
                &self.on_cursor_moved.as_ref().map(|_| "FnMut(LayoutPoint)"),
            )
            .field(
                "on_mouse_wheel",
                &self.on_mouse_wheel.as_ref().map(|_| "FnMut(f32, f32)"),
            )
            .field(
                "on_drag",
                &self.on_drag.as_ref().map(|_| "FnMut(LayoutPoint)"),
            )
            .field(
                "on_keyboard_input",
                &self
                    .on_keyboard_input
                    .as_ref()
                    .map(|_| "FnMut(VirtualKey, Modifiers, ElementState)"),
            )
            .field(
                "on_char_input",
                &self.on_char_input.as_ref().map(|_| "FnMut(char)"),
            )
            .field("on_ime", &self.on_ime.as_ref().map(|_| "FnMut(ImeState)"))
            .field(
                "on_file_dropped",
                &self.on_file_dropped.as_ref().map(|_| "FnMut(Vec<PathBuf>)"),
            )
            .field(
                "on_file_drag_enter",
                &self.on_file_drag_enter.as_ref().map(|_| "FnMut"),
            )
            .field(
                "on_file_drag_leave",
                &self.on_file_drag_leave.as_ref().map(|_| "FnMut"),
            )
            .field("on_hover", &self.on_hover.as_ref().map(|_| "FnMut"))
            .field("on_focus", &self.on_focus.as_ref().map(|_| "FnMut"))
            .field("on_blur", &self.on_blur.as_ref().map(|_| "FnMut"))
            .field("on_disable", &self.on_disable.as_ref().map(|_| "FnMut"))
            .field("on_active", &self.on_active.as_ref().map(|_| "FnMut"))
            .field("on_select", &self.on_select.as_ref().map(|_| "FnMut"))
            .field(
                "on_dnd_drag_interactive",
                &self
                    .on_dnd_drag_interactive
                    .as_ref()
                    .map(|_| "FnMut(Entity, Option<Entity>)"),
            )
            .field(
                "on_dnd_drag_passive",
                &self
                    .on_dnd_drag_passive
                    .as_ref()
                    .map(|_| "FnMut(Entity, Option<Entity>)"),
            )
            .field(
                "on_dnd_drop_interactive",
                &self
                    .on_dnd_drop_interactive
                    .as_ref()
                    .map(|_| "FnMut(Entity, Option<Entity>)"),
            )
            .field(
                "on_dnd_drop_passive",
                &self
                    .on_dnd_drop_passive
                    .as_ref()
                    .map(|_| "FnMut(Entity, Option<Entity>)"),
            )
            .field(
                "on_dnd_drag_start",
                &self
                    .on_dnd_drag_start
                    .as_ref()
                    .map(|_| "FnMut(Entity, Entity)"),
            )
            .field(
                "on_a11y_action",
                &self
                    .on_a11y_action
                    .as_ref()
                    .map(|_| "FnMut(&ActionRequest)"),
            )
            .finish()
    }
}
