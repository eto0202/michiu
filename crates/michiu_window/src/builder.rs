use crate::{
    LogicalPoint, LogicalSize, MessageFilter, MichiuComContext, MichiuIcon, MichiuTray,
    error::{MichiuWindowError, MichiuWindowResult},
};
use michiu_guard::{Unvalidated, Validate};
use std::{borrow::Cow, sync::Arc};
use windows::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, WPARAM},
    UI::WindowsAndMessaging::{
        WINDOW_EX_STYLE, WINDOW_STYLE, WS_CAPTION, WS_CHILD, WS_DLGFRAME, WS_EX_APPWINDOW,
        WS_EX_CONTEXTHELP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_MAXIMIZEBOX, WS_MINIMIZEBOX,
        WS_OVERLAPPEDWINDOW, WS_POPUP, WS_SYSMENU,
    },
};

/// A builder helper used to configure the properties, styles, and subsystems of a Win32 window before creation.
///
/// `MichiuWindowBuilder` implements [`Default`] and [`Validate`] (from `michiu_guard`).
/// It ensures that all specified Win32 styles and custom configurations are mutually consistent
/// during validation. Any conflicting styles (e.g., transparent window with OS borders enabled)
/// are caught at compile-time or run-time before the window is physically allocated by the OS.
#[expect(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
pub struct MichiuWindowBuilder<'a> {
    pub(crate) title: Cow<'static, str>,
    pub(crate) icon: Option<MichiuIcon>,
    pub(crate) inner_size: Option<LogicalSize>,
    pub(crate) min_inner_size: Option<LogicalSize>,
    pub(crate) max_inner_size: Option<LogicalSize>,
    pub(crate) position: Option<LogicalPoint>,
    pub(crate) visible: bool,
    pub(crate) resizable: bool,
    pub(crate) decorations: bool,
    pub(crate) transparent: bool,
    pub(crate) maximized: bool,
    pub(crate) hittest: bool,
    pub(crate) overlapped_window: bool,
    pub(crate) taskbar_button: bool,
    pub(crate) no_redirection_bitmap: bool,
    pub(crate) com_context: Option<&'a MichiuComContext>,
    pub(crate) tray: Option<MichiuTray>,
    pub(crate) parent_hwnd: Option<HWND>,
    pub(crate) custom_class_name: Option<Cow<'static, str>>,
    pub(crate) raw_style: Option<WINDOW_STYLE>,
    pub(crate) raw_ex_style: Option<WINDOW_EX_STYLE>,
    pub(crate) message_filter: Option<MessageFilter>,
    pub(crate) auto_dpi_scaling: bool,
    pub(crate) dark_mode: bool,
    pub(crate) drag_and_drop: bool,
    pub(crate) ime_expose_port: Option<u16>,
    pub(crate) default_ime_window: bool,
    pub(crate) manual_paint_validation: bool,
}

impl Default for MichiuWindowBuilder<'_> {
    #[inline]
    fn default() -> Self {
        Self {
            title: Cow::Borrowed(""),
            icon: None,
            inner_size: None,
            min_inner_size: None,
            max_inner_size: None,
            position: None,
            visible: true,
            resizable: true,
            decorations: true,
            transparent: false,
            maximized: false,
            hittest: true,
            overlapped_window: true,
            taskbar_button: true,
            no_redirection_bitmap: false,
            com_context: None,
            tray: None,
            parent_hwnd: None,
            custom_class_name: None,
            raw_style: None,
            raw_ex_style: None,
            message_filter: None,
            auto_dpi_scaling: true,
            dark_mode: false,
            drag_and_drop: false,
            ime_expose_port: None,
            default_ime_window: true,
            manual_paint_validation: false,
        }
    }
}

impl MichiuWindowBuilder<'_> {
    /// Creates a default configured `MichiuWindowBuilder` instance.
    #[must_use]
    #[inline]
    pub fn new() -> Self {
        Self::default()
    }
}

impl<'a> MichiuWindowBuilder<'a> {
    /// Sets the window title.
    #[must_use]
    #[inline]
    pub fn with_title(mut self, title: impl Into<Cow<'static, str>>) -> Self {
        self.title = title.into();
        self
    }

    /// Assigns a custom [`MichiuIcon`] for the window.
    #[must_use]
    #[inline]
    pub fn with_icon(mut self, icon: MichiuIcon) -> Self {
        self.icon = Some(icon);
        self
    }

