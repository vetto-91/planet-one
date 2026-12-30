//! Gestione tipizzata degli asset (`Asset`, `Handle<A>`, `AssetId<A>`, `Assets<A>`, `AssetServer`).
//!
//! `AssetServer` risolve i percorsi relativi a `assets/`, evita decodifiche duplicate con una cache
//! per `(TypeId, percorso, impostazioni)` e carica immagini, audio, clip d'animazione e scene glTF.

use crate::anim::{AnimationClip, WorldAsset};
use crate::audio::AudioSource;
use crate::ecs::{First, Message, Plugin, Resource, World};
pub use crate::image::RenderAssetUsages;
use crate::image::{Image, ImageLoaderSettings};
use hashbrown::HashMap;
use std::any::TypeId;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub trait Asset: 'static + Send + Sync {}

static NEXT_ASSET_ID: AtomicU64 = AtomicU64::new(1);

pub struct AssetId<A: Asset> {
    raw: u64,
    _marker: PhantomData<fn() -> A>,
}

impl<A: Asset> AssetId<A> {
    pub const INVALID: Self = Self::from_raw(0);

    #[inline]
    pub const fn from_raw(raw: u64) -> Self {
        Self {
            raw,
            _marker: PhantomData,
        }
    }

    #[inline]
    pub fn allocate() -> Self {
        Self::from_raw(NEXT_ASSET_ID.fetch_add(1, Ordering::Relaxed))
    }

    #[inline]
    pub const fn raw(self) -> u64 {
        self.raw
    }
}

impl<A: Asset> Clone for AssetId<A> {
    #[inline]
    fn clone(&self) -> Self {
        *self
    }
}
impl<A: Asset> Copy for AssetId<A> {}
impl<A: Asset> Default for AssetId<A> {
    fn default() -> Self {
        Self::INVALID
    }
}
impl<A: Asset> PartialEq for AssetId<A> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}
impl<A: Asset> Eq for AssetId<A> {}
impl<A: Asset> PartialOrd for AssetId<A> {
    #[inline]
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl<A: Asset> Ord for AssetId<A> {
    #[inline]
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.raw.cmp(&other.raw)
    }
}
impl<A: Asset> std::hash::Hash for AssetId<A> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}
impl<A: Asset> std::fmt::Debug for AssetId<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AssetId({})", self.raw)
    }
}

pub struct Handle<A: Asset> {
    id: AssetId<A>,
}

impl<A: Asset> Handle<A> {
    #[inline]
    pub const fn from_id(id: AssetId<A>) -> Self {
        Self { id }
    }

    #[inline]
    pub const fn id(&self) -> AssetId<A> {
        self.id
    }
}

impl<A: Asset> Default for Handle<A> {
    fn default() -> Self {
        Self::from_id(AssetId::INVALID)
    }
}
impl<A: Asset> Clone for Handle<A> {
    #[inline]
    fn clone(&self) -> Self {
        Self { id: self.id }
    }
}
impl<A: Asset> PartialEq for Handle<A> {
    #[inline]
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
    }
}
impl<A: Asset> Eq for Handle<A> {}
impl<A: Asset> std::hash::Hash for Handle<A> {
    #[inline]
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.id.hash(state);
    }
}
impl<A: Asset> std::fmt::Debug for Handle<A> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Handle({})", self.id.raw())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssetEvent<A: Asset> {
    Added { id: AssetId<A> },
    Modified { id: AssetId<A> },
    Removed { id: AssetId<A> },
    Unused { id: AssetId<A> },
    LoadedWithDependencies { id: AssetId<A> },
}

impl<A: Asset> Message for AssetEvent<A> {}

/// Archivio in memoria di tutti gli asset di tipo `A`, con contatore di generazione per la GPU.
pub struct Assets<A: Asset> {
    storage: HashMap<AssetId<A>, (A, u64)>,
    pending_events: Vec<AssetEvent<A>>,
    generation_counter: u64,
}

impl<A: Asset> Resource for Assets<A> {}

impl<A: Asset> Default for Assets<A> {
    fn default() -> Self {
        Self {
            storage: HashMap::new(),
            pending_events: Vec::new(),
            generation_counter: 1,
        }
    }
}

pub struct AssetMut<'a, A: Asset> {
    asset: &'a mut A,
    generation: &'a mut u64,
    next_generation: u64,
    events: Option<(&'a mut Vec<AssetEvent<A>>, AssetId<A>)>,
}

