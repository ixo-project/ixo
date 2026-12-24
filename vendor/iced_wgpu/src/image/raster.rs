use crate::core::Size;
use crate::core::image;
use crate::graphics;
use crate::image::atlas::{self, Atlas};

use rustc_hash::{FxHashMap, FxHashSet};
use std::sync::{Arc, Weak};

pub type Image = graphics::image::Buffer;

/// Entry in cache corresponding to an image handle
#[derive(Debug)]
pub enum Memory {
    /// Image data on host
    Host(Image),
    /// Storage entry
    Device {
        entry: atlas::Entry,
        bind_group: Option<Arc<wgpu::BindGroup>>,
        allocation: Option<Weak<image::Memory>>,
    },
    Error(image::Error),
}

impl Memory {
    pub fn load(handle: &image::Handle) -> Self {
        match graphics::image::load(handle) {
            Ok(image) => Self::Host(image),
            Err(error) => Self::Error(error),
        }
    }

    pub fn dimensions(&self) -> Size<u32> {
        match self {
            Memory::Host(image) => {
                let (width, height) = image.dimensions();

                Size::new(width, height)
            }
            Memory::Device { entry, .. } => entry.size(),
            Memory::Error(_) => Size::new(1, 1),
        }
    }

    pub fn host(&self) -> Option<Image> {
        match self {
            Memory::Host(image) => Some(image.clone()),
            Memory::Device { .. } | Memory::Error(_) => None,
        }
    }
}

/// Consecutive `trim()` calls an unreferenced entry may miss before eviction.
/// Keeps transient frames (e.g. an async upload finishing right before layout
/// rebuilds) from thrashing while still evicting unused wallpapers promptly even
/// when no new images are uploaded.
const MAX_MISSED_FRAMES: u8 = 3;

#[derive(Debug)]
struct Entry {
    memory: Memory,
    missed_frames: u8,
}

#[derive(Debug, Default)]
pub struct Cache {
    map: FxHashMap<image::Id, Entry>,
    hits: FxHashSet<image::Id>,
}

impl Cache {
    pub fn get_mut(&mut self, handle: &image::Handle) -> Option<&mut Memory> {
        let _ = self.hits.insert(handle.id());

        self.map.get_mut(&handle.id()).map(|entry| {
            entry.missed_frames = 0;
            &mut entry.memory
        })
    }

    pub fn insert(&mut self, handle: &image::Handle, memory: Memory) {
        let _ = self.map.insert(
            handle.id(),
            Entry {
                memory,
                missed_frames: 0,
            },
        );
        let _ = self.hits.insert(handle.id());
    }

    pub fn contains(&self, handle: &image::Handle) -> bool {
        self.map.contains_key(&handle.id())
    }

    pub fn trim(
        &mut self,
        atlas: &mut Atlas,
        on_drop: impl Fn(Arc<wgpu::BindGroup>),
    ) {
        self.trim_with(|entry| atlas.remove(entry), on_drop);
    }