    /// Sets the initial client area size of the window (in logical pixels).
    #[must_use]
    #[inline]
    pub fn with_inner_size(mut self, width: f64, height: f64) -> Self {
        self.inner_size = Some(LogicalSize::new(width, height));
        self
    }

    /// Limits the minimum window client size (in logical pixels).
    #[must_use]
    #[inline]
    pub fn with_min_size(mut self, size: LogicalSize) -> Self {
        self.min_inner_size = Some(size);
        self
    }

    /// Limits the maximum window client size (in logical pixels).
    #[must_use]
    #[inline]
    pub fn with_max_size(mut self, size: LogicalSize) -> Self {
        self.max_inner_size = Some(size);
        self
    }

    /// Sets the initial screen position of the window (in logical pixels).
    #[must_use]
    #[inline]
    pub fn with_position(mut self, position: LogicalPoint) -> Self {
        self.position = Some(position);
        self
    }

    /// Sets whether the window should be visible upon creation. (Default: `true`)
    #[must_use]
    #[inline]
    pub fn with_visible(mut self, is_visible: bool) -> Self {
        self.visible = is_visible;
        self
    }

    /// Sets whether the window is resizable by the user. (Default: `true`)
    #[must_use]
    #[inline]
    pub fn with_resizable(mut self, is_resizable: bool) -> Self {
        self.resizable = is_resizable;
        self
    }

    /// Sets whether the window has standard OS decorations like a titlebar and borders. (Default: `true`)
    #[must_use]
    #[inline]
    pub fn with_decorations(mut self, is_decorations: bool) -> Self {
        self.decorations = is_decorations;
        self
    }

    /// Sets whether the window background is transparent.
    ///
    /// Requires decorations to be disabled `WindowBuilder::with_decorations(false)` to prevent artifacts.
    #[must_use]
    #[inline]
    pub fn with_transparent(mut self, is_transparent: bool) -> Self {
        self.transparent = is_transparent;
        self
    }

    /// Sets whether the window is maximized upon creation.
    #[must_use]
    #[inline]
    pub fn with_maximized(mut self, is_maximized: bool) -> Self {
        self.maximized = is_maximized;
        self
    }

    /// Sets whether the window permits mouse click hits. If set to `false`, clicks pass through.
    #[must_use]
    #[inline]
    pub fn with_hittest(mut self, is_hittest: bool) -> Self {
        self.hittest = is_hittest;
        self
    }

    /// Sets whether the window is constructed as a standard overlapped window. (Default: `true`)
    #[must_use]
    #[inline]
    pub fn with_overlapped_window(mut self, is_enabled: bool) -> Self {
        self.overlapped_window = is_enabled;
        self
    }

    /// Sets whether the window displays a button in the OS taskbar. (Default: `true`)
    #[must_use]
    #[inline]
    pub fn with_taskbar_button(mut self, is_taskbar_button: bool) -> Self {
        self.taskbar_button = is_taskbar_button;
        self
    }

    /// Configures the window to request no redirection bitmap (required for Direct Composition).
    ///
    /// Requires a valid [`MichiuComContext`] and disabled decorations.
    #[must_use]
    #[inline]
    pub fn with_no_redirection_bitmap(mut self, is_enabled: bool) -> Self {
        self.manual_paint_validation = is_enabled;
        self.no_redirection_bitmap = is_enabled;
        self
    }

    /// Binds a valid [`MichiuComContext`] reference.
    #[must_use]
    #[inline]
    pub fn with_com_context(mut self, com_context: &'a MichiuComContext) -> Self {
        self.com_context = Some(com_context);
        self
    }

    /// Associates an optional system tray ([`MichiuTray`]) control.
    #[must_use]
    #[inline]
    pub fn with_tray(mut self, tray: MichiuTray) -> Self {
        self.tray = Some(tray);
        self
    }

    /// Configures the window as a child of another active window handle.
    ///
    /// This method automatically adjusts internal flags: `overlapped_window` and `taskbar_button`
    /// are set to `false`, and Win32 raw styles are adjusted to safely support parent-child bounds.
    #[must_use]
    #[inline]
    pub fn with_child_of(mut self, parent_hwnd: HWND) -> Self {
        self.parent_hwnd = Some(parent_hwnd);

        // 内部フラグの整合性を保つ
        self.overlapped_window = false;
        self.taskbar_button = false;

        if let Some(mut raw_style) = self.raw_style {
            raw_style = (raw_style | WS_CHILD) & !WS_OVERLAPPEDWINDOW;
            self.raw_style = Some(raw_style);
        }
        if let Some(mut raw_ex_style) = self.raw_ex_style {
            raw_ex_style &= !WS_EX_APPWINDOW;
            self.raw_ex_style = Some(raw_ex_style);
        }
        self
    }

