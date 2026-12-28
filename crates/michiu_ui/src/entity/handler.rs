use crate::{
    Context, EffectCategory, ElementState, Entity, EventListener, EventListeners, ImeState,
    IntoEffectProp, IntoProp, LayoutPoint, MichiuSoA, Modifiers, MouseButton, Pipeline, StateFlag,
    VirtualKey, with_context,
};
use michiu_view::{borrow_mut, borrow_ref};
use std::path::PathBuf;

impl Entity {
    /// この要素に対応する `EventListeners` が `SoA` 上に存在しない場合は新規に作成し、
    /// 可変参照を取得して渡されたクロージャを実行。
    #[inline]
    pub(crate) fn get_or_create_listeners<R>(self, f: impl FnOnce(&mut EventListener) -> R) -> R {
        with_context(|cx| {
            // SparseSecondaryMap にキーが存在しない場合は Default (すべて None) で差し込む
            if !borrow_ref!(cx, EventListeners).contains_key(self) {
                borrow_mut!(cx, EventListeners).insert(self, EventListener::default());
            }
            let listeners = borrow_mut!(cx, EventListeners).unpack().at_mut(self);
            f(listeners)
        })
    }

    /// Registers an event that fires when the left mouse button is released.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_click<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_click_with(move |_cx| f())
    }

    /// Registers an event that fires when the left mouse button is released.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_click_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_click.take() {
                let mut f = f;
                l.on_click = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_click = Some(Box::new(f));
            }
        });
        self
    }

    /// Registers an event that fires when the right mouse button is released.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_right_click<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_right_click_with(move |_cx| f())
    }

    /// Registers an event that fires when the right mouse button is released.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_right_click_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_right_click.take() {
                let mut f = f;
                l.on_right_click = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_right_click = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when raw mouse button input occurs.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_mouse_input<F>(self, mut f: F) -> Self
    where
        F: FnMut(MouseButton, Modifiers, ElementState) + 'static,
    {
        self.on_mouse_input_with(move |_cx, btn, mods, state| f(btn, mods, state))
    }

    /// Register an event that fires when raw mouse button input occurs.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_mouse_input_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, MouseButton, Modifiers, ElementState) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_mouse_input.take() {
                let mut f = f;
                l.on_mouse_input = Some(Box::new(move |cx, btn, mods, state| {
                    existing(cx, btn, mods, state);
                    f(cx, btn, mods, state);
                }));
            } else {
                l.on_mouse_input = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when the mouse pointer enters the visible bounds of an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_mouse_enter<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_mouse_enter_with(move |_cx| f())
    }

    /// Register an event that fires when the mouse pointer enters the visible bounds of an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_mouse_enter_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_mouse_enter.take() {
                let mut f = f;
                l.on_mouse_enter = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_mouse_enter = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when the mouse pointer moves outside the visible boundaries of an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_mouse_leave<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_mouse_leave_with(move |_cx| f())
    }

    /// Register an event that fires when the mouse pointer moves outside the visible boundaries of an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_mouse_leave_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_mouse_leave.take() {
                let mut f = f;
                l.on_mouse_leave = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_mouse_leave = Some(Box::new(f));
            }
        });
        self
    }

    /// Registers an event that fires when the mouse pointer moves within an entity.
    ///
    /// The callback receives a `LayoutPoint`,
    /// which is a logical coordinate system with the entity's top-left corner as the origin (0, 0).
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_cursor_moved<F>(self, mut f: F) -> Self
    where
        F: FnMut(LayoutPoint) + 'static,
    {
        self.on_cursor_moved_with(move |_cx, point| f(point))
    }

    /// Registers an event that fires when the mouse pointer moves within an entity.
    ///
    /// The callback receives a `LayoutPoint`,
    /// which is a logical coordinate system with the entity's top-left corner as the origin (0, 0).
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_cursor_moved_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, LayoutPoint) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_cursor_moved.take() {
                let mut f = f;
                l.on_cursor_moved = Some(Box::new(move |cx, p| {
                    existing(cx, p);
                    f(cx, p);
                }));
            } else {
                l.on_cursor_moved = Some(Box::new(f));
            }
        });
        self
    }

    /// Registers an event that fires when the mouse wheel is scrolled over this entity.
    ///
    /// The callback is passed the values of `scroll_x` and `scroll_y`, converted to logical pixels.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_mouse_wheel<F>(self, mut f: F) -> Self
    where
        F: FnMut(f32, f32) + 'static,
    {
        self.on_mouse_wheel_with(move |_cx, sx, sy| f(sx, sy))
    }

    /// Registers an event that fires when the mouse wheel is scrolled over this entity.
    ///
    /// The callback is passed the values of `scroll_x` and `scroll_y`, converted to logical pixels.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_mouse_wheel_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, f32, f32) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_mouse_wheel.take() {
                let mut f = f;
                l.on_mouse_wheel = Some(Box::new(move |cx, sx, sy| {
                    existing(cx, sx, sy);
                    f(cx, sx, sy);
                }));
            } else {
                l.on_mouse_wheel = Some(Box::new(f));
            }
        });
        self
    }

    /// Registers an event that fires when an entity is dragged
    /// (moving the mouse while holding down the left mouse button).
    ///
    /// The callback receives a `LayoutPoint`, which represents the difference in position from the previous frame.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_drag<F>(self, mut f: F) -> Self
    where
        F: FnMut(LayoutPoint) + 'static,
    {
        self.on_drag_with(move |_cx, delta| f(delta))
    }

    /// Registers an event that fires when an entity is dragged
    /// (moving the mouse while holding down the left mouse button).
    ///
    /// The callback receives a `LayoutPoint`, which represents the difference in position from the previous frame.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_drag_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, LayoutPoint) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_drag.take() {
                let mut f = f;
                l.on_drag = Some(Box::new(move |cx, p| {
                    existing(cx, p);
                    f(cx, p);
                }));
            } else {
                l.on_drag = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires the moment the mouse hovers over an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_hover<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_hover_with(move |_cx| f())
    }

    /// Register an event that fires the moment the mouse hovers over an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_hover_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_hover.take() {
                let mut f = f;
                l.on_hover = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_hover = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when a physical keyboard key is pressed
    /// (valid only when the entity has focus).
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_keyboard_input<F>(self, mut f: F) -> Self
    where
        F: FnMut(VirtualKey, Modifiers, ElementState) + 'static,
    {
        self.on_keyboard_input_with(move |_cx, key, mods, state| f(key, mods, state))
    }

    /// Register an event that fires when a physical keyboard key is pressed
    /// (valid only when the entity has focus).
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_keyboard_input_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, VirtualKey, Modifiers, ElementState) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_keyboard_input.take() {
                let mut f = f;
                l.on_keyboard_input = Some(Box::new(move |cx, key, mods, state| {
                    existing(cx, key, mods, state);
                    f(cx, key, mods, state);
                }));
            } else {
                l.on_keyboard_input = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when a single character is entered and confirmed.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_char_input<F>(self, mut f: F) -> Self
    where
        F: FnMut(char) + 'static,
    {
        self.on_char_input_with(move |_cx, c| f(c))
    }

    /// Register an event that fires when a single character is entered and confirmed.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_char_input_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, char) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_char_input.take() {
                let mut f = f;
                l.on_char_input = Some(Box::new(move |cx, c| {
                    existing(cx, c);
                    f(cx, c);
                }));
            } else {
                l.on_char_input = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event to capture updates to text converted by the IME, the caret, and the confirmed text string.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_ime<F>(self, mut f: F) -> Self
    where
        F: FnMut(ImeState) + 'static,
    {
        self.on_ime_with(move |_cx, state| f(state))
    }

    /// Register an event to capture updates to text converted by the IME, the caret, and the confirmed text string.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_ime_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, ImeState) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_ime.take() {
                let mut f = f;
                l.on_ime = Some(Box::new(move |cx, state| {
                    existing(cx, state.clone());
                    f(cx, state);
                }));
            } else {
                l.on_ime = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when files or folders are dragged and dropped onto this entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_file_dropped<F>(self, mut f: F) -> Self
    where
        F: FnMut(Vec<PathBuf>) + 'static,
    {
        self.on_file_dropped_with(move |_cx, paths| f(paths))
    }

    /// Register an event that fires when files are dropped onto this entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_file_dropped_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, Vec<PathBuf>) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_file_dropped.take() {
                let mut f = f;
                l.on_file_dropped = Some(Box::new(move |cx, paths| {
                    existing(cx, paths.clone());
                    f(cx, paths);
                }));
            } else {
                l.on_file_dropped = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when a file is dragged onto an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_file_drag_enter<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_file_drag_enter_with(move |_cx| f())
    }

    /// Register an event that fires when a file is dragged onto an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_file_drag_enter_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_file_drag_enter.take() {
                let mut f = f;
                l.on_file_drag_enter = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_file_drag_enter = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when a file is dragged off an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_file_drag_leave<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_file_drag_leave_with(move |_cx| f())
    }

    /// Register an event that fires when a file is dragged off an entity.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_file_drag_leave_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_file_drag_leave.take() {
                let mut f = f;
                l.on_file_drag_leave = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_file_drag_leave = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when an entity gains input focus for the first time.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_focus<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_focus_with(move |_cx| f())
    }

    /// Register an event that fires when an entity gains input focus for the first time.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_focus_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_focus.take() {
                let mut f = f;
                l.on_focus = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_focus = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires when the entity loses focus—for example, when another entity is clicked.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_blur<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_blur_with(move |_cx| f())
    }

    /// Register an event that fires when the entity loses focus—for example, when another entity is clicked.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_blur_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_blur.take() {
                let mut f = f;
                l.on_blur = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_blur = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires the moment an entity is disabled.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_disable<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_disable_with(move |_cx| f())
    }

    /// Register an event that fires the moment an entity is disabled.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_disable_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_disable.take() {
                let mut f = f;
                l.on_disable = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_disable = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires the moment an entity is actived.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_active<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_active_with(move |_cx| f())
    }

    /// Register an event that fires the moment an entity is actived.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_active_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_active.take() {
                let mut f = f;
                l.on_active = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_active = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that fires the moment an entity is selected.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_select<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_select_with(move |_cx| f())
    }

    /// Register an event that fires the moment an entity is selected.
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_select_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_select.take() {
                let mut f = f;
                l.on_select = Some(Box::new(move |cx| {
                    existing(cx);
                    f(cx);
                }));
            } else {
                l.on_select = Some(Box::new(f));
            }
        });
        self
    }

    /// Register an event that is called every frame during a dnd drag operation.
    ///
    /// Arguments: (Source `Entity`, `Entity` of the currently overlapping drop destination)
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drag_interactive<F>(self, mut f: F) -> Self
    where
        F: FnMut(Entity, Option<Entity>) + 'static,
    {
        self.on_dnd_drag_interactive_with(move |_cx, src, dst| f(src, dst))
    }

    /// Register an event that is called every frame during a dnd drag operation.
    ///
    /// Arguments: (Source `Entity`, `Entity` of the currently overlapping drop destination)
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drag_interactive_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, Entity, Option<Entity>) + 'static,
    {
        self.get_or_create_listeners(|l| {
            l.on_dnd_drag_interactive = Some(Box::new(f));
        });
        self
    }

    /// Register an event that is triggered every frame during a drag-and-drop operation.
    ///
    /// Arguments: (Source `Entity`, `Entity` of the currently overlapping entity)
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drag_passive<F>(self, mut f: F) -> Self
    where
        F: FnMut(Entity, Option<Entity>) + 'static,
    {
        self.on_dnd_drag_passive_with(move |_cx, src, dst| f(src, dst))
    }

    /// Register an event that is triggered every frame during a drag-and-drop operation.
    ///
    /// Arguments: (Source `Entity`, `Entity` of the currently overlapping entity)
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drag_passive_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, Entity, Option<Entity>) + 'static,
    {
        self.get_or_create_listeners(|l| {
            l.on_dnd_drag_passive = Some(Box::new(f));
        });
        self
    }

    /// Register an event that is triggered when a drop is completed
    ///  (whether it succeeds or fails due to being outside the area).
    ///
    /// Arguments: (Source `Entity`, Destination `Entity` (None if the operation fails))
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drop_interactive<F>(self, mut f: F) -> Self
    where
        F: FnMut(Entity, Option<Entity>) + 'static,
    {
        self.on_dnd_drop_interactive_with(move |_cx, src, dst| f(src, dst))
    }

    /// Register an event that is triggered when a drop is completed
    ///  (whether it succeeds or fails due to being outside the area).
    ///
    /// Arguments: (Source `Entity`, Destination `Entity` (None if the operation fails))
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drop_interactive_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, Entity, Option<Entity>) + 'static,
    {
        self.get_or_create_listeners(|l| {
            l.on_dnd_drop_interactive = Some(Box::new(f));
        });
        self
    }

    /// Register an event that is triggered when a drop is completed
    ///  (whether it succeeds or fails due to being outside the area).
    ///
    /// Arguments: (Source `Entity`, Destination `Entity` (None if the operation fails))
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drop_passive<F>(self, mut f: F) -> Self
    where
        F: FnMut(Entity, Option<Entity>) + 'static,
    {
        self.on_dnd_drop_passive_with(move |_cx, src, dst| f(src, dst))
    }

    /// Register an event that is triggered when a drop is completed
    ///  (whether it succeeds or fails due to being outside the area).
    ///
    /// Arguments: (Source `Entity`, Destination `Entity` (None if the operation fails))
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drop_passive_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, Entity, Option<Entity>) + 'static,
    {
        self.get_or_create_listeners(|l| {
            l.on_dnd_drop_passive = Some(Box::new(f));
        });
        self
    }

    /// Registers an event that is called when dragging begins (the moment the placeholder is created).
    ///
    /// Arguments: (original `Entity`, created placeholder `Entity`)
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drag_start<F>(self, mut f: F) -> Self
    where
        F: FnMut(Entity, Entity) + 'static,
    {
        self.on_dnd_drag_start_with(move |_cx, src, placeholder| f(src, placeholder))
    }

    /// Registers an event that is called when dragging begins (the moment the placeholder is created).
    ///
    /// Arguments: (original `Entity`, created placeholder `Entity`)
    ///
    /// If called multiple times, events are added and executed in the order they were registered.
    #[must_use]
    #[inline]
    pub fn on_dnd_drag_start_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, Entity, Entity) + 'static,
    {
        self.get_or_create_listeners(|l| {
            l.on_dnd_drag_start = Some(Box::new(f));
        });
        self
    }

    /// Only clicks and focus/blur are automatically processed by the library.
    #[must_use]
    #[inline]
    pub fn on_a11y_action_request_with<F>(self, f: F) -> Self
    where
        F: FnMut(&mut Context, &accesskit::ActionRequest) + 'static,
    {
        self.get_or_create_listeners(|l| {
            if let Some(mut existing) = l.on_a11y_action.take() {
                let mut f = f;
                l.on_a11y_action = Some(Box::new(move |cx, req| {
                    existing(cx, req);
                    f(cx, req);
                }));
            } else {
                l.on_a11y_action = Some(Box::new(f));
            }
        });
        self
    }

    /// Only clicks and focus/blur are automatically processed by the library.
    #[must_use]
    #[inline]
    pub fn on_a11y_action_request<F>(self, mut f: F) -> Self
    where
        F: FnMut(&accesskit::ActionRequest) + 'static,
    {
        self.on_a11y_action_request_with(move |_cx, req| f(req))
    }

    #[must_use]
    #[inline]
    pub fn on_a11y_action_with<F>(self, mut f: F) -> Self
    where
        F: FnMut(&mut Context, &accesskit::Action) + 'static,
    {
        self.on_a11y_action_request_with(move |cx, req| {
            f(cx, &req.action);
        })
    }
    #[must_use]
    #[inline]
    pub fn on_a11y_action<F>(self, mut f: F) -> Self
    where
        F: FnMut(&accesskit::Action) + 'static,
    {
        self.on_a11y_action_request_with(move |_cx, req| {
            f(&req.action);
        })
    }

    #[must_use]
    #[inline]
    pub fn on_a11y_action_data_with<F>(self, mut f: F) -> Self
    where
        F: FnMut(&mut Context, accesskit::Action, Option<&accesskit::ActionData>) + 'static,
    {
        self.on_a11y_action_request_with(move |cx, req| {
            f(cx, req.action, req.data.as_ref());
        })
    }
    #[must_use]
    #[inline]
    pub fn on_a11y_action_data<F>(self, mut f: F) -> Self
    where
        F: FnMut(accesskit::Action, Option<&accesskit::ActionData>) + 'static,
    {
        self.on_a11y_action_request_with(move |_cx, req| {
            f(req.action, req.data.as_ref());
        })
    }

    #[must_use]
    #[inline]
    pub fn on_a11y_set_value_with<F>(self, mut f: F) -> Self
    where
        F: FnMut(&mut Context, &Box<str>) + 'static,
    {
        self.on_a11y_action_data_with(move |cx, a, d| {
            if a == accesskit::Action::SetValue
                && let Some(data) = d
                && let accesskit::ActionData::Value(v) = data
            {
                f(cx, v);
            }
        })
    }
    #[must_use]
    #[inline]
    pub fn on_a11y_set_value<F>(self, mut f: F) -> Self
    where
        F: FnMut(&Box<str>) + 'static,
    {
        self.on_a11y_set_value_with(move |_cx, v| f(v))
    }

    #[must_use]
    #[inline]
    pub fn on_a11y_set_num_value_with<F>(self, mut f: F) -> Self
    where
        F: FnMut(&mut Context, f64) + 'static,
    {
        self.on_a11y_action_data_with(move |cx, a, d| {
            if a == accesskit::Action::SetValue
                && let Some(data) = d
                && let accesskit::ActionData::NumericValue(v) = data
            {
                f(cx, *v);
            }
        })
    }
    #[must_use]
    #[inline]
    pub fn on_a11y_set_num_value<F>(self, mut f: F) -> Self
    where
        F: FnMut(f64) + 'static,
    {
        self.on_a11y_set_num_value_with(move |_cx, v| f(v))
    }

    /// `Action::Expand` -> `true`
    ///
    /// `Action::Collapse` -> `false`
    #[must_use]
    #[inline]
    pub fn on_a11y_expand_with<F>(self, mut f: F) -> Self
    where
        F: FnMut(&mut Context, bool) + 'static,
    {
        self.on_a11y_action_with(move |cx, a| {
            let expanded = match a {
                accesskit::Action::Expand => Some(true),
                accesskit::Action::Collapse => Some(false),
                _ => None,
            };
            if let Some(e) = expanded {
                f(cx, e);
            }
        })
    }
    /// `Action::Expand` -> `true`
    ///
    /// `Action::Collapse` -> `false`
    #[must_use]
    #[inline]
    pub fn on_a11y_set_expand<F>(self, mut f: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_a11y_expand_with(move |_cx, v| f(v))
    }

    /// `Action::Increment` -> `true`
    ///
    /// `Action::Decrement` -> `false`
    #[must_use]
    #[inline]
    pub fn on_a11y_step_with<F>(self, mut f: F) -> Self
    where
        F: FnMut(&mut Context, bool) + 'static,
    {
        self.on_a11y_action_with(move |cx, a| {
            let step = match a {
                accesskit::Action::Increment => Some(true),
                accesskit::Action::Decrement => Some(false),
                _ => None,
            };
            if let Some(s) = step {
                f(cx, s);
            }
        })
    }
    /// `Action::Increment` -> `true`
    ///
    /// `Action::Decrement` -> `false`
    #[must_use]
    #[inline]
    pub fn on_a11y_step<F>(self, mut f: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_a11y_step_with(move |_cx, v| f(v))
    }

    /// `Action::ShowTooltip` -> `true`
    ///
    /// `Action::HideTooltip` -> `false`
    #[must_use]
    #[inline]
    pub fn on_a11y_tooltip_with<F>(self, mut f: F) -> Self
    where
        F: FnMut(&mut Context, bool) + 'static,
    {
        self.on_a11y_action_with(move |cx, a| {
            let show = match a {
                accesskit::Action::ShowTooltip => Some(true),
                accesskit::Action::HideTooltip => Some(false),
                _ => None,
            };
            if let Some(s) = show {
                f(cx, s);
            }
        })
    }
    /// `Action::Increment` -> `true`
    ///
    /// `Action::Decrement` -> `false`
    #[must_use]
    #[inline]
    pub fn on_a11y_tooltip<F>(self, mut f: F) -> Self
    where
        F: FnMut(bool) + 'static,
    {
        self.on_a11y_step_with(move |_cx, v| f(v))
    }

    #[must_use]
    #[inline]
    pub fn on_a11y_show_context_menu_with<F>(self, mut f: F) -> Self
    where
        F: FnMut(&mut Context) + 'static,
    {
        self.on_a11y_action_with(move |cx, a| {
            if a == &accesskit::Action::ShowContextMenu {
                f(cx);
            }
        })
    }
    #[must_use]
    #[inline]
    pub fn on_a11y_show_context_menu<F>(self, mut f: F) -> Self
    where
        F: FnMut() + 'static,
    {
        self.on_a11y_show_context_menu_with(move |_cx| f())
    }

    /// It is added as `EffectCategory::Custom(None)`. Unlike other `EffectCategory` types, Custom(None) allows duplicates.
    #[inline]
    #[must_use]
    pub fn effect_with<T: 'static, M>(
        self,
        prop: impl IntoEffectProp<T, M>,
        f: impl FnMut(&mut Context, Entity, T) + 'static,
    ) -> Self {
        self.bind_prop_with(prop, EffectCategory::Custom(None), f)
    }

    /// It is added as `EffectCategory::Custom(Some(key))`. Discard the old effect only if the key is the same.
    #[inline]
    #[must_use]
    pub fn effect_keyed_with<T: 'static, M>(
        self,
        key: u64,
        prop: impl IntoEffectProp<T, M>,
        f: impl FnMut(&mut Context, Entity, T) + 'static,
    ) -> Self {
        self.bind_prop_with(prop, EffectCategory::Custom(Some(key)), f)
    }

    /// It is added as `EffectCategory::Custom(None)`. Unlike other `EffectCategory` types, Custom(None) allows duplicates.
    #[inline]
    #[must_use]
    pub fn effect<T: 'static, M>(
        self,
        prop: impl IntoEffectProp<T, M>,
        mut f: impl FnMut(Entity, T) + 'static,
    ) -> Self {
        self.bind_prop_with(prop, EffectCategory::Custom(None), move |_cx, e, val| {
            f(e, val);
        })
    }

    /// It is added as `EffectCategory::Custom(Some(key))`. Discard the old effect only if the key is the same.
    #[inline]
    #[must_use]
    pub fn effect_keyed<T: 'static, M>(
        self,
        key: u64,
        prop: impl IntoEffectProp<T, M>,
        mut f: impl FnMut(Entity, T) + 'static,
    ) -> Self {
        self.bind_prop_with(
            prop,
            EffectCategory::Custom(Some(key)),
            move |_cx, e, val| {
                f(e, val);
            },
        )
    }

    /// Automatically maps an entity's `StateFlag::Actived` based on signals and closures.
    #[inline]
    #[must_use]
    pub fn active<M>(self, active: impl IntoProp<bool, M>) -> Self {
        self.bind_prop_with(
            active.into_prop(),
            EffectCategory::ActiveState,
            |cx, id, val| {
                Pipeline::set_states(cx, id, &StateFlag::Actived, val);
            },
        )
    }

    /// Automatically maps an entity's `StateFlag::Selected` based on signals and closures.
    #[inline]
    #[must_use]
    pub fn select<M>(self, selected: impl IntoProp<bool, M>) -> Self {
        self.bind_prop_with(
            selected.into_prop(),
            EffectCategory::SelectState,
            |cx, id, val| {
                Pipeline::set_states(cx, id, &StateFlag::Selected, val);
            },
        )
    }

    /// Automatically maps an entity's `StateFlag::Disabled` based on signals and closures.
    #[inline]
    #[must_use]
    pub fn disable<M>(self, disabled: impl IntoProp<bool, M>) -> Self {
        self.bind_prop_with(
            disabled.into_prop(),
            EffectCategory::DisableState,
            |cx, id, val| {
                Pipeline::set_states(cx, id, &StateFlag::Disabled, val);
            },
        )
    }

    /// Automatically maps an entity's `StateFlag::Focused` based on signals and closures.
    #[inline]
    #[must_use]
    pub fn focus<M>(self, focused: impl IntoProp<bool, M>) -> Self {
        self.bind_prop_with(
            focused.into_prop(),
            EffectCategory::FocusState,
            |cx, id, val| {
                Pipeline::set_states(cx, id, &StateFlag::Focused, val);
            },
        )
    }
}