    fn trim_with(
        &mut self,
        mut on_atlas_remove: impl FnMut(&atlas::Entry),
        on_drop: impl Fn(Arc<wgpu::BindGroup>),
    ) {
        if self.map.is_empty() {
            self.hits.clear();
            return;
        }

        let hits = &self.hits;

        self.map.retain(|id, entry| {
            // Retain active allocations
            if let Memory::Device { allocation, .. } = &entry.memory
                && allocation
                    .as_ref()
                    .is_some_and(|allocation| allocation.strong_count() > 0)
            {
                entry.missed_frames = 0;
                return true;
            }

            if hits.contains(id) {
                entry.missed_frames = 0;
                return true;
            }

            entry.missed_frames = entry.missed_frames.saturating_add(1);
            let retain = entry.missed_frames < MAX_MISSED_FRAMES;

            if !retain {
                log::debug!("Dropping image allocation: {id:?}");

                if let Memory::Device {
                    entry: atlas_entry,
                    bind_group,
                    ..
                } = &mut entry.memory
                {
                    if let Some(bind_group) = bind_group.take() {
                        on_drop(bind_group);
                    } else {
                        on_atlas_remove(atlas_entry);
                    }
                }
            }

            retain
        });

        self.hits.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::image::atlas::Allocation;

    fn dummy_device_memory(
        layer: usize,
        allocation: Option<Weak<image::Memory>>,
    ) -> Memory {
        Memory::Device {
            entry: atlas::Entry::Contiguous(Allocation::Full {
                layer,
                size: 1024,
            }),
            bind_group: None,
            allocation,
        }
    }

    #[test]
    fn evicts_unused_entry_even_when_no_new_image_is_inserted() {
        let mut cache = Cache::default();
        let wallpaper = image::Handle::from_rgba(1, 1, vec![1, 2, 3, 4]);
        let icon = image::Handle::from_rgba(1, 1, vec![5, 6, 7, 8]);

        cache.insert(&wallpaper, dummy_device_memory(0, None));
        cache.insert(&icon, dummy_device_memory(1, None));

        let mut removed_layers = Vec::new();
        // Frame 0: both drawn on Startpage
        cache.trim_with(|e| removed_layers.push(e.size().width), |_| {});
        assert!(cache.contains(&wallpaper));
        assert!(cache.contains(&icon));

        // Leave Startpage: only already-cached `icon` is drawn (no `insert()` calls).
        for frame in 1..MAX_MISSED_FRAMES {
            let _ = cache.get_mut(&icon);
            cache.trim_with(|e| removed_layers.push(e.size().width), |_| {});
            assert!(
                cache.contains(&wallpaper),
                "grace window should retain through frame {frame}"
            );
            assert!(cache.contains(&icon));
        }

        let _ = cache.get_mut(&icon);
        cache.trim_with(|e| removed_layers.push(e.size().width), |_| {});
        assert!(
            !cache.contains(&wallpaper),
            "unused wallpaper must be evicted without requiring a new insert"
        );
        assert!(cache.contains(&icon), "active icon must never be evicted");
        assert_eq!(removed_layers.len(), 1);
    }

    #[test]
    fn transient_miss_does_not_thrash_and_resets_on_hit() {
        let mut cache = Cache::default();
        let handle = image::Handle::from_rgba(1, 1, vec![9, 8, 7, 6]);
        cache.insert(&handle, dummy_device_memory(0, None));

        // Initial trim sees insert hit
        cache.trim_with(|_| {}, |_| {});
        // Two missed frames stay within grace window
        for _ in 1..MAX_MISSED_FRAMES {
            cache.trim_with(|_| {}, |_| {});
            assert!(cache.contains(&handle));
        }
        // Hit resets missed_frames counter back to 0
        let _ = cache.get_mut(&handle);
        cache.trim_with(|_| {}, |_| {});
        assert!(cache.contains(&handle));

        // Another 2 missed frames still survive
        for _ in 1..MAX_MISSED_FRAMES {
            cache.trim_with(|_| {}, |_| {});
            assert!(cache.contains(&handle));
        }
    }

    #[test]
    fn active_external_allocation_prevents_eviction_until_dropped() {
        let mut cache = Cache::default();
        let handle = image::Handle::from_rgba(1, 1, vec![4, 3, 2, 1]);
        #[allow(unsafe_code)]
        let alloc = unsafe { image::allocate(&handle, Size::new(1024, 1024)) };

        cache.insert(&handle, dummy_device_memory(0, Some(alloc.downgrade())));

        for _ in 0..10 {
            cache.trim_with(|_| {}, |_| {});
            assert!(cache.contains(&handle));
        }

        drop(alloc);
        for _ in 0..MAX_MISSED_FRAMES {
            cache.trim_with(|_| {}, |_| {});
        }
        assert!(!cache.contains(&handle));
    }
}