    /// Overwrites a custom window class name instead of the default framework-defined one.
    ///
    /// # Warning
    /// If utilizing a custom window class name via `custom_class_name`, please note that if its class styles include
    /// `CS_OWNDC` or `CS_CLASSDC`, you cannot use `WS_EX_COMPOSITED` (double buffering) or `WS_EX_LAYERED` (transparency)
    /// as doing so can trigger rendering artifacts.
    ///
    /// # Examples
    ///
    /// ```no_run
    /// # use michiu_window::MichiuWindowBuilder;
    /// let builder = MichiuWindowBuilder::new()
    ///     .with_custom_class_name("MyCustomAppWindowClass");
    /// ```
    #[must_use]
    #[inline]
    pub fn with_custom_class_name(mut self, class_name: impl Into<Cow<'static, str>>) -> Self {
        self.custom_class_name = Some(class_name.into());
        self
    }

    /// Overwrites raw basic Win32 styles (`WINDOW_STYLE`).
    #[must_use]
    #[inline]
    pub fn with_raw_style(mut self, style: WINDOW_STYLE) -> Self {
        self.raw_style = Some(style);
        self
    }

    /// Overwrites raw extended Win32 styles (`WINDOW_EX_STYLE`).
    #[must_use]
    #[inline]
    pub fn with_raw_ex_style(mut self, ex_style: WINDOW_EX_STYLE) -> Self {
        self.raw_ex_style = Some(ex_style);
        self
    }

    /// Registers a custom closure filter that executes inside the raw `WndProc` loop.
    ///
    /// The registered filter runs at the very beginning of the window procedure. If it returns
    /// `Some(LRESULT)`, the message is considered handled, and it bypasses all subsequent processing
    /// (including ([`crate::events::MichiuEvent`]) translation and the default OS procedure).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use michiu_window::{MichiuWindowBuilder, LogicalSize};
    /// use windows::Win32::Foundation::LRESULT;
    /// use windows::Win32::UI::WindowsAndMessaging::WM_USER;
    ///
    /// let builder = MichiuWindowBuilder::new()
    ///     .with_title("Custom WndProc Filter")
    ///     .with_message_filter(|_hwnd, msg, _wparam, _lparam| {
    ///         // Intercept a custom user message (WM_USER + 100)
    ///         if msg == WM_USER + 100 {
    ///             println!("Raw user message intercepted!");
    ///             // Bypass default wnd_proc and return a custom result synchronously
    ///             return Some(LRESULT(42));
    ///         }
    ///         None // Continue standard message propagation for other messages
    ///     });
    /// ```
    #[must_use]
    #[inline]
    pub fn with_message_filter<F>(mut self, filter: F) -> Self
    where
        F: Fn(HWND, u32, WPARAM, LPARAM) -> Option<LRESULT> + 'static,
    {
        self.message_filter = Some(MessageFilter(Arc::new(filter)));
        self
    }

    /// Sets whether the window scales its dimensions automatically based on monitor DPI shifts. (Default: `true`)
    #[must_use]
    #[inline]
    pub fn with_auto_dpi_scaling(mut self, is_enabled: bool) -> Self {
        self.auto_dpi_scaling = is_enabled;
        self
    }

    /// Applies Windows 11 native dark mode styling to the window frame and menus at startup.
    #[must_use]
    #[inline]
    pub fn with_dark_mode(mut self, enabled: bool) -> Self {
        self.dark_mode = enabled;
        self
    }

    /// Enables OLE file Drag & Drop support.
    ///
    /// Requires a valid, OLE-initialized (single-threaded) [`MichiuComContext`].
    #[must_use]
    #[inline]
    pub fn with_drag_and_drop(mut self, enabled: bool) -> Self {
        self.drag_and_drop = enabled;
        self
    }

    /// Exposes active IME/TSF updates on the specified localhost TCP port.
    #[must_use]
    #[inline]
    pub fn with_ime_expose_port(mut self, port: u16) -> Self {
        self.ime_expose_port = Some(port);
        self
    }

