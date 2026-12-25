use crate::probe::DecodedFrame;
use lumen_model::PreviewScale;
use parking_lot::Mutex;
use std::collections::{HashMap, VecDeque};
use uuid::Uuid;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct FrameCacheKey {
    pub asset_id: Uuid,
    pub frame_idx: i64,
    pub scale: PreviewScale,
}

/// Strictly RAM-bounded LRU frame cache (zero mandatory disk cache!).
pub struct FrameCache {
    inner: Mutex<LruInner>,
}

struct LruInner {
    map: HashMap<FrameCacheKey, DecodedFrame>,
    order: VecDeque<FrameCacheKey>,
    current_bytes: usize,
    max_bytes: usize,
}

impl FrameCache {
    pub fn new_mib(max_mib: usize) -> Self {
        Self {
            inner: Mutex::new(LruInner {
                map: HashMap::new(),
                order: VecDeque::new(),
                current_bytes: 0,
                max_bytes: max_mib.max(16) * 1024 * 1024,
            }),
        }
    }

    pub fn set_limit_mib(&self, max_mib: usize) {
        let mut inner = self.inner.lock();
        inner.max_bytes = max_mib.max(16) * 1024 * 1024;
        evict_to_budget(&mut inner);
    }

    pub fn used_mib(&self) -> f32 {
        self.inner.lock().current_bytes as f32 / (1024.0 * 1024.0)
    }

    pub fn max_mib(&self) -> f32 {
        self.inner.lock().max_bytes as f32 / (1024.0 * 1024.0)
    }

    pub fn get(&self, key: &FrameCacheKey) -> Option<DecodedFrame> {
        let mut inner = self.inner.lock();
        let frame = inner.map.get(key)?.clone();
        if let Some(pos) = inner.order.iter().position(|k| k == key) {
            inner.order.remove(pos);
        }
        inner.order.push_back(*key);
        Some(frame)
    }

    pub fn insert(&self, key: FrameCacheKey, frame: DecodedFrame) {
        let mut inner = self.inner.lock();
        let bytes = frame.byte_len();
        if bytes > inner.max_bytes {
            return;
        }
        if let Some(old) = inner.map.remove(&key) {
            inner.current_bytes = inner.current_bytes.saturating_sub(old.byte_len());
            if let Some(pos) = inner.order.iter().position(|k| k == &key) {
                inner.order.remove(pos);
            }
        }
        inner.current_bytes += bytes;
        inner.map.insert(key, frame);
        inner.order.push_back(key);
        evict_to_budget(&mut inner);
    }

    pub fn clear(&self) {
        let mut inner = self.inner.lock();
        inner.map.clear();
        inner.order.clear();
        inner.current_bytes = 0;
    }

    pub fn len(&self) -> usize {
        self.inner.lock().map.len()
    }
}

fn evict_to_budget(inner: &mut LruInner) {
    while inner.current_bytes > inner.max_bytes {
        if let Some(oldest) = inner.order.pop_front() {
            if let Some(frame) = inner.map.remove(&oldest) {
                inner.current_bytes = inner.current_bytes.saturating_sub(frame.byte_len());
            }
        } else {
            break;
        }
    }
}