impl<'a, A: Asset> std::ops::Deref for AssetMut<'a, A> {
    type Target = A;
    #[inline]
    fn deref(&self) -> &Self::Target {
        self.asset
    }
}

impl<'a, A: Asset> std::ops::DerefMut for AssetMut<'a, A> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        *self.generation = self.next_generation;
        if let Some((events, id)) = self.events.take() {
            events.push(AssetEvent::Modified { id });
        }
        self.asset
    }
}

impl<A: Asset> Assets<A> {
    pub fn add(&mut self, asset: impl Into<A>) -> Handle<A> {
        let id = AssetId::allocate();
        let handle = Handle::from_id(id);
        self.insert_with_id(id, asset.into());
        handle
    }

    pub fn insert(&mut self, id: impl Into<AssetId<A>>, asset: impl Into<A>) {
        self.insert_with_id(id.into(), asset.into());
    }

    pub(crate) fn insert_with_id(&mut self, id: AssetId<A>, asset: A) {
        let ver = self.generation_counter;
        self.generation_counter += 1;
        let existed = self.storage.insert(id, (asset, ver)).is_some();
        if existed {
            self.pending_events.push(AssetEvent::Modified { id });
        } else {
            self.pending_events.push(AssetEvent::Added { id });
            self.pending_events
                .push(AssetEvent::LoadedWithDependencies { id });
        }
    }

    #[inline]
    pub fn get(&self, id: impl IntoAssetId<A>) -> Option<&A> {
        self.storage.get(&id.into_asset_id()).map(|(a, _)| a)
    }

    #[inline]
    pub fn get_with_generation(&self, id: impl IntoAssetId<A>) -> Option<(&A, u64)> {
        self.storage.get(&id.into_asset_id()).map(|(a, g)| (a, *g))
    }

