/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Persistent, disposable copies of decoded PVRTC textures.

use std::collections::HashMap;
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

const DIRECTORY: &str = "touchHLE_pvrtc_cache";
const MAX_FILES: usize = 8192;
const BUDGET: u64 = if cfg!(target_os = "android") {
    1536
} else {
    2048
} * 1024
    * 1024;

struct Entry {
    bytes: u64,
    last_used: SystemTime,
}

struct DiskCache {
    root: PathBuf,
    // Keep the OS lock for the life of the inventory. Another process using
    // this root can still decode textures without the optional disk cache.
    _lock: File,
    entries: HashMap<String, Entry>,
    budget: u64,
    bytes: u64,
}

static CACHE: OnceLock<Option<Mutex<DiskCache>>> = OnceLock::new();

fn cache() -> Option<&'static Mutex<DiskCache>> {
    CACHE
        .get_or_init(|| {
            let root = crate::paths::user_data_base_path().join(DIRECTORY);
            match DiskCache::open(root, BUDGET) {
                Ok(cache) => Some(Mutex::new(cache)),
                Err(error) => {
                    log!("PVRTC disk cache unavailable: {error}");
                    None
                }
            }
        })
        .as_ref()
}

pub(crate) fn maintain_existing() {
    if crate::paths::user_data_base_path().join(DIRECTORY).exists() {
        let _ = cache();
    }
}

fn filename(key: u64, is_2bit: bool, opaque: bool, width: u32, height: u32) -> String {
    let bits = if is_2bit { 2 } else { 4 };
    let alpha = if opaque { 'o' } else { 'a' };
    format!("{key:016x}-{bits}{alpha}-{width}x{height}.rgba")
}

fn entry_size(name: &str) -> Option<(u64, bool)> {
    let (stem, extension) = name.rsplit_once('.')?;
    let temporary = match extension {
        "rgba" => false,
        "tmp" => true,
        _ => return None,
    };
    let (hash, layout) = stem.split_once('-')?;
    let (format, dimensions) = layout.split_once('-')?;
    if hash.len() != 16
        || !hash
            .bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
        || !matches!(format, "2a" | "2o" | "4a" | "4o")
    {
        return None;
    }
    let (w, h) = dimensions.split_once('x')?;
    let width: u32 = w.parse().ok()?;
    let height: u32 = h.parse().ok()?;
    if width == 0 || height == 0 || w != width.to_string() || h != height.to_string() {
        return None;
    }
    Some((
        u64::from(width)
            .checked_mul(u64::from(height))?
            .checked_mul(4)?,
        temporary,
    ))
}

