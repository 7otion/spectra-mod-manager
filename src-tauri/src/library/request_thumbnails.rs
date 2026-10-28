use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::{Hash, Hasher};
use std::io::{self, BufWriter, Cursor, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, UNIX_EPOCH};

use fast_image_resize::{ResizeOptions, Resizer};
use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, ImageReader};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::error::AppError;
use crate::paths::{file_name_string, has_extension};
use crate::time::millis_now;

const THUMBNAILS_EVENT: &str = "library-thumbnails";
const MAX_SIDE: u32 = 150;
const JPEG_QUALITY: u8 = 80;
const EMIT_EVERY: usize = 20;
const EMIT_READY_EVERY: usize = 200;
const SPARE_THREADS: usize = 2;
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(15);
const FINGERPRINT_BYTES: usize = 4096;
const FINGERPRINTS_FORMAT: u32 = 1;
const PARTIAL_EXTENSION: &str = "part";
const STAGING_EXTENSION: &str = "tmp";

#[derive(Deserialize)]
pub struct ThumbnailSource {
    mod_id: i64,
    file: Option<PathBuf>,
    url: Option<String>,
}

#[derive(Serialize)]
struct Thumbnail {
    mod_id: i64,
    #[serde(flatten)]
    cached: CachedThumbnail,
}

#[derive(Clone, Serialize)]
struct CachedThumbnail {
    file: PathBuf,
    width: u32,
    height: u32,
}

type Fingerprints = HashMap<PathBuf, Fingerprint>;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
struct Fingerprint {
    len: u64,
    modified_ns: u64,
    key: String,
}

#[derive(Deserialize)]
struct FingerprintFile {
    format: u32,
    entries: Fingerprints,
}

#[derive(Serialize)]
struct FingerprintFileRef<'a> {
    format: u32,
    entries: &'a Fingerprints,
}

struct Keyed<'a> {
    source: &'a ThumbnailSource,
    key: String,
    fingerprint: Option<Fingerprint>,
}

#[derive(Default)]
pub struct ThumbnailRequests {
    latest: AtomicU64,
    fingerprints: Mutex<HashMap<u32, Arc<Fingerprints>>>,
}

struct ThumbnailJob {
    app: AppHandle,
    request: u64,
    app_id: u32,
    folder: PathBuf,
    fingerprints_file: PathBuf,
}

#[tauri::command(rename_all = "snake_case")]
pub fn request_thumbnails(
    app: AppHandle,
    requests: State<'_, ThumbnailRequests>,
    app_id: u32,
    sources: Vec<ThumbnailSource>,
) -> Result<(), AppError> {
    let thumbnails = app.path().app_cache_dir()?.join("thumbnails");
    let job = ThumbnailJob {
        request: requests.latest.fetch_add(1, Ordering::SeqCst) + 1,
        app_id,
        folder: thumbnails.join(app_id.to_string()),
        fingerprints_file: thumbnails.join(format!("fingerprints-{app_id}.bin")),
        app,
    };
    thread::spawn(move || {
        if let Err(error) = job.run(sources) {
            tracing::warn!("thumbnails stopped: {error}");
        }
    });
    Ok(())
}

impl ThumbnailRequests {
    fn fingerprints(&self, app_id: u32, file: &Path) -> Arc<Fingerprints> {
        self.lock()
            .entry(app_id)
            .or_insert_with(|| Arc::new(FingerprintFile::load(file)))
            .clone()
    }

