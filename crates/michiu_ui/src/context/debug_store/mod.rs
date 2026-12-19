#[cfg(feature = "trace-entity")]
use crate::{ActiveAnimation, ActiveTransition, BasicLayout, ModInner, VisualProperty};
#[allow(unused)]
use crate::{
    ActiveDragState, Backdrop, BatchType, CapacityConfig, ComponentMask, ContExternalMaskSparse,
    ContExternalTextureSparse, ContExternalVisualSparse, ContInputSparse, ContTextSpansSparse,
    ContTextSparse, Context, DndDragSparse, DndDropSparse, EditSelectedRectsSparse,
    EditSelectionStartIdxSparse, EditTextSelectionsSparse, EffectId, ElementState, Entity,
    EventInteractionStates, EventPendingActionsVec, LayoutBaseBasicSecondary,
    LayoutBaseFlexSecondary, LayoutBasicSecondary, LayoutDirtyEntitiesVec, LayoutFlexSecondary,
    LayoutPoint, LayoutRect, LayoutResolvedBasicSecondary, LayoutResolvedFlexSecondary, LayoutSize,
    LayoutTaffyNodesSecondary, MichiuString, Modifiers, MouseButton, OutClipRectsSecondary,
    OutPrevClipRectsSecondary, OutPrevRectsSecondary, OutRectsSecondary, QuadInstance,
    ReactEffectToEntitySecondary, ReactEntityEffectsSecondary, ReactPendingEffectsVec,
    ReactProvidersSparse, ReactSubscribersSecondary, RenderActiveAnimationsSparse,
    RenderActiveExternalVisualHash, RenderActiveTransitionsSparse, RenderBaseVisualSecondary,
    RenderData, RenderDirtyEntitiesVec, RenderInteractionSecondary, RenderVisualSecondary,
    ResizeActiveHover, ResizingState, ScrollOffsetsSecondary, ScrollSizesSecondary,
    ScrollbarStylesSparse, SignalId, TextCacheKey, TextCacheValue, TextureAtlas,
    TopoActiveEntitiesVec, TopoChildrenSecondary, TopoDespawnedQueueVec,
    TopoEffectiveZindicesSecondary, TopoEntitiesSlot, TopoFlatDfsSequence, TopoMasksSecondary,
    TopoParentsSecondary, TopoSessionRootsVec, TopoSessionSpawnedVec, TopoSortCacheVec,
    TopoSortedEntitiesVec, TopoTagRegistry, VirtualKey,
};
use crate::{MichiuUiError, MichiuUiResult, TopoIsStructureDirty, WindowIsResized};
use cosmic_text::Buffer;
use derive_more::IntoIterator;
use michiu_view::{ViewRef, ViewStore, view_cols};
use rustc_hash::FxHashMap;
use slotmap::{SecondaryMap, SparseSecondaryMap};
use std::{
    borrow::Cow,
    fmt::Debug,
    panic::Location,
    path::PathBuf,
    sync::{
        Arc,
        mpsc::{Receiver, SyncSender},
    },
    time::{Duration, Instant},
};
#[cfg(feature = "trace-error")]
use std::{cell::RefCell, ops::Deref};

// ================================================================
// ================================================================

view_cols! {
    #[cfg(feature = "trace-error")]
    #[derive(Clone, Default, IntoIterator)]
    #[into_iterator(owned, ref, ref_mut)]
    pub InspecterSecondary(pub SecondaryMap<Entity, MichiuTraceRecord>);

    #[cfg(feature = "trace-error")]
    #[derive(Clone, Default, IntoIterator)]
    #[into_iterator(owned, ref, ref_mut)]
    pub MichiuTraceVec(pub Vec<MichiuTraceRecord>);

    #[derive(Debug, Clone, Copy)]
    pub DebugBootTime(pub Instant);

    #[derive(Debug, Clone, Copy)]
    pub DebugFrame(pub u64);

    #[derive(Debug, Clone, Copy)]
    pub DebugRoot(pub Option<Entity>);

    #[derive(Debug, Clone)]
    pub DebugSender(pub Option<InspectorSender>);

    #[derive(Clone)]
    pub DebugTraceQueue(pub RefCell<MichiuTraceVec>);
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-error")]
#[derive(ViewStore)]
pub struct DebugStore {
    // Context が起動した時間を0秒とする
    pub(crate) boot_time: DebugBootTime,
    pub(crate) frame: DebugFrame,
    // グローバルなエラー用にルート要素のIDを持っておく。
    pub(crate) dbg_root: DebugRoot,
    pub(crate) dbg_tx: DebugSender,
    // メインスレッドでループ中に溜めておく一時キュー
    pub(crate) dbg_trace_queue: DebugTraceQueue,
}

#[cfg(not(feature = "trace-error"))]
pub(crate) struct DebugStore {
    pub(crate) dbg_root: Option<Entity>,
}
#[cfg(not(feature = "trace-error"))]
impl DebugStore {
    pub(crate) fn new() -> Self {
        Self { dbg_root: None }
    }
}

#[cfg(feature = "trace-error")]
impl Default for DebugStore {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "trace-error")]
impl DebugStore {
    #[inline]
    #[must_use]
    pub(crate) fn new() -> Self {
        Self {
            boot_time: Instant::now().into(),
            frame: 0.into(),
            dbg_root: None.into(),
            dbg_tx: None.into(),
            dbg_trace_queue: RefCell::new(MichiuTraceVec(Vec::new())).into(),
        }
    }

    #[allow(unused)]
    #[inline]
    #[must_use]
    pub(crate) fn with_inspector(inspector: &MichiuInspector) -> Self {
        Self {
            boot_time: Instant::now().into(),
            frame: 0.into(),
            dbg_root: None.into(),
            dbg_tx: Some(inspector.sender()).into(),
            dbg_trace_queue: RefCell::new(MichiuTraceVec(Vec::new())).into(),
        }
    }

    #[inline]
    pub(crate) fn set_inspector(debug: &mut DebugStore, inspector: &MichiuInspector) {
        debug.dbg_tx.0 = Some(inspector.sender());
    }

    /// 起動時からの経過時間を取得
    #[inline]
    pub(crate) fn since_boot(&self) -> TimeStamp {
        TimeStamp::SinceBoot(self.boot_time.elapsed())
    }