    #[inline]
    pub fn get_mut(&mut self, id: impl IntoAssetId<A>) -> Option<AssetMut<'_, A>> {
        let aid = id.into_asset_id();
        let ver = self.generation_counter;
        self.generation_counter += 1;
        let events = &mut self.pending_events;
        if let Some((a, g)) = self.storage.get_mut(&aid) {
            Some(AssetMut {
                asset: a,
                generation: g,
                next_generation: ver,
                events: Some((events, aid)),
            })
        } else {
            None
        }
    }

    pub fn remove(&mut self, id: impl IntoAssetId<A>) -> Option<A> {
        let aid = id.into_asset_id();
        let res = self.storage.remove(&aid).map(|(a, _)| a);
        if res.is_some() {
            self.pending_events.push(AssetEvent::Removed { id: aid });
        }
        res
    }

    #[inline]
    pub fn contains(&self, id: impl IntoAssetId<A>) -> bool {
        self.storage.contains_key(&id.into_asset_id())
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.storage.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.storage.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = (AssetId<A>, &A)> {
        self.storage.iter().map(|(&id, (a, _))| (id, a))
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = (AssetId<A>, AssetMut<'_, A>)> {
        let ver = self.generation_counter;
        self.generation_counter += 1;
        self.storage.iter_mut().map(move |(&id, (a, g))| {
            (
                id,
                AssetMut {
                    asset: a,
                    generation: g,
                    next_generation: ver,
                    events: None,
                },
            )
        })
    }

    pub(crate) fn drain_events_to_world(world: &mut World) {
        let events: Vec<AssetEvent<A>> = world
            .get_resource_mut::<Assets<A>>()
            .map(|mut a| std::mem::take(&mut a.pending_events))
            .unwrap_or_default();
        for ev in events {
            world.write_message(ev);
        }
    }
}

pub trait IntoAssetId<A: Asset> {
    fn into_asset_id(self) -> AssetId<A>;
}

impl<A: Asset> IntoAssetId<A> for AssetId<A> {
    #[inline]
    fn into_asset_id(self) -> AssetId<A> {
        self
    }
}

impl<A: Asset> IntoAssetId<A> for &AssetId<A> {
    #[inline]
    fn into_asset_id(self) -> AssetId<A> {
        *self
    }
}

impl<A: Asset> IntoAssetId<A> for Handle<A> {
    #[inline]
    fn into_asset_id(self) -> AssetId<A> {
        self.id
    }
}

impl<A: Asset> IntoAssetId<A> for &Handle<A> {
    #[inline]
    fn into_asset_id(self) -> AssetId<A> {
        self.id
    }
}

impl<A: Asset> From<&Handle<A>> for AssetId<A> {
    fn from(h: &Handle<A>) -> Self {
        h.id
    }
}

impl<A: Asset> From<Handle<A>> for AssetId<A> {
    fn from(h: Handle<A>) -> Self {
        h.id
    }
}

// --- Percorsi con etichetta (`GltfAssetLabel::Scene(0).from_asset(...)`) ---

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct AssetPath {
    pub path: String,
    pub label: Option<String>,
}

impl AssetPath {
    pub fn parse(raw: &str) -> Self {
        if let Some((p, l)) = raw.split_once('#') {
            Self {
                path: p.to_string(),
                label: Some(l.to_string()),
            }
        } else {
            Self {
                path: raw.to_string(),
                label: None,
            }
        }
    }

    pub fn full_key(&self) -> String {
        match &self.label {
            Some(l) => format!("{}#{l}", self.path),
            None => self.path.clone(),
        }
    }
}

impl From<&str> for AssetPath {
    fn from(s: &str) -> Self {
        Self::parse(s)
    }
}

impl From<String> for AssetPath {
    fn from(s: String) -> Self {
        Self::parse(&s)
    }
}

impl From<&String> for AssetPath {
    fn from(s: &String) -> Self {
        Self::parse(s)
    }
}

impl From<PathBuf> for AssetPath {
    fn from(p: PathBuf) -> Self {
        Self::parse(&p.to_string_lossy())
    }
}

// --- AssetServer con caricamento asincrono parallelo su thread pool ---

type ApplyLoadedFn = Box<dyn FnOnce(&mut World) + Send + Sync>;

#[derive(Default)]
struct AssetServerInner {
    base_dir: PathBuf,
    cache: Mutex<HashMap<(TypeId, String), u64>>,
    failed: Mutex<HashMap<u64, String>>,
    completed: Mutex<Vec<ApplyLoadedFn>>,
    in_flight: AtomicU64,
}

#[derive(Clone)]
pub struct AssetServer {
    inner: Arc<AssetServerInner>,
}

impl Resource for AssetServer {}

impl Default for AssetServer {
    fn default() -> Self {
        if let Some(root) = std::env::var_os("ONE_ENGINE_ASSET_ROOT")
            .or_else(|| std::env::var_os("BEVY_ASSET_ROOT"))
        {
            Self::new(PathBuf::from(root).join("assets"))
        } else {
            Self::new("assets")
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadState {
    NotLoaded,
    Loading,
    Loaded,
    Failed,
}

impl LoadState {
    pub fn is_failed(self) -> bool {
        matches!(self, Self::Failed)
    }

    pub fn is_loaded(self) -> bool {
        matches!(self, Self::Loaded)
    }
}

impl AssetServer {
    pub fn new(base_dir: impl Into<PathBuf>) -> Self {
        let mut dir = base_dir.into();
        if !dir.exists()
            && let Ok(exe) = std::env::current_exe()
            && let Some(parent) = exe.parent()
        {
            let candidate = parent.join(&dir);
            if candidate.exists() {
                dir = candidate;
            }
        }
        Self {
            inner: Arc::new(AssetServerInner {
                base_dir: dir,
                cache: Mutex::new(HashMap::new()),
                failed: Mutex::new(HashMap::new()),
                completed: Mutex::new(Vec::new()),
                in_flight: AtomicU64::new(0),
            }),
        }
    }

    pub fn base_dir(&self) -> &Path {
        &self.inner.base_dir
    }

    pub fn resolve_path(&self, rel: &str) -> PathBuf {
        let p = Path::new(rel);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.inner.base_dir.join(p)
        }
    }

    pub fn is_failed<A: Asset>(&self, handle: &Handle<A>) -> bool {
        self.inner
            .failed
            .lock()
            .unwrap()
            .contains_key(&handle.id().raw())
    }

    pub fn load_state<A: Asset>(&self, handle: &Handle<A>) -> LoadState {
        if self.is_failed(handle) {
            LoadState::Failed
        } else {
            LoadState::Loading
        }
    }

    pub fn add<A: Asset>(&self, asset: A) -> Handle<A> {
        let id = AssetId::<A>::allocate();
        self.inner
            .completed
            .lock()
            .unwrap()
            .push(Box::new(move |world| {
                world.init_resource::<Assets<A>>();
                world.resource_mut::<Assets<A>>().insert_with_id(id, asset);
                Assets::<A>::drain_events_to_world(world);
            }));
        Handle::from_id(id)
    }

    pub fn load<A: Asset>(&self, path: impl Into<AssetPath>) -> Handle<A> {
        let ap = path.into();
        self.load_internal::<A>(ap, None)
    }

    pub fn load_builder(&self) -> AssetLoadBuilder<'_> {
        AssetLoadBuilder {
            server: self,
            settings: ImageLoaderSettings::default(),
        }
    }

    fn load_internal<A: Asset>(
        &self,
        ap: AssetPath,
        img_settings: Option<ImageLoaderSettings>,
    ) -> Handle<A> {
        let tid = TypeId::of::<A>();
        let cache_key = if let Some(ref s) = img_settings {
            format!(
                "{}|srgb={}|addr={:?}",
                ap.full_key(),
                s.is_srgb,
                s.sampler.descriptor().address_mode_u
            )
        } else {
            ap.full_key()
        };

        {
            let cache = self.inner.cache.lock().unwrap();
            if let Some(&raw) = cache.get(&(tid, cache_key.clone())) {
                return Handle::from_id(AssetId::from_raw(raw));
            }
        }

        let id = AssetId::<A>::allocate();
        {
            let mut cache = self.inner.cache.lock().unwrap();
            cache.insert((tid, cache_key), id.raw());
        }

        let full_path = self.resolve_path(&ap.path);
        let label = ap.label.clone();
        let inner = Arc::clone(&self.inner);
        let raw_id = id.raw();
        inner.in_flight.fetch_add(1, Ordering::Relaxed);

        rayon::spawn(move || {
            if tid == TypeId::of::<Image>() {
                let settings = img_settings.unwrap_or_default();
                match Image::load_from_path(&full_path, &settings) {
                    Ok(img) => {
                        let img_id = AssetId::<Image>::from_raw(raw_id);
                        inner.completed.lock().unwrap().push(Box::new(move |world| {
                            world.init_resource::<Assets<Image>>();
                            world
                                .resource_mut::<Assets<Image>>()
                                .insert_with_id(img_id, img);
                            Assets::<Image>::drain_events_to_world(world);
                        }));
                    }
                    Err(e) => {
                        tracing::warn!("[ASSET] caricamento immagine fallito: {e}");
                        inner.failed.lock().unwrap().insert(raw_id, e);
                    }
                }
            } else if tid == TypeId::of::<AudioSource>() {
                match std::fs::read(&full_path) {
                    Ok(bytes) => {
                        let src = AudioSource {
                            bytes: bytes.into(),
                        };
                        let aud_id = AssetId::<AudioSource>::from_raw(raw_id);
                        inner.completed.lock().unwrap().push(Box::new(move |world| {
                            world.init_resource::<Assets<AudioSource>>();
                            world
                                .resource_mut::<Assets<AudioSource>>()
                                .insert_with_id(aud_id, src);
                            Assets::<AudioSource>::drain_events_to_world(world);
                        }));
                    }
                    Err(e) => {
                        let msg = format!("{}: {e}", full_path.display());
                        tracing::warn!("[ASSET] caricamento audio fallito: {msg}");
                        inner.failed.lock().unwrap().insert(raw_id, msg);
                    }
                }
            } else if tid == TypeId::of::<AnimationClip>() {
                let idx = label
                    .as_deref()
                    .and_then(|l| l.strip_prefix("Animation"))
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(0);
                match crate::anim::load_gltf_animation_clip(&full_path, idx) {
                    Ok(clip) => {
                        let clip_id = AssetId::<AnimationClip>::from_raw(raw_id);
                        inner.completed.lock().unwrap().push(Box::new(move |world| {
                            world.init_resource::<Assets<AnimationClip>>();
                            world
                                .resource_mut::<Assets<AnimationClip>>()
                                .insert_with_id(clip_id, clip);
                            Assets::<AnimationClip>::drain_events_to_world(world);
                        }));
                    }
                    Err(e) => {
                        tracing::warn!("[ASSET] caricamento clip glTF fallito: {e}");
                        inner.failed.lock().unwrap().insert(raw_id, e);
                    }
                }
            } else if tid == TypeId::of::<WorldAsset>() {
                let idx = label
                    .as_deref()
                    .and_then(|l| l.strip_prefix("Scene"))
                    .and_then(|n| n.parse::<usize>().ok())
                    .unwrap_or(0);
                match crate::anim::load_gltf_scene_asset(&full_path, idx) {
                    Ok(scene) => {
                        let scene_id = AssetId::<WorldAsset>::from_raw(raw_id);
                        inner.completed.lock().unwrap().push(Box::new(move |world| {
                            world.init_resource::<Assets<WorldAsset>>();
                            world
                                .resource_mut::<Assets<WorldAsset>>()
                                .insert_with_id(scene_id, scene);
                            Assets::<WorldAsset>::drain_events_to_world(world);
                        }));
                    }
                    Err(e) => {
                        tracing::warn!("[ASSET] caricamento scena glTF fallito: {e}");
                        inner.failed.lock().unwrap().insert(raw_id, e);
                    }
                }
            } else if tid == TypeId::of::<crate::render::WgslShader>() {
                match std::fs::read_to_string(&full_path) {
                    Ok(source) => {
                        let sh = crate::render::WgslShader::from_wgsl(source);
                        let sh_id = AssetId::<crate::render::WgslShader>::from_raw(raw_id);
                        inner.completed.lock().unwrap().push(Box::new(move |world| {
                            world.init_resource::<Assets<crate::render::WgslShader>>();
                            world
                                .resource_mut::<Assets<crate::render::WgslShader>>()
                                .insert_with_id(sh_id, sh);
                            Assets::<crate::render::WgslShader>::drain_events_to_world(world);
                        }));
                    }
                    Err(e) => {
                        let msg = format!("{}: {e}", full_path.display());
                        tracing::warn!("[ASSET] caricamento shader WGSL fallito: {msg}");
                        inner.failed.lock().unwrap().insert(raw_id, msg);
                    }
                }
            } else {
                inner
                    .failed
                    .lock()
                    .unwrap()
                    .insert(raw_id, "unsupported asset type".to_string());
            }
            inner.in_flight.fetch_sub(1, Ordering::Relaxed);
        });

        Handle::from_id(id)
    }

    pub(crate) fn flush_completed(&self, world: &mut World) {
        let jobs: Vec<ApplyLoadedFn> = {
            let mut lock = self.inner.completed.lock().unwrap();
            std::mem::take(&mut *lock)
        };
        for job in jobs {
            job(world);
        }
    }
}

pub struct AssetLoadBuilder<'a> {
    server: &'a AssetServer,
    settings: ImageLoaderSettings,
}

impl<'a> AssetLoadBuilder<'a> {
    pub fn with_settings(mut self, f: impl FnOnce(&mut ImageLoaderSettings)) -> Self {
        f(&mut self.settings);
        self
    }

    pub fn load<A: Asset>(self, path: impl Into<AssetPath>) -> Handle<A> {
        self.server
            .load_internal::<A>(path.into(), Some(self.settings))
    }
}

#[derive(Default)]
pub struct AssetPlugin;

impl Plugin for AssetPlugin {
    fn build(&self, app: &mut crate::ecs::App) {
        app.init_resource::<AssetServer>()
            .init_asset::<Image>()
            .init_asset::<crate::mesh::Mesh>()
            .init_asset::<crate::mesh::InverseBindposes>()
            .init_asset::<AudioSource>()
            .init_asset::<AnimationClip>()
            .init_asset::<WorldAsset>()
            .init_asset::<crate::anim::AnimationGraph>()
            .init_asset::<crate::render::StandardMaterial>()
            .init_asset::<crate::render::WgslShader>()
            .add_systems(First, flush_asset_server);
    }
}

pub fn flush_asset_server(world: &mut World) {
    if let Some(server) = world.get_resource::<AssetServer>().cloned() {
        server.flush_completed(world);
    }
    Assets::<Image>::drain_events_to_world(world);
    Assets::<crate::mesh::Mesh>::drain_events_to_world(world);
    Assets::<AudioSource>::drain_events_to_world(world);
    Assets::<AnimationClip>::drain_events_to_world(world);
    Assets::<WorldAsset>::drain_events_to_world(world);
    Assets::<crate::render::StandardMaterial>::drain_events_to_world(world);
    Assets::<crate::render::WgslShader>::drain_events_to_world(world);
}