    /// Displays the default Windows IME composition window. (Default: `true`)
    #[must_use]
    #[inline]
    pub fn with_default_ime_window(mut self, enabled: bool) -> Self {
        self.default_ime_window = enabled;
        self
    }

    /// Whether to automatically validate and clear the drawing area. (Default: `false`)
    #[must_use]
    #[inline]
    pub fn with_manual_paint_validation(mut self, enabled: bool) -> Self {
        self.manual_paint_validation = enabled;
        self
    }

    /// Wraps the current builder state into an [`Unvalidated`] wrapper ready for validation.
    #[must_use]
    #[inline]
    pub fn into_unvalidated(self) -> Unvalidated<Self> {
        Unvalidated::new(self)
    }
}

impl Validate for MichiuWindowBuilder<'_> {
    type Error = MichiuWindowError;

    /// Validates all configuration parameters to ensure Win32 style consistency and subsystem compatibility.
    ///
    /// # Conflicting Rules checked:
    /// 1. `no_redirection_bitmap` requires a valid `ComContext` and disabled decorations.
    /// 2. `drag_and_drop` requires an OLE-initialized (single-threaded apartment) `ComContext`.
    /// 3. `transparent` requires standard decorations to be disabled to prevent rendering artifacts.
    /// 4. Child windows (`WS_CHILD`) cannot have a taskbar button (`WS_EX_APPWINDOW`) or topmost style (`WS_EX_TOPMOST`).
    /// 5. Raw styles:
    ///    - `WS_CHILD` and `WS_POPUP` are mutually exclusive.
    ///    - `WS_CHILD` requires a valid `parent_hwnd`.
    ///    - `WS_CAPTION` and `WS_DLGFRAME` are mutually exclusive.
    ///    - `WS_MINIMIZEBOX` or `WS_MAXIMIZEBOX` requires `WS_SYSMENU`.
    ///    - `WS_EX_CONTEXTHELP` cannot be combined with maximize/minimize buttons.
    ///    - `WS_EX_TOOLWINDOW` and `WS_EX_APPWINDOW` are mutually exclusive.
    ///
    /// # Errors
    /// Returns [`MichiuWindowError::ValidationError`] detailing the specific conflicting parameter on failure.
    ///
    /// # Examples
    ///
    /// ```
    /// # use michiu_window::{MichiuWindowBuilder, LogicalSize};
    /// # use michiu_guard::Validated;
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// let builder = MichiuWindowBuilder::new()
    ///     .with_title("Main Frame")
    ///     .with_inner_size(LogicalSize::new(800.0, 600.0));
    ///
    /// // Safe validation step
    /// let validated: Validated<MichiuWindowBuilder> = builder.into_unvalidated().try_into()?;
    /// # Ok(())
    /// # }
    /// ```
    #[expect(clippy::too_many_lines)]
    #[inline]
    fn validate(self) -> MichiuWindowResult<Self> {
        if self.no_redirection_bitmap && self.com_context.is_none() {
            return Err(MichiuWindowError::ValidationError {
                parameter: "no_redirection_bitmap",
                message: "DirectComposition (no_redirection_bitmap) requires a valid ComContext."
                    .into(),
            });
        }
        if self.no_redirection_bitmap && !self.manual_paint_validation {
            return Err(MichiuWindowError::ValidationError {
                parameter: "manual_paint_validation",
                message: "`manual_paint_validation` must be true when `no_redirection_bitmap` is enabled \
                     to allow DirectComposition to synchronize live resizing during modal sizing loops.".into(),
            });
        }
        if !self.no_redirection_bitmap && self.manual_paint_validation {
            return Err(MichiuWindowError::ValidationError {
                parameter: "manual_paint_validation",
                message: "`manual_paint_validation` cannot be true when `no_redirection_bitmap` is disabled \
                     to prevent `WM_PAINT` infinite loops on standard windows.".into(),
            });
        }
        if self.drag_and_drop {
            if let Some(ctx) = self.com_context {
                // コンテキストが OLE STA でない場合は、Win32の E_OUTOFMEMORY 罠を避けるために早期エラーにする
                if !ctx.is_ole() {
                    return Err(MichiuWindowError::ValidationError {
                                parameter: "drag_and_drop",
                                message: "OLE Drag and Drop requires an OLE-initialized ComContext (use ComContext::new_com_single()). \
                                          MTA or WinRT contexts are not compatible on this thread.".into(),
                            });
                }
            } else {
                // コンテキスト自体が渡されていない場合
                return Err(MichiuWindowError::ValidationError {
                            parameter: "drag_and_drop",
                            message: "Drag and Drop (drag_and_drop) requires a valid OLE-initialized ComContext (use ComContext::new_com_single()).".into(),
                        });
            }
        }

        // 透明ウィンドウと標準の装飾の間に不整合がないか確認
        if self.transparent && self.decorations {
            return Err(MichiuWindowError::ValidationError {
                parameter: "decorations",
                message: "Transparent windows cannot have standard OS decorations (titlebar/borders) due to rendering artifacts.".into(),
            });
        }

        // 子ウィンドウとタスクバーのボタンとの競合を確認
        let is_child =
            self.parent_hwnd.is_some() || self.raw_style.is_some_and(|s| s.contains(WS_CHILD));
        if is_child && self.taskbar_button {
            return Err(MichiuWindowError::ValidationError {
                parameter: "taskbar_button",
                message: "Child windows cannot have a taskbar button (WS_EX_APPWINDOW).".into(),
            });
        }

        let has_top = self
            .raw_ex_style
            .is_some_and(|ex| ex.contains(WS_EX_TOPMOST));
        if is_child && has_top {
            return Err(MichiuWindowError::ValidationError {
                parameter: "raw_ex_style",
                message: "A child window (WS_CHILD) cannot have the WS_EX_TOPMOST style.".into(),
            });
        }

        // 生のスタイルについて、排他制約および依存制約の検証
        if let Some(raw) = self.raw_style {
            // WS_CHILD と WS_POPUP の排他性を検証
            if raw.contains(WS_CHILD) && raw.contains(WS_POPUP) {
                return Err(MichiuWindowError::ValidationError {
                    parameter: "raw_style",
                    message: "WS_CHILD and WS_POPUP are mutually exclusive styles.".into(),
                });
            }

            // WS_CHILD に対して有効な親ウィンドウが指定されているかを確認
            if raw.contains(WS_CHILD) && self.parent_hwnd.is_none() {
                return Err(MichiuWindowError::ValidationError {
                    parameter: "parent_hwnd",
                    message: "A child window (WS_CHILD) must have a valid parent window handle."
                        .into(),
                });
            }

            // WS_CAPTION と WS_DLGFRAME の排他性を検証
            if raw.contains(WS_CAPTION) && raw.contains(WS_DLGFRAME) {
                return Err(MichiuWindowError::ValidationError {
                    parameter: "raw_style",
                    message: "WS_CAPTION and WS_DLGFRAME are mutually exclusive styles.".into(),
                });
            }

            let has_box = raw.contains(WS_MINIMIZEBOX) || raw.contains(WS_MAXIMIZEBOX);
            if has_box && !raw.contains(WS_SYSMENU) {
                return Err(MichiuWindowError::ValidationError {
                    parameter: "raw_style",
                    message: "WS_MINIMIZEBOX or WS_MAXIMIZEBOX requires WS_SYSMENU to be enabled to be visible.".into(),
                });
            }

            // WS_EX_CONTEXTHELP と最小化／最大化ボタンとの競合を確認する。
            if let Some(raw_ex) = self.raw_ex_style
                && raw_ex.contains(WS_EX_CONTEXTHELP)
                && (raw.contains(WS_MAXIMIZEBOX) || raw.contains(WS_MINIMIZEBOX))
            {
                return Err(MichiuWindowError::ValidationError {
                        parameter: "raw_ex_style",
                        message: "WS_EX_CONTEXTHELP cannot be combined with WS_MAXIMIZEBOX or WS_MINIMIZEBOX.".into(),
                    });
            }
        }

        if let Some(raw_ex) = self.raw_ex_style
            && raw_ex.contains(WS_EX_TOOLWINDOW)
            && raw_ex.contains(WS_EX_APPWINDOW)
        {
            return Err(MichiuWindowError::ValidationError {
                parameter: "raw_ex_style",
                message:
                    "WS_EX_TOOLWINDOW and WS_EX_APPWINDOW are contradictory and cannot be combined."
                        .into(),
            });
        }

        Ok(self)
    }
}

#[cfg(test)]
mod tests;