fn linked(metadata: &Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Also reject junctions and other directory reparse points.
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

// Open the entry once, without following reparse points. Validate the actual
// handle before reading from it. A miss still goes to the original decoder.
#[cfg(all(windows, target_arch = "x86_64"))]
fn read_level(path: &std::path::Path, size: u64) -> io::Result<Vec<u32>> {
    use std::os::windows::fs::OpenOptionsExt;
    const FILE_FLAG_OPEN_REPARSE_POINT: u32 = 0x0020_0000;
    let mut file = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)?;
    let meta = file.metadata()?;
    if linked(&meta) || !meta.is_file() || meta.len() != size || size % 4 != 0 || size > BUDGET {
        return Err(io::Error::other("invalid cached texture"));
    }
    let mut pixels = vec![0u32; size as usize / 4];
    // Win64 is little endian, matching the on-disk words. Read straight
    // into the allocation that will be retained for the texture upload.
    // SAFETY: u32 has no padding and all bit patterns are valid. The
    // initialized allocation stays exclusively borrowed until read_exact ends.
    let bytes = unsafe {
        std::slice::from_raw_parts_mut(pixels.as_mut_ptr().cast::<u8>(), size as usize)
    };
    file.read_exact(bytes)?;
    Ok(pixels)
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
#[test]
fn loading_chain_tests_read_level_checks_actual_size() {
    let path = std::env::temp_dir().join(format!("ds-pv-level-{}", std::process::id()));
    let mut f = OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
    f.write_all(&[4, 3, 2, 1, 255, 255, 255, 255]).unwrap();
    drop(f);
    let exact = read_level(&path, 8);
    let mismatch = read_level(&path, 4);
    fs::remove_file(&path).unwrap();
    assert_eq!(exact.unwrap(), [0x0102_0304, u32::MAX]);
    assert!(mismatch.is_err());
}

fn write_pixels(file: &mut impl Write, pixels: &[u32]) -> io::Result<()> {
    #[cfg(all(windows, target_arch = "x86_64"))]
    if crate::ds_pc_chapter_load::active() {
        return write_native_words(file, pixels);
    }
    let mut buffer = Vec::with_capacity(std::mem::size_of_val(pixels));
    for pixel in pixels {
        buffer.extend_from_slice(&pixel.to_le_bytes());
    }
    file.write_all(&buffer)
}

#[cfg(all(windows, target_arch = "x86_64"))]
fn write_native_words(file: &mut impl Write, pixels: &[u32]) -> io::Result<()> {
    // SAFETY: a shared byte view of initialized, padding-free u32 pixels
    // is valid for the duration of this synchronous little-endian write.
    let bytes = unsafe {
        std::slice::from_raw_parts(pixels.as_ptr().cast::<u8>(), std::mem::size_of_val(pixels))
    };
    file.write_all(bytes)
}

#[cfg(all(test, windows, target_arch = "x86_64"))]
#[test]
fn loading_chain_tests_disk_round_trip_retains_all_components() {
    let path = std::env::temp_dir().join(format!("ds-pv-rgba-{}", std::process::id()));
    let pixels: Vec<_> = (0..=65536u32).map(|i| i.wrapping_mul(0x1155_98bf)).collect();
    let mut f = OpenOptions::new().create_new(true).write(true).open(&path).unwrap();
    write_native_words(&mut f, &pixels).unwrap();
    drop(f);
    let bytes = fs::read(&path).unwrap();
    let result = read_level(&path, bytes.len() as u64);
    fs::remove_file(&path).unwrap();
    assert_eq!(bytes, pixels.iter().flat_map(|p| p.to_le_bytes()).collect::<Vec<_>>());
    assert_eq!(result.unwrap(), pixels);
}

impl DiskCache {
    fn open(root: PathBuf, budget: u64) -> io::Result<Self> {
        fs::create_dir_all(&root)?;
        let root_metadata = fs::symlink_metadata(&root)?;
        if linked(&root_metadata) || !root_metadata.is_dir() {
            return Err(io::Error::other("unexpected PVRTC cache directory"));
        }
        let lock_path = root.join(".pvrtc-cache-lock");
        if let Ok(metadata) = fs::symlink_metadata(&lock_path) {
            if linked(&metadata) || !metadata.is_file() {
                return Err(io::Error::other("unexpected PVRTC cache lock"));
            }
        }
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(lock_path)?;
        lock.try_lock().map_err(io::Error::other)?;
        let mut cache = Self {
            root,
            _lock: lock,
            entries: HashMap::new(),
            budget,
            bytes: 0,
        };
        let mut removed = 0;
        for item in fs::read_dir(&cache.root)? {
            let item = item?;
            let Ok(name) = item.file_name().into_string() else {
                continue;
            };
            let Some((expected, temporary)) = entry_size(&name) else {
                continue;
            };
            let Ok(metadata) = fs::symlink_metadata(item.path()) else {
                continue;
            };
            if linked(&metadata) || !metadata.is_file() {
                continue;
            }
            let bytes = metadata.len();
            if temporary || bytes != expected {
                fs::remove_file(item.path())?;
                removed += bytes;
                continue;
            }
            let modified = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            cache.bytes += bytes;
            cache.entries.insert(
                name,
                Entry {
                    bytes,
                    last_used: modified,
                },
            );
        }
        removed += cache.trim(0, 0)?;
        if removed != 0 {
            log!("PVRTC disk cache: reclaimed {removed} bytes (limit {budget} bytes)");
        }
        Ok(cache)
    }

    fn trim(&mut self, incoming: u64, incoming_files: usize) -> io::Result<u64> {
        let mut count = self.entries.len();
        if self.bytes + incoming <= self.budget && count + incoming_files <= MAX_FILES {
            return Ok(0);
        }
        let mut oldest: Vec<_> = self
            .entries
            .iter()
            .map(|(name, entry)| (entry.last_used, name.clone(), entry.bytes))
            .collect();
        oldest.sort_unstable();
        let mut removed = 0;
        for (_, name, size) in oldest {
            match fs::remove_file(self.root.join(&name)) {
                Ok(()) => removed += size,
                Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                Err(error) => return Err(error),
            }
            self.entries.remove(&name);
            self.bytes -= size;
            count -= 1;
            if self.bytes + incoming <= self.budget && count + incoming_files <= MAX_FILES {
                break;
            }
        }
        Ok(removed)
    }

    fn load(&mut self, name: &str) -> Option<Vec<u32>> {
        let entry = self.entries.get_mut(name)?;
        let path = self.root.join(name);
        #[cfg(all(windows, target_arch = "x86_64"))]
        if crate::ds_pc_chapter_load::active() {
            let pixels = read_level(&path, entry.bytes).ok()?;
            entry.last_used = SystemTime::now();
            return Some(pixels);
        }
        let metadata = fs::symlink_metadata(&path).ok()?;
        if linked(&metadata) || !metadata.is_file() || metadata.len() != entry.bytes {
            return None;
        }
        let mut bytes = Vec::with_capacity(entry.bytes as usize);
        File::open(&path)
            .ok()?
            .take(entry.bytes)
            .read_to_end(&mut bytes)
            .ok()?;
        if bytes.len() as u64 != entry.bytes {
            return None;
        }
        entry.last_used = SystemTime::now();
        Some(
            bytes
                .chunks_exact(4)
                .map(|chunk| u32::from_le_bytes(chunk.try_into().unwrap()))
                .collect(),
        )
    }

    fn store(&mut self, name: String, pixels: &[u32]) -> io::Result<()> {
        let bytes = pixels.len() as u64 * 4;
        if bytes == 0 || bytes > self.budget || entry_size(&name) != Some((bytes, false)) {
            return Ok(());
        }
        let path = self.root.join(&name);
        if self.entries.contains_key(&name) {
            match fs::symlink_metadata(&path) {
                Ok(metadata) if !linked(&metadata) && metadata.is_file() => {
                    if metadata.len() == bytes {
                        return Ok(());
                    }
                    fs::remove_file(&path)?;
                }
                Err(error) if error.kind() == io::ErrorKind::NotFound => (),
                Ok(_) => return Ok(()),
                Err(error) => return Err(error),
            }
            self.bytes -= self.entries.remove(&name).unwrap().bytes;
        } else if fs::symlink_metadata(&path).is_ok() {
            return Ok(());
        }
        self.trim(bytes, 1)?;
        let tmp = path.with_extension("tmp");
        let mut file = OpenOptions::new().write(true).create_new(true).open(&tmp)?;
        let written = write_pixels(&mut file, pixels);
        drop(file);
        let result = written.and_then(|_| fs::rename(&tmp, &path));
        if result.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        result?;
        self.bytes += bytes;
        let now = SystemTime::now();
        self.entries.insert(
            name,
            Entry {
                bytes,
                last_used: now,
            },
        );
        Ok(())
    }
}

pub(super) fn load(
    key: u64,
    is_2bit: bool,
    opaque: bool,
    width: u32,
    height: u32,
) -> Option<Vec<u32>> {
    #[cfg(all(windows, feature = "r8-frame-costs"))]
    let _pvcacheread = crate::ds_swap_trace::costs::start(
        crate::ds_swap_trace::costs::Kind::PvCacheRead, width,
    );
    cache()?
        .lock()
        .ok()?
        .load(&filename(key, is_2bit, opaque, width, height))
}

pub(super) fn store(
    key: u64,
    is_2bit: bool,
    opaque: bool,
    width: u32,
    height: u32,
    pixels: &[u32],
) {
    #[cfg(all(windows, feature = "r8-frame-costs"))]
    let _pvcachewrite = crate::ds_swap_trace::costs::start(
        crate::ds_swap_trace::costs::Kind::PvCacheWrite, width,
    );
    if let Some(mut cache) = cache().and_then(|cache| cache.lock().ok()) {
        let _ = cache.store(filename(key, is_2bit, opaque, width, height), pixels);
    }
}