    #[inline]
    pub(crate) fn take_trace_queue(&self) -> Option<MichiuTraceVec> {
        let mut queue = self.dbg_trace_queue.borrow_mut();
        if queue.is_empty() {
            return None;
        }

        // 直前の容量を取得
        // スパイク対策。実際の使用量に合わせつつ、512〜8192の範囲に収める
        let next_capacity = queue.len().clamp(512, 8192).next_power_of_two();
        Some(std::mem::replace(
            &mut *queue,
            MichiuTraceVec(Vec::with_capacity(next_capacity)),
        ))
    }

    #[inline]
    #[must_use]
    pub fn boot_time(&self) -> Instant {
        self.boot_time.0
    }
    #[inline]
    #[must_use]
    pub fn dbg_root(&self) -> Option<Entity> {
        self.dbg_root.0
    }
    #[inline]
    #[must_use]
    pub fn trace_queue(&self) -> impl Deref<Target = MichiuTraceVec> + '_ {
        self.dbg_trace_queue.borrow()
    }
    #[inline]
    #[must_use]
    pub fn tx(&self) -> Option<&InspectorSender> {
        self.dbg_tx.as_ref()
    }
    #[inline]
    #[must_use]
    pub fn frame(&self) -> u64 {
        self.frame.0
    }

    #[inline]
    pub fn boot_time_mut(&mut self) -> &mut Instant {
        &mut self.boot_time
    }
    #[inline]
    pub fn dbg_root_mut(&mut self) -> &mut Option<Entity> {
        &mut self.dbg_root
    }
    #[inline]
    pub fn trace_queue_mut(&mut self) -> &mut MichiuTraceVec {
        self.dbg_trace_queue.get_mut()
    }
    #[inline]
    pub fn tx_mut(&mut self) -> &mut Option<InspectorSender> {
        &mut self.dbg_tx
    }
    #[inline]
    pub fn frame_mut(&mut self) -> &mut u64 {
        &mut self.frame
    }
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-error")]
#[derive(Debug, Clone)]
pub struct InspectorSender {
    // 1フレーム分のバッチを丸ごと送るチャネル
    pub tx: SyncSender<MichiuTraceVec>,
}

#[cfg(feature = "trace-error")]
impl InspectorSender {
    #[inline]
    pub(crate) fn send_batch(&self, batch: MichiuTraceVec) {
        // バッファが一杯ならメインを待たせずに捨てる
        // TODO: 溢れた場合は警告ログを挟む
        let _ = self.tx.try_send(batch);
    }
}

// ================================================================
// ================================================================

// 購読者に届くデータ型（1フレーム分のバッチ）
#[cfg(feature = "trace-error")]
pub type TraceBatch = Arc<MichiuTraceVec>;

// サブスクライバのハンドル
#[cfg(feature = "trace-error")]
pub struct TraceSubscription {
    rx: Receiver<TraceBatch>,
}

#[cfg(feature = "trace-error")]
impl TraceSubscription {
    /// Wait for the next batch (blocking)
    ///
    /// # Errors
    ///
    /// Returns [`std::sync::mpsc::RecvError`] if all senders have been dropped,
    /// indicating that no more batches will be received.
    pub fn recv(&self) -> std::result::Result<TraceBatch, std::sync::mpsc::RecvError> {
        self.rx.recv()
    }

    /// Attempt to retrieve the data in a non-blocking manner.
    ///
    /// # Errors
    ///
    /// - [`std::sync::mpsc::TryRecvError::Empty`]:
    ///   Returns if the channel is currently empty.
    /// - [`std::sync::mpsc::TryRecvError::Disconnected`]:
    ///   Returns if all senders have been dropped.
    pub fn try_recv(&self) -> std::result::Result<TraceBatch, std::sync::mpsc::TryRecvError> {
        self.rx.try_recv()
    }
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-error")]
#[derive(Clone)]
pub struct MichiuInspector {
    sender: InspectorSender,
    // ワーカースレッドが更新し、ユーザーが読み取るための共有ストレージ
    storage: Arc<parking_lot::RwLock<InspecterSecondary>>,
    // サブスクライバの送信口を束ねて管理
    subscribers: Arc<parking_lot::Mutex<Vec<SyncSender<TraceBatch>>>>,
}

#[cfg(feature = "trace-error")]
impl Default for MichiuInspector {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(feature = "trace-error")]
impl MichiuInspector {
    #[expect(unused)]
    #[inline]
    #[must_use]
    pub fn new() -> Self {
        use parking_lot::{Mutex, RwLock};

        let (tx, rx) = std::sync::mpsc::sync_channel(256);
        let storage = Arc::new(RwLock::new(InspecterSecondary(SecondaryMap::new())));
        let subscribers: Arc<Mutex<Vec<SyncSender<TraceBatch>>>> = Arc::new(Mutex::new(Vec::new()));

        let storage_clone = Arc::clone(&storage);
        let subs_clone = Arc::clone(&subscribers);

        // ワーカースレッド
        std::thread::spawn(move || {
            let mut local_storage = InspecterSecondary(SecondaryMap::new());

            while let Ok(batch) = rx.recv() {
                let shared_batch = Arc::new(batch);

                // 購読者全員へ一斉配信（詰まっている、切断されたものは破棄）
                let mut subs = subs_clone.lock();
                subs.retain(|sub_tx| {
                    // try_send で送れない場合は捨てるか、
                    // 接続が切れていればリストから除去する
                    match sub_tx.try_send(Arc::clone(&shared_batch)) {
                        Ok(()) | Err(std::sync::mpsc::TrySendError::Full(_)) => {
                            // サブスクライバ側が遅延して溢れた場合（接続は維持）
                            true
                        }
                        Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                            // サブスクライバがdropされたので登録解除
                            false
                        }
                    }
                });

                let mut storage = storage_clone.write();
                for trace in shared_batch.iter() {
                    if let Some(e) = trace.e {
                        // trace 自体も clone せず Arc<MichiuTraceRecord> にする？
                        storage.insert(e, trace.clone());
                    }
                }
            }
        });

        Self {
            sender: InspectorSender { tx },
            storage,
            subscribers,
        }
    }

    /// Start a new event subscription.
    ///
    /// If `buffer_size` is None, the default is 128.
    #[track_caller]
    #[inline]
    #[must_use]
    pub fn subscribe(&self, buffer_size: Option<usize>) -> TraceSubscription {
        let bs = buffer_size.unwrap_or(128);
        let (tx, rx) = std::sync::mpsc::sync_channel(bs);
        self.subscribers.lock().push(tx);
        TraceSubscription { rx }
    }

    #[inline]
    #[must_use]
    pub(crate) fn sender(&self) -> InspectorSender {
        self.sender.clone()
    }

