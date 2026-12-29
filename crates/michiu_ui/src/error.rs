use crate::{EffectId, Entity, SignalId};
use std::{path::PathBuf, sync::Arc};
use thiserror::Error;

pub type MichiuUiResult<T> = std::result::Result<T, MichiuUiError>;

#[derive(Error, Debug, Clone)]
pub enum MichiuUiError {
    #[error(
        "Entity {e:?} not found.\n\
            Possible causes:\n\
            - The entity was already despawned/destroyed (dangling ID).\n\
            - An uninitialized or dummy Entity was used."
    )]
    EntityNotFound { e: Entity },

    #[error(
        "Roor entity not found.\n\
            Possible causes:\n\
            - The entity was already despawned/destroyed (dangling ID)."
    )]
    RootEntityNotFound,

    #[error(
        "Signal {id:?} not found.\n\
            Possible causes:\n\
            - The signal was already despawned/destroyed (dangling ID).\n\
            - An uninitialized or dummy SignalId was used."
    )]
    SignalNotFound { id: SignalId },

    #[error(
        "Effect {id:?} not found.\n\
            Possible causes:\n\
            - The effect was already despawned/destroyed (dangling ID).\n\
            - An uninitialized or dummy EffectId was used."
    )]
    EffectNotFound { id: EffectId },

    #[error(
        "Tag {type_name:?} not found.\n\
            Possible causes:\n\
            - The tag is not set, or the name is incorrect.\n\
            - The TypeId/Entity was already despawned/destroyed (dangling ID)."
    )]
    TagNotFound { type_name: &'static str },

    #[error(
        "Component '{component}' not found for Entity {e:?}.\n\
            Possible causes:\n\
            - The component was not registered during spawn.\n
            - The component was removed/detached from the entity.\n\
            - The entity does not possess this property."
    )]
    ComponentNotFound { e: Entity, component: &'static str },

    #[error(
        "Signal {0:?} not found.\n\
            Possible causes: It has already been disposed or never registered."
    )]
    SignalDisposed(SignalId),

    #[error(
        "Effect {0:?} not found.\n\
            Possible causes: It has already been disposed or never registered."
    )]
    EffectDisposed(EffectId),

    #[error(
        "No active UI entity found in the current thread.\n\
            Possible causes:\n\
            - Called a function that requires an entity context outside of entity build/update lifecycle."
    )]
    NoActiveEntity,

    #[error(
        "No active effect found in the current thread.\n\
            Possible causes:\n\
            - Attempted to track reactive dependencies outside of an effect evaluation scope."
    )]
    NoActiveEffect,

    #[error(
        "'{caller}' must be called inside a dynamic reactive context or an active event handler context."
    )]
    ScopeViolation { caller: &'static str },

    #[error("'{caller}' Not supported dynamic nested entities inside")]
    UnsupportedDynamicNesting { caller: &'static str },

    #[error("Downcast failed: Expected type `{expected}`, but the actual type did not match.")]
    DowncastFailed { expected: &'static str },

    #[error(
        "Cyclic dependency / Infinite loop detected.\n\
         Effect {effect_id:?} recursively triggered itself.
         To prevent stack overflow, this recursive run has been skipped."
    )]
    RecursiveEffectDetected { effect_id: EffectId },

    #[error("Windows API Error: {source}")]
    WindowsApiError {
        #[source]
        #[from]
        source: windows_core::Error,
    },

    #[error("Taffy Error: {source}")]
    TaffyError {
        #[source]
        #[from]
        source: taffy::TaffyError,
    },

    #[error("Failed to lock the OS's global memory. (GlobalLock returned null)")]
    GlobalLockFailed,

    #[error("The image data is invalid or insufficient in size. (PNG header size < 128)")]
    InvalidImageData,

    #[error("Internal error: Callback was executed multiple times.")]
    DuplicateCallback,

    #[error(
        "Failed to place glyphs in the texture atlas.\n\
         Either the character size exceeds the maximum limit, or the atlas is too small.\n\
         Requested glyph: {width}x{height}\n\
         Current atlas max capacity: {atlas_w}x{atlas_h}
         "
    )]
    GlyphAllocationFailed {
        width: u32,
        height: u32,
        atlas_w: u32,
        atlas_h: u32,
    },

    #[error("Failed to create custom cursor: {0}")]
    CursorCreationFailed(String),

    #[error("failed to resolve path '{path}': {source}")]
    CanonicalizeFailed {
        path: PathBuf,
        #[source]
        source: Arc<std::io::Error>,
    },

    #[error("failed to read file '{path}': {source}")]
    ReadStringFailed {
        path: PathBuf,
        #[source]
        source: Arc<std::io::Error>,
    },

    #[error("target path '{path}' does not have a parent directory")]
    NoParentDirectory { path: PathBuf },

    #[error("failed to initialize file watcher: {source}")]
    WatcherInitFailed {
        #[source]
        source: Arc<notify::Error>,
    },

    #[error("failed to watch path '{path}': {source}")]
    WatchTargetFailed {
        path: PathBuf,
        #[source]
        source: Arc<notify::Error>,
    },

    #[error("failed to load file: {source}")]
    LoadFontFileFailed {
        #[source]
        source: Arc<std::io::Error>,
    },

    #[error("The size of the subtree exceeds the u32 limit: {source}")]
    ExceedsSubtreeLimit {
        #[source]
        source: std::num::TryFromIntError,
    },

    #[error("failed to send task: the main thread has been terminated (receiver disconnected)")]
    SendError,
}