    fn remember(&self, app_id: u32, file: &Path, fingerprints: Fingerprints) {
        let mut all = self.lock();
        if let Err(error) = FingerprintFile::save(file, &fingerprints) {
            tracing::warn!("couldn't save the cover fingerprints: {error}");
        }
        all.insert(app_id, Arc::new(fingerprints));
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<u32, Arc<Fingerprints>>> {
        self.fingerprints
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl ThumbnailJob {
    fn run(&self, sources: Vec<ThumbnailSource>) -> Result<(), AppError> {
        let started = Instant::now();
        fs::create_dir_all(&self.folder)?;
        let (cached, mut stale) = cached_thumbnails(&self.folder)?;
        let requests = self.app.state::<ThumbnailRequests>();
        let known = requests.fingerprints(self.app_id, &self.fingerprints_file);
        let pool = Self::pool()?;
        let keyed: Vec<Keyed> = pool.install(|| {
            sources
                .par_chunks(EMIT_READY_EVERY)
                .flat_map_iter(|chunk| {
                    let keyed: Vec<Keyed> = chunk
                        .iter()
                        .filter_map(|source| Keyed::of(source, &known))
                        .collect();
                    let ready: Vec<Thumbnail> = keyed
                        .iter()
                        .filter_map(|item| {
                            Some(Thumbnail {
                                mod_id: item.source.mod_id,
                                cached: cached.get(&item.key)?.clone(),
                            })
                        })
                        .collect();
                    emit(&self.app, &ready);
                    keyed
                })
                .collect()
        });

        let fingerprints: Fingerprints = keyed
            .iter()
            .filter_map(|item| {
                let file = item.source.file.clone()?;
                Some((file, item.fingerprint.clone()?))
            })
            .collect();
        if fingerprints != *known {
            requests.remember(self.app_id, &self.fingerprints_file, fingerprints);
        }

        let wanted: HashSet<&str> = keyed.iter().map(|item| item.key.as_str()).collect();
        let missing: Vec<&Keyed> = keyed
            .iter()
            .filter(|item| !cached.contains_key(&item.key))
            .collect();
        for (key, thumbnail) in &cached {
            if !wanted.contains(key.as_str()) {
                stale.push(thumbnail.file.clone());
            }
        }
        if !stale.is_empty()
            && let Err(error) = trash_stale(&self.folder, &stale)
        {
            tracing::warn!("couldn't move stale thumbnails to the Recycle Bin: {error}");
        }

        let client = reqwest::Client::builder()
            .timeout(DOWNLOAD_TIMEOUT)
            .build()?;
        pool.install(|| {
            missing.par_chunks(EMIT_EVERY).for_each(|chunk| {
                let mut made = Vec::with_capacity(chunk.len());
                for item in chunk {
                    if !self.is_current() {
                        return;
                    }
                    match source_bytes(&client, item.source).and_then(|bytes| {
                        write_thumbnail(&bytes, &self.folder, &item.key, self.request)
                    }) {
                        Ok(cached) => made.push(Thumbnail {
                            mod_id: item.source.mod_id,
                            cached,
                        }),
                        Err(error) => {
                            tracing::debug!(mod_id = item.source.mod_id, "no thumbnail: {error}")
                        }
                    }
                }
                emit(&self.app, &made);
            });
        });
        tracing::info!(
            ready = keyed.len() - missing.len(),
            made = missing.len(),
            elapsed_ms = started.elapsed().as_millis() as u64,
            "thumbnails done"
        );
        Ok(())
    }

    fn is_current(&self) -> bool {
        self.app
            .state::<ThumbnailRequests>()
            .latest
            .load(Ordering::SeqCst)
            == self.request
    }

    fn pool() -> Result<rayon::ThreadPool, AppError> {
        let threads = thread::available_parallelism()
            .map_or(1, |count| count.get().saturating_sub(SPARE_THREADS))
            .max(1);
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .map_err(|error| AppError::Custom(error.to_string()))
    }
}

impl<'a> Keyed<'a> {
    fn of(source: &'a ThumbnailSource, known: &Fingerprints) -> Option<Self> {
        if let Some(file) = &source.file
            && let Some(fingerprint) = Fingerprint::of(file, known.get(file))
        {
            return Some(Self {
                source,
                key: fingerprint.key.clone(),
                fingerprint: Some(fingerprint),
            });
        }
        let url = source.url.as_ref()?;
        let mut hasher = DefaultHasher::new();
        MAX_SIDE.hash(&mut hasher);
        url.hash(&mut hasher);
        Some(Self {
            source,
            key: format!("{:016x}", hasher.finish()),
            fingerprint: None,
        })
    }
}

impl Fingerprint {
    fn of(file: &Path, known: Option<&Fingerprint>) -> Option<Self> {
        let metadata = fs::metadata(file).ok()?;
        let len = metadata.len();
        let modified_ns = metadata
            .modified()
            .ok()
            .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |duration| duration.as_nanos() as u64);
        if let Some(known) =
            known.filter(|known| known.len == len && known.modified_ns == modified_ns)
        {
            return Some(known.clone());
        }
        let head = Self::head(file).ok()?;
        let mut hasher = DefaultHasher::new();
        MAX_SIDE.hash(&mut hasher);
        file.hash(&mut hasher);
        len.hash(&mut hasher);
        head.hash(&mut hasher);
        Some(Self {
            len,
            modified_ns,
            key: format!("{:016x}", hasher.finish()),
        })
    }

    fn head(file: &Path) -> io::Result<Vec<u8>> {
        let mut head = Vec::with_capacity(FINGERPRINT_BYTES);
        fs::File::open(file)?
            .take(FINGERPRINT_BYTES as u64)
            .read_to_end(&mut head)?;
        Ok(head)
    }
}

impl FingerprintFile {
    fn load(file: &Path) -> Fingerprints {
        let Ok(bytes) = fs::read(file) else {
            return HashMap::new();
        };
        match rmp_serde::from_slice::<FingerprintFile>(&bytes) {
            Ok(saved) if saved.format == FINGERPRINTS_FORMAT => saved.entries,
            _ => HashMap::new(),
        }
    }

    fn save(file: &Path, entries: &Fingerprints) -> Result<(), AppError> {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent)?;
        }
        let staging = file.with_extension(STAGING_EXTENSION);
        let mut writer = BufWriter::new(fs::File::create(&staging)?);
        rmp_serde::encode::write(
            &mut writer,
            &FingerprintFileRef {
                format: FINGERPRINTS_FORMAT,
                entries,
            },
        )?;
        writer.flush()?;
        drop(writer);
        fs::rename(&staging, file)?;
        Ok(())
    }
}