    /// Get the latest snapshot
    #[track_caller]
    #[inline]
    #[must_use]
    pub fn get(&self, e: Entity) -> Option<MichiuTraceRecord> {
        self.storage.read().get(e).cloned()
    }
}

// ================================================================
// ================================================================

impl Context {
    #[cfg(feature = "trace-error")]
    #[inline]
    pub fn set_inspector(&mut self, inspector: &MichiuInspector) {
        DebugStore::set_inspector(&mut self.debug, inspector);
    }
}

// ================================================================
// ================================================================

#[derive(Clone)]
pub enum MichiuTrace {
    None,

    /// Record the app's initialization point
    #[cfg(feature = "trace-lifecycle")]
    Init {
        capacity: Option<Arc<CapacityConfig>>,
        add: Option<&'static str>,
    },

    /// Creating a root entity and recording a raw pointer to `Context`
    #[cfg(feature = "trace-lifecycle")]
    BuildEntity {
        old: Option<usize>,
        current: usize,
        root: Entity,
        add: Option<&'static str>,
    },

    /// Record the bound `Context` in the thread-local storage
    #[cfg(feature = "trace-lifecycle")]
    Context {
        current: Option<usize>,
        state: ContextState,
        add: Option<&'static str>,
    },

    /// Record Entity Spawns
    #[cfg(feature = "trace-entity")]
    EntitySpawn {
        parent: Option<Entity>,
        node_id: taffy::NodeId,
        add: Option<&'static str>,
    },

    /// Record entity modifier resolution
    #[cfg(feature = "trace-entity")]
    EntityModifier {
        stage: ModifierStage,
        mask: ComponentMask,
        style: Option<Arc<ModInner>>,
        resolved_visual: Option<Arc<VisualProperty>>,
        resolved_layout: Option<Arc<BasicLayout>>,
        add: Option<&'static str>,
    },

    /// Record hit tests
    #[cfg(feature = "trace-lifecycle")]
    HitTest {
        found: Option<Entity>,
        hit_x: f32,
        hit_y: f32,
        add: Option<&'static str>,
    },

    /// Recording Entity Reactivity
    #[cfg(feature = "trace-entity")]
    EntityReactive {
        signal: Option<SignalId>,
        effect: Option<EffectId>,
        kinds: ReactiveKinds,
        add: Option<&'static str>,
    },

    /// Record the occurrence of entity events
    #[cfg(feature = "trace-lifecycle")]
    Event {
        kinds: Arc<TraceEventList>,
        add: Option<&'static str>,
    },

    /// Track changes to an entities pseudo-classes
    #[cfg(feature = "trace-entity")]
    EntityStateUpdate {
        flag: ComponentMask,
        current_masks: ComponentMask,
        actived: bool,
        add: Option<&'static str>,
    },

    /// Record the animations associated with an entity
    #[cfg(feature = "trace-entity")]
    EntityAnimation {
        kinds: FrameKinds,
        animation: Option<Arc<[ActiveAnimation]>>,
        transition: Option<Arc<[ActiveTransition]>>,
        add: Option<&'static str>,
    },

    /// Record the moment a dirty flag is set on an entity
    #[cfg(feature = "trace-entity")]
    EntityDirtyQueue(Arc<DirtyQueueTrace>),

    /// Recording the Construction of a DFS-Ordered Array
    #[cfg(feature = "trace-lifecycle")]
    Dfs {
        after: Arc<[Entity]>,
        add: Option<&'static str>,
    },

    /// Recording the Layout Resolution Phase
    #[cfg(feature = "trace-lifecycle")]
    Layout {
        stage: LayoutStage,
        add: Option<&'static str>,
    },

    /// Updating the ExternalVisual Entity
    #[cfg(feature = "trace-entity")]
    EntityExternalVisual {
        add: Option<&'static str>,
    },

    /// Record the text layout calculations for an entity
    #[cfg(feature = "trace-entity")]
    EntityText {
        add: Option<&'static str>,
    },

    /// Record the occurrence of animations, transitions, and auto-scrolling
    #[cfg(feature = "trace-lifecycle")]
    Animation {
        kinds: FrameKinds,
        add: Option<&'static str>,
    },

    /// Logging the creation of a sorted array based on visibility and z-index
    #[cfg(feature = "trace-lifecycle")]
    Sorted {
        after: Arc<[Entity]>,
        add: Option<&'static str>,
    },

    /// Recording the collection of rendering data and the construction of `QuadInstance`
    #[cfg(feature = "trace-lifecycle")]
    PrepareRender {
        stage: RenderStage,
        data: Option<Arc<RendererViewTrace>>,
        add: Option<&'static str>,
    },

    /// Recording Wgpu's `write_buffer`
    #[cfg(feature = "trace-lifecycle")]
    WriteBuffer {
        staging: Arc<[QuadInstance]>,
        add: Option<&'static str>,
    },

    /// Record Wgpu's `present`
    #[cfg(feature = "trace-lifecycle")]
    Present {
        add: Option<&'static str>,
    },

    /// Record the `Commit` in Direct Composition
    #[cfg(feature = "trace-lifecycle")]
    Commit {
        add: Option<&'static str>,
    },

    /// Recording the total number of entities and the number of entities with the “dirty” flag
    #[cfg(feature = "trace-lifecycle")]
    ClearDirtyEntities {
        total_entities: usize,
        active_entities: usize,
        dirty_layouts: usize,
        dirty_renders: usize,
        add: Option<&'static str>,
    },

    /// Record the Entity of the despawned entity
    #[cfg(feature = "trace-entity")]
    EntityDespawn {
        add: Option<&'static str>,
    },

    /// Record fallbacks and cache misses
    #[cfg(feature = "trace-entity")]
    EntityInfo {
        detail: MichiuInfo,
        fallback: Option<Arc<dyn std::fmt::Debug + Send + Sync>>,
        add: Option<&'static str>,
    },

    /// Log all internal errors
    #[cfg(feature = "trace-error")]
    Error {
        detail: MichiuUiError,
        add: Option<&'static str>,
    },

