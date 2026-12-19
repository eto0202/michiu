use crate::{
    CapacityConfig, Context, Entity, MichiuUiError, SysTextEngine, define_sparse_secondary,
};
use cosmic_text::Buffer;
use michiu_view::{ViewCol, ViewStore, view_cols};
use slotmap::SparseSecondaryMap;
use std::{cell::RefCell, rc::Rc, sync::mpsc::Receiver};

mod system;

pub(crate) type TaskSenderType =
    std::sync::mpsc::Sender<Box<dyn FnOnce(&mut Context) + Send + 'static>>;
/// メインスレッド（UIスレッド）に対して、スレッドセーフに任意のタスクを送信する送信端。
#[derive(Clone, ViewCol)]
pub struct SysTaskSender {
    pub(crate) inner: TaskSenderType,
    // コアから Win32 を隠蔽するためのウェイクアップコールバック
    pub(crate) waker: Option<std::sync::Arc<dyn Fn() + Send + Sync + 'static>>,
}
impl std::fmt::Debug for SysTaskSender {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SysTaskSender")
            .field("inner", &self.inner)
            .field("waker", &self.waker.as_ref().map(|_| "<closure>"))
            .finish()
    }
}

impl SysTaskSender {
    /// Sends a closure—a piece of code to be executed on the main thread—from a worker thread or similar.
    /// Since the library automatically wraps it in a `Box`, the caller does not need to call `Box::new`.
    ///
    /// # Errors
    ///
    /// Returns [`MichiuUiError::SendError`] If the receiver has already terminated or dropped the connection.
    pub fn send<F>(&self, f: F) -> Result<(), MichiuUiError>
    where
        F: FnOnce(&mut Context) + Send + 'static,
    {
        // 内部で Box::new に包んで送信
        self.inner
            .send(Box::new(f))
            .map_err(|_| MichiuUiError::SendError)?;

        // タスク送信に成功したら即座にメインスレッドをウェイクアップさせる
        if let Some(ref waker) = self.waker {
            waker();
        }
        Ok(())
    }
}

define_sparse_secondary!(pub struct TextBufferSparseInner(Rc<Buffer>));

pub(crate) type TaskRecv = Box<dyn FnOnce(&mut Context) + Send + 'static>;

view_cols! {
    #[derive(Debug, Clone, Default)]
    pub SysTextBufferSparse(pub RefCell<TextBufferSparseInner>);

    #[derive(Debug)]
    pub SysTaskReceiver(pub Receiver<TaskRecv>);
}

#[derive(ViewStore)]
pub struct SystemStore {
    pub(crate) sys_text_engine: SysTextEngine,
    pub(crate) sys_text_buffers: SysTextBufferSparse,
    pub(crate) sys_task_sender: SysTaskSender,
    pub(crate) sys_task_receiver: SysTaskReceiver,
}

impl Default for SystemStore {
    fn default() -> Self {
        let (tx, rx) = std::sync::mpsc::channel();
        Self::new(
            SysTaskSender {
                inner: tx,
                waker: None,
            },
            rx.into(),
        )
    }
}

impl SystemStore {
    #[inline]
    #[must_use]
    pub(crate) fn new(sys_task_sender: SysTaskSender, sys_task_receiver: SysTaskReceiver) -> Self {
        Self {
            sys_text_engine: SysTextEngine::new(),
            sys_text_buffers: RefCell::new(TextBufferSparseInner(SparseSecondaryMap::new())).into(),
            sys_task_sender,
            sys_task_receiver,
        }
    }

    #[inline]
    #[must_use]
    pub(crate) fn with_capacity(
        sys_task_sender: SysTaskSender,
        sys_task_receiver: SysTaskReceiver,
        c: &CapacityConfig,
    ) -> Self {
        Self {
            sys_text_engine: SysTextEngine::new(),
            sys_text_buffers: RefCell::new(TextBufferSparseInner(
                SparseSecondaryMap::with_capacity(c.sys_text_buffers),
            ))
            .into(),
            sys_task_sender,
            sys_task_receiver,
        }
    }

    #[inline]
    pub(crate) fn clear(&mut self) {
        self.sys_text_buffers.borrow_mut().clear();
        while self.sys_task_receiver.try_recv().is_ok() {}
    }

    #[inline]
    pub(crate) fn despawn(&mut self, id: Entity) {
        self.sys_text_buffers.borrow_mut().remove(id);
    }

    #[inline]
    pub fn task_receiver(&self) -> &Receiver<TaskRecv> {
        &self.sys_task_receiver.0
    }
    #[inline]
    pub fn task_sender(&self) -> &SysTaskSender {
        &self.sys_task_sender
    }
    #[inline]
    pub fn text_buffers(&self) -> &RefCell<TextBufferSparseInner> {
        &self.sys_text_buffers
    }
    #[inline]
    pub fn text_engine(&self) -> &SysTextEngine {
        &self.sys_text_engine
    }

    #[inline]
    pub fn task_receiver_mut(&mut self) -> &mut Receiver<TaskRecv> {
        &mut self.sys_task_receiver
    }
    #[inline]
    pub fn task_sender_mut(&mut self) -> &mut SysTaskSender {
        &mut self.sys_task_sender
    }
    #[inline]
    pub fn text_buffers_mut(&mut self) -> &mut RefCell<TextBufferSparseInner> {
        &mut self.sys_text_buffers
    }
    #[inline]
    pub fn text_engine_mut(&mut self) -> &mut SysTextEngine {
        &mut self.sys_text_engine
    }
}

#[cfg(test)]
mod tests;