fn cached_thumbnails(
    folder: &Path,
) -> Result<(HashMap<String, CachedThumbnail>, Vec<PathBuf>), AppError> {
    let mut cached = HashMap::new();
    let mut unreadable = Vec::new();
    for entry in fs::read_dir(folder)? {
        let file = entry?.path();
        if has_extension(&file, PARTIAL_EXTENSION) {
            continue;
        }
        match parse_thumbnail_name(&file_name_string(&file)) {
            Some((key, width, height)) => {
                cached.insert(
                    key,
                    CachedThumbnail {
                        file,
                        width,
                        height,
                    },
                );
            }
            None => unreadable.push(file),
        }
    }
    Ok((cached, unreadable))
}

fn parse_thumbnail_name(name: &str) -> Option<(String, u32, u32)> {
    let (key, size) = name.strip_suffix(".jpg")?.rsplit_once('-')?;
    let (width, height) = size.split_once('x')?;
    Some((key.to_owned(), width.parse().ok()?, height.parse().ok()?))
}

fn trash_stale(folder: &Path, stale: &[PathBuf]) -> Result<(), AppError> {
    let bin = folder.join(format!("stale-{}", millis_now()));
    fs::create_dir_all(&bin)?;
    for file in stale {
        if let Some(name) = file.file_name() {
            fs::rename(file, bin.join(name))?;
        }
    }
    trash::delete(&bin)?;
    Ok(())
}

fn source_bytes(client: &reqwest::Client, source: &ThumbnailSource) -> Result<Vec<u8>, AppError> {
    if let Some(file) = source.file.as_ref().filter(|file| file.is_file()) {
        return Ok(fs::read(file)?);
    }
    let url = source
        .url
        .as_ref()
        .ok_or_else(|| AppError::Custom("no cover source".to_owned()))?;
    tauri::async_runtime::block_on(async {
        let response = client.get(url).send().await?.error_for_status()?;
        Ok(response.bytes().await?.to_vec())
    })
}

fn write_thumbnail(
    bytes: &[u8],
    folder: &Path,
    key: &str,
    request: u64,
) -> Result<CachedThumbnail, AppError> {
    let image = ImageReader::new(Cursor::new(bytes))
        .with_guessed_format()?
        .decode()?;
    let scale = (f64::from(MAX_SIDE) / f64::from(image.width().max(image.height()))).min(1.0);
    let width = ((f64::from(image.width()) * scale).round() as u32).max(1);
    let height = ((f64::from(image.height()) * scale).round() as u32).max(1);
    let mut thumbnail = DynamicImage::new(width, height, image.color());
    Resizer::new()
        .resize(
            &image,
            &mut thumbnail,
            &ResizeOptions::new().use_alpha(false),
        )
        .map_err(|error| AppError::Custom(error.to_string()))?;

    let partial = folder.join(format!("{key}.{request}.{PARTIAL_EXTENSION}"));
    JpegEncoder::new_with_quality(BufWriter::new(fs::File::create(&partial)?), JPEG_QUALITY)
        .write_image(
            thumbnail.to_rgb8().as_raw(),
            width,
            height,
            ExtendedColorType::Rgb8,
        )?;
    let file = folder.join(format!("{key}-{width}x{height}.jpg"));
    fs::rename(&partial, &file)?;
    Ok(CachedThumbnail {
        file,
        width,
        height,
    })
}

fn emit(app: &AppHandle, thumbnails: &[Thumbnail]) {
    if thumbnails.is_empty() {
        return;
    }
    if let Err(error) = app.emit(THUMBNAILS_EVENT, thumbnails) {
        tracing::warn!("couldn't report thumbnails: {error}");
    }
}