    #[cfg(feature = "snapshot")]
    Snapshot,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum ContextState {
    Bind,
    Drop,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum StyleState {
    None,
    Static,
    Dynamic,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum ModifierStage {
    Build,
    ResolvedVisual,
    ResolvedLayout,
    TriggerAnimations,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct SpawnTrace {
    pub e: Entity,
    pub parent: Option<Entity>,
    pub node_id: taffy::NodeId,
    pub add: Option<&'static str>,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub struct DirtyQueueTrace {
    pub kinds: QueueDirtyKinds,
    pub dirty_entities: Option<Vec<Entity>>,
    pub sort: Option<bool>,
    pub structure: Option<bool>,
    pub add: Option<&'static str>,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum QueueDirtyKinds {
    None,
    Layout,
    Render,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum ReactiveKinds {
    None,
    /// Creating a Signal
    CreateSignal,
    /// Provides a signal context for the specified entity or the root entity
    Provide,
    /// Searching for Root Entity
    FindRoot,
    /// Traverse the tree backward toward the parent and resolve `ReadSignal`
    FindReadSignal,
    /// Traverse the tree backward toward the parent and resolve `WriteSignal`
    FindWriteSignal,
    /// Dependency Tracking
    Tracking,
    /// Reading Signals
    Getting,
    /// Rewriting Signals
    Writing,
    /// Evaluate the specified effect in the main thread's context
    ExecuteEffect,
    /// Resolving Running Effects via Thread-Local
    ResolveEffect,
    /// Link Effects by Category
    RegisterEffect,
    /// Register dynamic effects on entities and perform an initial evaluation
    CreateEffect,
    /// Complete the evaluation of all pending effects
    PendingEffect,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LayoutStage {
    None,
    /// Start Layout Calculations
    Start,
    /// Execute the queued initial evaluations
    FirstEffects,
    /// Early Return if No Calculations Are Needed
    EarlyReturn(DirtyReason),
    /// Reconstructing a DFS-Ordered Array
    RebuildDfs,
    /// Solutions for Each Style
    ResolveLayout,
    /// Synchronizing Changes to the Taffy Tree
    SyncTaffy,
    /// First Layout Calculation
    FirstMeasure,
    /// Text Layout Calculations
    TextMeasure,
    /// First Output Area
    FirstOutputRect,
    /// Scroll Size Calculation
    ScrollSize,
    /// Synchronizing Scroll Bar Styles
    SyncScrollBar,
    /// Second Layout Calculation
    FinalMeasure,
    /// Final Output Area
    FinalOutputRect,
    /// Synchronizing Input Content
    UpdateInputContents,
    /// Scroll Offset Synchronization
    SyncScrollOffsets,
    /// Clearing the Dirty Flag
    ClearDirty,
    /// Completion of Layout Calculations
    End,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DirtyReason {
    pub window_resized: bool,
    pub has_dirty_entities: bool,
    pub is_structure_dirty: bool,
    pub is_empty_output_rect: bool,
}
impl DirtyReason {
    #[inline]
    pub(crate) fn new(
        deps: ViewRef<(
            WindowIsResized,
            LayoutDirtyEntitiesVec,
            TopoIsStructureDirty,
            OutRectsSecondary,
        )>,
    ) -> Self {
        let (is_resized, dirty_entities, is_structure_dirty, rects) = deps.unpack();
        Self {
            window_resized: is_resized.0,
            has_dirty_entities: dirty_entities.is_empty(),
            is_structure_dirty: is_structure_dirty.0,
            is_empty_output_rect: !rects.is_empty(),
        }
    }
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RenderStage {
    None,
    /// Rendering Phase Begins
    Start,
    /// Calculating the Effective `z_index`, Visibility, and Sorting Entities Based on These Factors
    SortedEntities,
    /// Cache all characters contained in the specified entity in the atlas
    FirstGlyphsCache,
    /// If the Atlas is cleared, rebuild the Atlas and recache it.
    FullGlyphsCache,
    /// Packing
    CollectDate(InstanceKinds),
    /// Batch Flash
    FlushBatch(FlatBufferTrace),
    /// Add an Instance
    PushInstance,
    /// Clearing the Dirty Flag
    ClearDirty,
    End,
}

#[derive(Debug, Clone)]
pub struct RendererViewTrace {
    pub render_data: RenderData,
    pub mask_atlas: TextureAtlas,
    pub color_atlas: TextureAtlas,
    pub user_atlas: TextureAtlas,
    pub text_cache: FxHashMap<TextCacheKey, TextCacheValue>,
    pub user_mask_cache: FxHashMap<(u64, u32, u32), [f32; 4]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InstanceKinds {
    pub has_external_visual_ready: bool,
    pub has_external_texture: bool,
    pub has_external_mask: bool,
    pub has_normal_entity: bool,
    pub has_selection_highlight: bool,
    pub has_background: bool,
    pub has_text: bool,
    pub has_fallback_border: bool,
    pub has_caret: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatBufferTrace {
    pub instances_len: usize,
    pub last_flushed_offset: usize,
    pub scissor_rect: LayoutRect,
    pub batch_type: BatchType,
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-error")]
type MichiuDuration = Duration;

#[cfg(not(feature = "trace-error"))]
type MichiuDuration = [u8; 0];

// ================================================================
// ================================================================

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TimeStamp {
    None,
    /// Time Elapsed Since Initialization
    SinceBoot(MichiuDuration),
    /// Start Measurement
    Start(MichiuDuration),
    /// Current Stage (Time Elapsed Since the Previous Stage)
    Elapsed(MichiuDuration),
    /// Measurement Complete (Total Time)
    End(Duration),
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum TraceEventList {
    None,
    PointerMove {
        x: f32,
        y: f32,
    },
    PointerButton {
        button: MouseButton,
        state: ElementState,
        modifiers: Modifiers,
    },
    PointerDoubleClick {
        modifiers: Modifiers,
    },
    MouseWheel {
        x: f32,
        y: f32,
    },
    Keyboard {
        key: VirtualKey,
        state: ElementState,
        modifiers: Modifiers,
    },
    Character {
        char: char,
    },
    Ime {
        is_open: bool,
        conversion_mode: u32,
        sentence_mode: u32,
        keyboard_layout_id: u32,
        composition_text: Cow<'static, str>,
        result_text: Cow<'static, str>,
        caret_position: Option<LayoutPoint>,
        composition_cursor: usize,
        composition_attrs: Vec<u8>,
    },
    FileDropped {
        path: Arc<[PathBuf]>,
    },
    Paste {
        text: Cow<'static, str>,
    },
    Cut {
        text: Cow<'static, str>,
    },
    Undo,
    Redo,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum FrameKinds {
    None,
    Transition,
    Animation,
    AutoScroll,
}

// ================================================================
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum MichiuInfo {
    None,
    ValueNotFound,
    CacheNotFound,
    CacheChanged,
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-error")]
#[derive(Clone)]
pub struct MichiuTraceRecord {
    pub e: Option<Entity>,
    pub frame: u64,
    pub time: TimeStamp,
    pub func: &'static str,
    pub loc: &'static Location<'static>,
    pub trace: MichiuTrace,
    #[cfg(feature = "snapshot")]
    pub cx: Option<Arc<ContextSnapshot>>,
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-error")]
#[inline]
#[track_caller]
pub(crate) const fn caller_location() -> &'static Location<'static> {
    Location::caller()
}

// ================================================================
// ================================================================

/// 実行中の関数名を取得するマクロ
#[cfg(feature = "trace-error")]
#[macro_export]
macro_rules! current_fn {
    () => {{
        fn __f() {}
        std::any::type_name_of_val(&__f)
    }};
}

#[cfg(not(feature = "trace-error"))]
#[macro_export]
macro_rules! current_fn {
    () => {
        ""
    };
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-error")]
#[macro_export]
#[doc(hidden)]
macro_rules! _make_record {
    ($e:expr, $debug:expr, $trace:expr) => {
        $crate::MichiuTraceRecord {
            e: $e,
            frame: $debug.frame.0,
            time: $debug.since_boot(),
            func: $crate::current_fn!(),
            loc: $crate::caller_location(),
            trace: $trace,
            #[cfg(feature = "snapshot")]
            cx: None,
        }
    };
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-error")]
#[macro_export]
macro_rules! trace_error {
    (None, $debug:expr, $trace_fn:expr) => {
        let e: Option<$crate::Entity> = None;
        $crate::trace_error!(e, $debug, $trace_fn);
    };

    ($e:expr, $debug:expr, $trace_fn:expr) => {
        let debug = &*$debug;
        let _: &DebugStore = debug;

        if debug.dbg_tx.is_some() {
            #[inline(always)]
            fn call_trace<F: FnMut() -> MichiuTrace>(mut f: F) -> MichiuTrace {
                f()
            }
            let record = $crate::_make_record!($e, debug, call_trace($trace_fn));
            debug.dbg_trace_queue.borrow_mut().push(record);
        }
    };
}

#[cfg(not(feature = "trace-error"))]
#[macro_export]
macro_rules! trace_error {
    ($e:expr, $debug:expr, $trace_fn:expr) => {
        let _ = ($e, $debug);
    };
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-lifecycle")]
#[macro_export]
macro_rules! trace_lifecycle {
    (None, $debug:expr, $trace_fn:expr) => {
        let e: Option<$crate::Entity> = None;
        $crate::trace_lifecycle!(e, $debug, $trace_fn);
    };

    ($e:expr, $debug:expr, $trace_fn:expr) => {
        let debug = &*$debug;
        let _: &$crate::DebugStore = debug;

        if debug.dbg_tx.is_some() {
            #[inline(always)]
            fn call_trace<F: FnMut() -> $crate::MichiuTrace>(mut f: F) -> $crate::MichiuTrace {
                f()
            }
            let record = $crate::_make_record!($e, debug, call_trace($trace_fn));
            debug.dbg_trace_queue.borrow_mut().push(record);
        }
    };
}

#[cfg(not(feature = "trace-lifecycle"))]
#[macro_export]
macro_rules! trace_lifecycle {
    ($e:expr, $debug:expr, $trace_fn:expr) => {
        let _ = $debug;
    };
}

// ================================================================
// ================================================================

#[cfg(feature = "trace-entity")]
#[macro_export]
macro_rules! trace_entity {
    (None, $debug:expr, $trace_fn:expr) => {{
        let e: Option<$crate::Entity> = None;
        $crate::trace_entity!(e, $debug, $trace_fn);
    }};

    ($e:expr, $debug:expr, $trace_fn:expr) => {{
        let debug: &$crate::DebugStore = &*$debug;

        if debug.dbg_tx.is_some() {
            #[inline(always)]
            fn call_trace<F: FnMut() -> MichiuTrace>(mut f: F) -> MichiuTrace {
                f()
            }
            let record = $crate::_make_record!($e, debug, call_trace($trace_fn));
            debug.dbg_trace_queue.borrow_mut().push(record);
        }
    }};
}

#[cfg(not(feature = "trace-entity"))]
#[macro_export]
macro_rules! trace_entity {
    ($e:expr, $debug:expr, $trace_fn:expr) => {
        let _ = ($e, $debug);
    };
}

// ================================================================
// ================================================================

/// `ComposedRenderer` の `draw()` の最後でフラッシュする。
#[cfg(feature = "snapshot")]
#[macro_export]
macro_rules! flush_trace {
    ($cx:expr) => {
        let _: &Context = $cx;

        if let Some(ref tx) = $cx.debug.dbg_tx.0.clone() {
            $cx.debug.frame.0 += 1;
            let record = $crate::MichiuTraceRecord {
                e: None,
                frame: $cx.debug.frame.0,
                time: $cx.debug.since_boot(),
                func: $crate::current_fn!(),
                loc: $crate::caller_location(),
                trace: $crate::MichiuTrace::Snapshot,
                cx: Some(std::sync::Arc::new($crate::ContextSnapshot::flush($cx))),
            };
            $cx.debug.dbg_trace_queue.borrow_mut().push(record);
            if let Some(batch) = $cx.debug.take_trace_queue() {
                tx.send_batch(batch);
            }
        }
    };
}

#[cfg(all(feature = "trace-error", not(feature = "snapshot")))]
#[macro_export]
macro_rules! flush_trace {
    ($cx:expr) => {
        let _: &$crate::Context = $cx;

        if let Some(tx) = $cx.debug.dbg_tx.0.clone() {
            $cx.debug.frame.0 += 1;
            if let Some(batch) = $cx.debug.take_trace_queue() {
                tx.send_batch(batch);
            }
        }
    };
}

#[cfg(not(feature = "trace-error"))]
#[macro_export]
macro_rules! flush_trace {
    ($cx:expr) => {
        let _ = ($cx);
    };
}

// ================================================================
// ================================================================

#[cfg(feature = "snapshot")]
#[derive(Clone)]
pub struct ContextSnapshot {
    pub frame: u64,
    pub window: WindowStoreSnapshot,
    pub system: SystemStoreSnapshot,
    pub reactive: ReactiveStoreSnapshot,
    pub events: EventStoreSnapshot,
    pub contents: ContentStoreSnapshot,
    pub topology: TopologyStoreSnapshot,
    pub states: StateStoreSnapshot,
    pub layouts: LayoutStoreSnapshot,
    pub renders: RenderStoreSnapshot,
    pub outputs: OutputStoreSnapshot,
}

#[derive(Clone)]
pub struct WindowStoreSnapshot {
    pub win_scale_factor: f32,
    pub win_is_resized: bool,
    pub win_last_size: Option<LayoutSize>,
    pub win_default_himc: Option<usize>,
}

#[derive(Clone)]
pub struct SystemStoreSnapshot {
    pub sys_text_buffers: SparseSecondaryMap<Entity, Buffer>,
}

#[derive(Clone)]
pub struct ReactiveStoreSnapshot {
    pub react_subscribers: ReactSubscribersSecondary,
    pub react_entity_effects: ReactEntityEffectsSecondary,
    pub react_effect_to_entity: ReactEffectToEntitySecondary,
    pub react_pending_entity_effects: ReactPendingEffectsVec,
    pub react_providers: ReactProvidersSparse,
}

#[derive(Clone)]
pub struct EventStoreSnapshot {
    pub evt_interaction_states: EventInteractionStates,
    pub evt_current_pointer_position: Option<LayoutPoint>,
    pub evt_pending_actions: EventPendingActionsVec,
}

#[derive(Clone)]
pub struct ContentStoreSnapshot {
    pub cont_text_contents: ContTextSparse,
    pub cont_text_spans: ContTextSpansSparse,
    pub cont_input_contents: ContInputSparse,
    pub cont_external_textures: ContExternalTextureSparse,
    pub cont_external_visual: ContExternalVisualSparse,
    pub cont_external_masks: ContExternalMaskSparse,
    pub cont_cut_text: Option<MichiuString>,
}

#[derive(Clone)]
pub struct TopologyStoreSnapshot {
    pub topo_entities: TopoEntitiesSlot,
    pub topo_active_entities: TopoActiveEntitiesVec,
    pub topo_active_masks: TopoMasksSecondary,
    pub topo_parents: TopoParentsSecondary,
    pub topo_children: TopoChildrenSecondary,
    pub topo_session_spawned: TopoSessionSpawnedVec,
    pub topo_session_roots: TopoSessionRootsVec,
    pub topo_flat_dfs_sequence: TopoFlatDfsSequence,
    pub topo_effective_z_indices: TopoEffectiveZindicesSecondary,
    pub topo_sorted_entities: TopoSortedEntitiesVec,
    pub topo_sort_cache: TopoSortCacheVec,
    pub topo_is_structure_dirty: bool,
    pub topo_is_sort_dirty: bool,
    pub topo_despawned_queue: TopoDespawnedQueueVec,
    pub topo_tag_registry: TopoTagRegistry,
}

#[derive(Clone)]
pub struct StateStoreSnapshot {
    pub dnd: DndStoreSnapshot,
    pub resize: ResizeStoreSnapshot,
    pub scroll: ScrollStoreSnapshot,
    pub edit: TextEditStoreSnapshot,
}

#[derive(Clone)]
pub struct DndStoreSnapshot {
    pub dnd_drag_properties: DndDragSparse,
    pub dnd_drop_properties: DndDropSparse,
    pub dnd_active_drag_state: Option<ActiveDragState>,
}

#[derive(Clone)]
pub struct ResizeStoreSnapshot {
    pub res_resizing_state: Option<ResizingState>,
    pub res_active_resize_hover: ResizeActiveHover,
}

#[derive(Clone)]
pub struct ScrollStoreSnapshot {
    pub sc_offsets: ScrollOffsetsSecondary,
    pub sc_sizes: ScrollSizesSecondary,
}

#[derive(Clone)]
pub struct TextEditStoreSnapshot {
    pub edit_selections: EditTextSelectionsSparse,
    pub edit_selection_start_index: EditSelectionStartIdxSparse,
    pub edit_selected_rects: EditSelectedRectsSparse,
}

#[derive(Clone)]
pub struct LayoutStoreSnapshot {
    pub scrollbar: ScrollbarStoreSnapshot,
    pub lay_dirty_entities: LayoutDirtyEntitiesVec,
    pub lay_taffy_tree: SendTaffyTree<Entity>,
    pub lay_taffy_nodes: LayoutTaffyNodesSecondary,
    pub lay_basic: LayoutBasicSecondary,
    pub lay_flex: LayoutFlexSecondary,
    pub lay_base_basic: LayoutBaseBasicSecondary,
    pub lay_base_flex: LayoutBaseFlexSecondary,
    pub lay_resolved_basic: LayoutResolvedBasicSecondary,
    pub lay_resolved_flex: LayoutResolvedFlexSecondary,
}

#[derive(Clone, derive_more::Deref, derive_more::DerefMut)]
pub struct SendTaffyTree<T>(pub taffy::TaffyTree<T>);

unsafe impl<T: Send> Send for SendTaffyTree<T> {}
unsafe impl<T: Sync> Sync for SendTaffyTree<T> {}

impl<T> From<taffy::TaffyTree<T>> for SendTaffyTree<T> {
    #[inline]
    fn from(tree: taffy::TaffyTree<T>) -> Self {
        Self(tree)
    }
}

#[derive(Clone)]
pub struct ScrollbarStoreSnapshot {
    pub bar_styles: ScrollbarStylesSparse,
}

#[cfg(feature = "snapshot")]
#[derive(Clone)]
pub struct RenderStoreSnapshot {
    pub rnd_dirty_entities: RenderDirtyEntitiesVec,
    pub rnd_visual: RenderVisualSecondary,
    pub rnd_base_visual: RenderBaseVisualSecondary,
    pub rnd_interaction: RenderInteractionSecondary,
    pub rnd_active_transitions: RenderActiveTransitionsSparse,
    pub rnd_active_animations: RenderActiveAnimationsSparse,
    pub rnd_active_external_visual: RenderActiveExternalVisualHash,
    pub rnd_last_tick_time: Option<Instant>,
}

#[derive(Clone)]
pub struct OutputStoreSnapshot {
    pub out_rects: OutRectsSecondary,
    pub out_clip_rects: OutClipRectsSecondary,
    pub out_prev_rects: OutPrevRectsSecondary,
    pub out_prev_clip_rects: OutPrevClipRectsSecondary,
}

// ================================================================
// ================================================================

#[cfg(feature = "snapshot")]
impl ContextSnapshot {
    #[inline]
    pub(crate) fn flush(cx: &Context) -> Self {
        Self {
            frame: cx.debug.frame.0,
            window: WindowStoreSnapshot {
                win_scale_factor: cx.window.win_scale_factor.0,
                win_is_resized: cx.window.win_is_resized.0,
                win_last_size: cx.window.win_last_size.0,
                win_default_himc: cx.window.win_default_himc.map(|h| h.0 as usize),
            },
            system: SystemStoreSnapshot {
                sys_text_buffers: cx
                    .system
                    .sys_text_buffers
                    .borrow()
                    .iter()
                    .map(|(e, rc_buf)| (e, (**rc_buf).clone()))
                    .collect(),
            },
            reactive: ReactiveStoreSnapshot {
                react_subscribers: cx.reactive.react_subscribers.clone(),
                react_entity_effects: cx.reactive.react_entity_effects.clone(),
                react_effect_to_entity: cx.reactive.react_effect_to_entity.clone(),
                react_pending_entity_effects: cx.reactive.react_pending_entity_effects.clone(),
                react_providers: cx.reactive.react_providers.clone(),
            },
            events: EventStoreSnapshot {
                evt_interaction_states: cx.events.evt_interaction_states,
                evt_current_pointer_position: cx.events.evt_current_pointer_position.0,
                evt_pending_actions: cx.events.evt_pending_actions.clone(),
            },
            contents: ContentStoreSnapshot {
                cont_text_contents: cx.contents.cont_text_contents.clone(),
                cont_text_spans: cx.contents.cont_text_spans.clone(),
                cont_input_contents: cx.contents.cont_input_contents.clone(),
                cont_external_textures: cx.contents.cont_external_textures.clone(),
                cont_external_visual: cx.contents.cont_external_visual.clone(),
                cont_external_masks: cx.contents.cont_external_masks.clone(),
                cont_cut_text: cx.contents.cont_cut_text.0.clone(),
            },
            topology: TopologyStoreSnapshot {
                topo_entities: cx.topology.topo_entities.clone(),
                topo_active_entities: cx.topology.topo_active_entities.clone(),
                topo_active_masks: cx.topology.topo_active_masks.clone(),
                topo_parents: cx.topology.topo_parents.clone(),
                topo_children: cx.topology.topo_children.clone(),
                topo_session_spawned: cx.topology.topo_session_spawned.clone(),
                topo_session_roots: cx.topology.topo_session_roots.clone(),
                topo_flat_dfs_sequence: cx.topology.topo_flat_dfs_sequence.clone(),
                topo_effective_z_indices: cx.topology.topo_effective_z_indices.clone(),
                topo_sorted_entities: cx.topology.topo_sorted_entities.clone(),
                topo_sort_cache: cx.topology.topo_sort_cache.clone(),
                topo_is_structure_dirty: cx.topology.topo_is_structure_dirty.0,
                topo_is_sort_dirty: cx.topology.topo_is_sort_dirty.0,
                topo_despawned_queue: cx.topology.topo_despawned_queue.clone(),
                topo_tag_registry: cx.topology.topo_tag_registry.clone(),
            },
            states: StateStoreSnapshot {
                dnd: DndStoreSnapshot {
                    dnd_drag_properties: cx.states.dnd.dnd_drag_properties.clone(),
                    dnd_drop_properties: cx.states.dnd.dnd_drop_properties.clone(),
                    dnd_active_drag_state: cx.states.dnd.dnd_active_drag_state.0.clone(),
                },
                resize: ResizeStoreSnapshot {
                    res_resizing_state: cx.states.resize.res_resizing_state.0.clone(),
                    res_active_resize_hover: cx.states.resize.res_active_resize_hover,
                },
                scroll: ScrollStoreSnapshot {
                    sc_offsets: cx.states.scroll.sc_offsets.clone(),
                    sc_sizes: cx.states.scroll.sc_sizes.clone(),
                },
                edit: TextEditStoreSnapshot {
                    edit_selections: cx.states.edit.edit_selections.clone(),
                    edit_selection_start_index: cx.states.edit.edit_selection_start_index.clone(),
                    edit_selected_rects: cx.states.edit.edit_selected_rects.clone(),
                },
            },
            layouts: LayoutStoreSnapshot {
                scrollbar: ScrollbarStoreSnapshot {
                    bar_styles: cx.layouts.scrollbar.bar_styles.clone(),
                },
                lay_dirty_entities: cx.layouts.lay_dirty_entities.clone(),
                lay_taffy_tree: cx.layouts.lay_taffy_tree.0.clone().into(),
                lay_taffy_nodes: cx.layouts.lay_taffy_nodes.clone(),
                lay_basic: cx.layouts.lay_basic.clone(),
                lay_flex: cx.layouts.lay_flex.clone(),
                lay_base_basic: cx.layouts.lay_base_basic.clone(),
                lay_base_flex: cx.layouts.lay_base_flex.clone(),
                lay_resolved_basic: cx.layouts.lay_resolved_basic.clone(),
                lay_resolved_flex: cx.layouts.lay_resolved_flex.clone(),
            },
            renders: RenderStoreSnapshot {
                rnd_dirty_entities: cx.renders.rnd_dirty_entities.clone(),
                rnd_visual: cx.renders.rnd_visual.clone(),
                rnd_base_visual: cx.renders.rnd_base_visual.clone(),
                rnd_interaction: cx.renders.rnd_interaction.clone(),
                rnd_active_transitions: cx.renders.rnd_active_transitions.clone(),
                rnd_active_animations: cx.renders.rnd_active_animations.clone(),
                rnd_active_external_visual: cx.renders.rnd_active_external_visual.clone(),
                rnd_last_tick_time: cx.renders.rnd_last_tick_time.0,
            },
            outputs: OutputStoreSnapshot {
                out_rects: cx.outputs.out_rects.clone(),
                out_clip_rects: cx.outputs.out_clip_rects.clone(),
                out_prev_rects: cx.outputs.out_prev_rects.clone(),
                out_prev_clip_rects: cx.outputs.out_prev_clip_rects.clone(),
            },
        }
    }
}

// ================================================================
// ================================================================

pub trait OptionTraceExt<T> {
    /// If a value exists, return it; if it is None, log a trace, immediately flush, and then raise a panic.
    #[track_caller]
    fn unwrap_or_trace<F>(self, e: Option<Entity>, debug: &DebugStore, err: F) -> T
    where
        F: FnOnce() -> MichiuUiError;

    /// If a value exists, return it; if it is None, log a trace and return the default value.
    #[track_caller]
    fn unwrap_or_default_trace(self, e: Option<Entity>, debug: &DebugStore) -> T
    where
        T: Default + Debug + Send + Sync + 'static;

    /// If a value exists, return it; otherwise, log a trace and return the specified fallback value.
    #[track_caller]
    fn unwrap_or_fallback_trace(self, e: Option<Entity>, fallback: T, debug: &DebugStore) -> T
    where
        T: Clone + Debug + Send + Sync + 'static;

    /// If a value exists, return it; if it is None, log a trace and generate a fallback value using a closure.
    #[track_caller]
    fn unwrap_or_else_trace<F>(self, e: Option<Entity>, debug: &DebugStore, f: F) -> T
    where
        T: Default + Clone + Debug + Send + Sync + 'static,
        F: FnOnce() -> T;
}

impl<T> OptionTraceExt<T> for Option<T> {
    #[expect(clippy::panic)]
    #[track_caller]
    #[inline]
    fn unwrap_or_trace<F>(self, e: Option<Entity>, debug: &DebugStore, err: F) -> T
    where
        F: FnOnce() -> MichiuUiError,
    {
        if let Some(val) = self {
            val
        } else {
            let error_detail = err();

            #[cfg(feature = "trace-error")]
            {
                trace_error!(e, debug, || MichiuTrace::Error {
                    detail: error_detail.clone(),
                    add: None,
                });

                if let Some(ref tx) = debug.dbg_tx.0 {
                    let batch = debug.dbg_trace_queue.take();
                    tx.send_batch(batch);
                }
            }

            panic!("unwrap_or_trace: {error_detail}");
        }
    }

    #[track_caller]
    #[inline]
    fn unwrap_or_default_trace(self, e: Option<Entity>, debug: &DebugStore) -> T
    where
        T: Default + Debug + Send + Sync + 'static,
    {
        #[cfg(not(feature = "trace-entity"))]
        {
            let _ = (e, debug);
            self.unwrap_or_default()
        }

        #[cfg(feature = "trace-entity")]
        if let Some(val) = self {
            val
        } else {
            trace_entity!(e, debug, || MichiuTrace::EntityInfo {
                detail: MichiuInfo::ValueNotFound,
                fallback: Some(Arc::new(T::default())),
                add: Some(std::any::type_name::<T>()),
            });

            T::default()
        }
    }

    #[track_caller]
    #[inline]
    fn unwrap_or_fallback_trace(self, e: Option<Entity>, fallback: T, debug: &DebugStore) -> T
    where
        T: Clone + Debug + Send + Sync + 'static,
    {
        #[cfg(not(feature = "trace-entity"))]
        {
            let _ = (e, debug);
            self.unwrap_or(fallback)
        }

        #[cfg(feature = "trace-entity")]
        if let Some(val) = self {
            val
        } else {
            trace_entity!(e, debug, || MichiuTrace::EntityInfo {
                detail: MichiuInfo::ValueNotFound,
                fallback: Some(Arc::new(fallback.clone())),
                add: Some(std::any::type_name::<T>()),
            });

            fallback
        }
    }

    #[track_caller]
    #[inline]
    fn unwrap_or_else_trace<F>(self, e: Option<Entity>, debug: &DebugStore, f: F) -> T
    where
        T: Default + Clone + Debug + Send + Sync + 'static,
        F: FnOnce() -> T,
    {
        #[cfg(not(feature = "trace-entity"))]
        {
            let _ = (e, debug);
            self.unwrap_or_else(f)
        }

        #[cfg(feature = "trace-entity")]
        if let Some(val) = self {
            val
        } else {
            let val = f();
            trace_entity!(e, debug, || MichiuTrace::EntityInfo {
                detail: MichiuInfo::ValueNotFound,
                fallback: Some(Arc::new(val.clone())),
                add: Some(std::any::type_name::<T>()),
            });

            val
        }
    }
}

pub trait ResultTraceExt<T> {
    /// If a value exists, return it; if it is `Err`, log a trace, immediately flush, and then panic.
    #[track_caller]
    fn unwrap_or_trace(self, e: Option<Entity>, debug: &DebugStore) -> T;
}

impl<T> ResultTraceExt<T> for MichiuUiResult<T> {
    #[expect(clippy::panic)]
    #[track_caller]
    #[inline]
    fn unwrap_or_trace(self, e: Option<Entity>, debug: &DebugStore) -> T {
        match self {
            Ok(val) => val,
            Err(err) => {
                #[cfg(feature = "trace-error")]
                {
                    trace_error!(e, debug, || MichiuTrace::Error {
                        detail: err.clone(),
                        add: None,
                    });

                    if let Some(ref tx) = debug.dbg_tx.0 {
                        let batch = debug.dbg_trace_queue.take();
                        tx.send_batch(batch);
                    }
                }

                panic!("unwrap_or_trace: {err}");
            }
        }
    }
}

pub trait TaffyResultTraceExt<T> {
    /// If a value exists, return it; if it is `Err`, log a trace, immediately flush, and then panic.
    #[track_caller]
    fn unwrap_or_trace(self, e: Option<Entity>, debug: &DebugStore) -> T;
}

impl<T> TaffyResultTraceExt<T> for taffy::TaffyResult<T> {
    #[expect(clippy::panic)]
    #[track_caller]
    #[inline]
    fn unwrap_or_trace(self, e: Option<Entity>, debug: &DebugStore) -> T {
        match self {
            Ok(val) => val,
            Err(err) => {
                #[cfg(feature = "trace-error")]
                {
                    trace_error!(e, debug, || MichiuTrace::Error {
                        detail: MichiuUiError::TaffyError {
                            source: err.clone()
                        },
                        add: None,
                    });

                    if let Some(ref tx) = debug.dbg_tx.0 {
                        let batch = debug.dbg_trace_queue.take();
                        tx.send_batch(batch);
                    }
                }

                panic!("unwrap_or_trace: {err}");
            }
        }
    }
}

pub trait WindowsResultTraceExt<T> {
    /// If a value exists, return it; if it's `Err`, log a trace, immediately flush, and then panic.
    #[track_caller]
    fn unwrap_or_trace(self, e: Option<Entity>, debug: &DebugStore) -> T;
}

impl<T> WindowsResultTraceExt<T> for windows_core::Result<T> {
    #[expect(clippy::panic)]
    #[track_caller]
    #[inline]
    fn unwrap_or_trace(self, e: Option<Entity>, debug: &DebugStore) -> T {
        match self {
            Ok(val) => val,
            Err(err) => {
                #[cfg(feature = "trace-error")]
                {
                    trace_error!(e, debug, || MichiuTrace::Error {
                        detail: MichiuUiError::WindowsApiError {
                            source: err.clone()
                        },
                        add: None,
                    });

                    if let Some(ref tx) = debug.dbg_tx.0 {
                        let batch = debug.dbg_trace_queue.take();
                        tx.send_batch(batch);
                    }
                }

                panic!("unwrap_or_trace: {err}");
            }
        }
    }
}

#[cfg(test)]
mod tests;
