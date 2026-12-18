//! `aos-ipc`: Real POSIX `mmap` shared-memory region + cacheline-aligned
//! lock-free SPSC ring buffer with Acquire/Release ordering, supporting
//! zero-copy payload handoff and 1->N fan-out without serialization.

use std::ffi::c_void;
use std::fs::OpenOptions;
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};

use aos_proto::{AosError, FrameHeader};

const PROT_READ: i32 = 0x1;
const PROT_WRITE: i32 = 0x2;
const MAP_SHARED: i32 = 0x01;

#[cfg(target_os = "macos")]
const MAP_ANON: i32 = 0x1000;
#[cfg(target_os = "linux")]
const MAP_ANON: i32 = 0x20;
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
const MAP_ANON: i32 = 0x20;

extern "C" {
    fn mmap(
        addr: *mut c_void,
        length: usize,
        prot: i32,
        flags: i32,
        fd: i32,
        offset: i64,
    ) -> *mut c_void;
    fn munmap(addr: *mut c_void, length: usize) -> i32;
}

const MAP_FAILED: *mut c_void = (-1isize) as *mut c_void;

/// An OS `mmap`-backed shared memory region (anonymous or file-backed for cross-process sharing).
pub struct SharedMemory {
    ptr: *mut u8,
    len: usize,
    backing_path: Option<PathBuf>,
}

unsafe impl Send for SharedMemory {}
unsafe impl Sync for SharedMemory {}

impl SharedMemory {
    /// Allocates an anonymous `MAP_SHARED | MAP_ANON` OS memory region.
    pub fn new_anon(len: usize) -> Result<Self, AosError> {
        let len = len.max(4096);
        let raw = unsafe {
            mmap(
                ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_SHARED | MAP_ANON,
                -1,
                0,
            )
        };
        if raw == MAP_FAILED || raw.is_null() {
            return Err(AosError::Io("mmap(MAP_ANON) failed".into()));
        }
        Ok(Self {
            ptr: raw as *mut u8,
            len,
            backing_path: None,
        })
    }

    /// Creates a file-backed `MAP_SHARED` region usable across separate OS processes.
    pub fn new_file_backed(path: &Path, len: usize) -> Result<Self, AosError> {
        let len = len.max(4096);
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(path)
            .map_err(|e| AosError::Io(format!("open shm backing: {}", e)))?;
        file.set_len(len as u64)
            .map_err(|e| AosError::Io(format!("ftruncate shm backing: {}", e)))?;
        let raw = unsafe {
            mmap(
                ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if raw == MAP_FAILED || raw.is_null() {
            return Err(AosError::Io("mmap(file) failed".into()));
        }
        Ok(Self {
            ptr: raw as *mut u8,
            len,
            backing_path: Some(path.to_path_buf()),
        })
    }

    /// Maps an existing file-backed region in another process or reader.
    pub fn open_file_backed(path: &Path, len: usize) -> Result<Self, AosError> {
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
            .map_err(|e| AosError::Io(format!("open existing shm: {}", e)))?;
        let raw = unsafe {
            mmap(
                ptr::null_mut(),
                len,
                PROT_READ | PROT_WRITE,
                MAP_SHARED,
                file.as_raw_fd(),
                0,
            )
        };
        if raw == MAP_FAILED || raw.is_null() {
            return Err(AosError::Io("mmap(existing) failed".into()));
        }
        Ok(Self {
            ptr: raw as *mut u8,
            len,
            backing_path: None,
        })
    }

    pub fn len(&self) -> usize {
        self.len
    }

    pub fn as_ptr(&self) -> *mut u8 {
        self.ptr
    }

    /// Returns a zero-copy read slice into the shared memory pool.
    ///
    /// # Safety
    /// Caller must ensure no concurrent writer mutates `[offset..offset+len]`.
    pub unsafe fn slice(&self, offset: usize, len: usize) -> &[u8] {
        debug_assert!(offset + len <= self.len);
        std::slice::from_raw_parts(self.ptr.add(offset), len)
    }

    /// Returns a zero-copy mutable slice into the shared memory pool.
    ///
    /// # Safety
    /// Caller must ensure exclusive access to `[offset..offset+len]`.
    pub unsafe fn slice_mut(&self, offset: usize, len: usize) -> &mut [u8] {
        debug_assert!(offset + len <= self.len);
        std::slice::from_raw_parts_mut(self.ptr.add(offset), len)
    }
}

impl Drop for SharedMemory {
    fn drop(&mut self) {
        unsafe {
            munmap(self.ptr as *mut c_void, self.len);
        }
        if let Some(ref p) = self.backing_path {
            let _ = std::fs::remove_file(p);
        }
    }
}

/// Cacheline-aligned SPSC ring control block inside shared memory.
#[repr(C, align(64))]
struct RingControl {
    head: AtomicU64, // written by producer
    _pad0: [u8; 56],
    tail: AtomicU64, // written by consumer
    _pad1: [u8; 56],
    revoked: AtomicU64, // non-zero => channel immediately severed by kernel
    _pad2: [u8; 56],
}

/// Descriptor stored in each ring slot (points into SharedRegion without copying payload).
#[repr(C, align(64))]
#[derive(Clone, Copy)]
pub struct RingSlot {
    pub header: FrameHeader, // 96 bytes
    pub _pad: [u8; 32],      // padded to 128 bytes (2 cachelines)
}

const _: () = assert!(std::mem::size_of::<RingSlot>() == 128);

/// Lock-free zero-copy SPSC ring buffer backed by OS `mmap` shared memory.
/// Layout: [RingControl (192B aligned to 256B)] [RingSlot * capacity] [Zero-Copy Data Pool]
pub struct SharedRing {
    mem: SharedMemory,
    capacity: usize,
    mask: usize,
    slots_offset: usize,
    data_offset: usize,
    data_len: usize,
    write_cursor: AtomicU64,
}

unsafe impl Send for SharedRing {}
unsafe impl Sync for SharedRing {}

impl SharedRing {
    /// Creates an anonymous shared-memory ring with `capacity` (power of 2) slots
    /// and `data_pool_bytes` zero-copy payload pool.
    pub fn new(capacity: usize, data_pool_bytes: usize) -> Result<Self, AosError> {
        assert!(capacity.is_power_of_two() && capacity >= 8);
        let slots_offset = 256;
        let slots_bytes = capacity * std::mem::size_of::<RingSlot>();
        let data_offset = (slots_offset + slots_bytes + 4095) & !4095;
        let total = data_offset + data_pool_bytes.max(4096);
        let mem = SharedMemory::new_anon(total)?;
        Ok(Self::init_from_mem(mem, capacity, slots_offset, data_offset, data_pool_bytes.max(4096)))
    }

    pub fn new_file_backed(
        path: &Path,
        capacity: usize,
        data_pool_bytes: usize,
    ) -> Result<Self, AosError> {
        assert!(capacity.is_power_of_two() && capacity >= 8);
        let slots_offset = 256;
        let slots_bytes = capacity * std::mem::size_of::<RingSlot>();
        let data_offset = (slots_offset + slots_bytes + 4095) & !4095;
        let total = data_offset + data_pool_bytes.max(4096);
        let mem = SharedMemory::new_file_backed(path, total)?;
        Ok(Self::init_from_mem(mem, capacity, slots_offset, data_offset, data_pool_bytes.max(4096)))
    }

    fn init_from_mem(
        mem: SharedMemory,
        capacity: usize,
        slots_offset: usize,
        data_offset: usize,
        data_len: usize,
    ) -> Self {
        unsafe {
            let ctrl = mem.as_ptr() as *mut RingControl;
            (*ctrl).head.store(0, Ordering::Relaxed);
            (*ctrl).tail.store(0, Ordering::Relaxed);
            (*ctrl).revoked.store(0, Ordering::Relaxed);
        }
        Self {
            mem,
            capacity,
            mask: capacity - 1,
            slots_offset,
            data_offset,
            data_len,
            write_cursor: AtomicU64::new(0),
        }
    }

    #[inline]
    fn ctrl(&self) -> &RingControl {
        unsafe { &*(self.mem.as_ptr() as *const RingControl) }
    }

    #[inline]
    fn slot_ptr(&self, idx: usize) -> *mut RingSlot {
        unsafe {
            self.mem
                .as_ptr()
                .add(self.slots_offset + idx * std::mem::size_of::<RingSlot>())
                as *mut RingSlot
        }
    }

    /// Immediately severs this shared-memory channel (called by `cap_revoke`).
    pub fn revoke(&self) {
        self.ctrl().revoked.store(1, Ordering::Release);
    }

    pub fn is_revoked(&self) -> bool {
        self.ctrl().revoked.load(Ordering::Acquire) != 0
    }

    /// Reserves a zero-copy region in the shared pool for writing payload directly in-place.
    /// Returns `(offset_in_pool, mutable_slice)`.
    pub fn alloc_zero_copy(&self, len: usize) -> Result<(u64, &mut [u8]), AosError> {
        if self.is_revoked() {
            return Err(AosError::CapRevoked(0));
        }
        if len > self.data_len {
            return Err(AosError::InvalidFrame(format!(
                "payload {} exceeds pool {}",
                len, self.data_len
            )));
        }
        let aligned = (len + 63) & !63;
        let cur = self.write_cursor.load(Ordering::Relaxed) as usize;
        let off = if cur + aligned <= self.data_len {
            cur
        } else {
            0
        };
        self.write_cursor
            .store((off + aligned) as u64, Ordering::Relaxed);
        let slice = unsafe { self.mem.slice_mut(self.data_offset + off, len) };
        Ok((off as u64, slice))
    }

    /// Publishes a descriptor (header pointing to `payload_off`) into the lock-free ring.
    #[inline]
    pub fn try_push(&self, header: FrameHeader) -> Result<(), AosError> {
        let ctrl = self.ctrl();
        if ctrl.revoked.load(Ordering::Acquire) != 0 {
            return Err(AosError::CapRevoked(header.cap_id));
        }
        let head = ctrl.head.load(Ordering::Relaxed);
        let tail = ctrl.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) as usize >= self.capacity {
            return Err(AosError::Degraded("ring full".into()));
        }
        let idx = (head as usize) & self.mask;
        unsafe {
            ptr::write(
                self.slot_ptr(idx),
                RingSlot {
                    header,
                    _pad: [0u8; 32],
                },
            );
        }
        ctrl.head.store(head.wrapping_add(1), Ordering::Release);
        Ok(())
    }

    /// Consumes the next descriptor from the ring without copying payload bytes.
    #[inline]
    pub fn try_pop(&self) -> Result<Option<(FrameHeader, &[u8])>, AosError> {
        let ctrl = self.ctrl();
        if ctrl.revoked.load(Ordering::Acquire) != 0 {
            return Err(AosError::CapRevoked(0));
        }
        let tail = ctrl.tail.load(Ordering::Relaxed);
        let head = ctrl.head.load(Ordering::Acquire);
        if tail == head {
            return Ok(None);
        }
        let idx = (tail as usize) & self.mask;
        let slot = unsafe { ptr::read(self.slot_ptr(idx)) };
        let off = slot.header.payload_off as usize;
        let len = slot.header.payload_len as usize;
        if off + len > self.data_len {
            return Err(AosError::InvalidFrame("shared pool bounds".into()));
        }
        let payload = unsafe { self.mem.slice(self.data_offset + off, len) };
        ctrl.tail.store(tail.wrapping_add(1), Ordering::Release);
        Ok(Some((slot.header, payload)))
    }

    /// Consumes the next 96-byte descriptor header only (for external shared-pool 1->N fan-out).
    #[inline]
    pub fn try_pop_header(&self) -> Result<Option<FrameHeader>, AosError> {
        let ctrl = self.ctrl();
        if ctrl.revoked.load(Ordering::Acquire) != 0 {
            return Err(AosError::CapRevoked(0));
        }
        let tail = ctrl.tail.load(Ordering::Relaxed);
        let head = ctrl.head.load(Ordering::Acquire);
        if tail == head {
            return Ok(None);
        }
        let idx = (tail as usize) & self.mask;
        let slot = unsafe { ptr::read(self.slot_ptr(idx)) };
        ctrl.tail.store(tail.wrapping_add(1), Ordering::Release);
        Ok(Some(slot.header))
    }

    /// Zero-copy read of a shared broadcast slot by offset and length (for 1->N fan-out).
    #[inline]
    pub fn read_shared_slice(&self, offset: u64, len: usize) -> Result<&[u8], AosError> {
        if self.is_revoked() {
            return Err(AosError::CapRevoked(0));
        }
        let off = offset as usize;
        if off + len > self.data_len {
            return Err(AosError::InvalidFrame("shared slice out of bounds".into()));
        }
        Ok(unsafe { self.mem.slice(self.data_offset + off, len) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aos_proto::flags;

    #[test]
    fn zero_copy_ring_roundtrip_and_revocation() {
        let ring = SharedRing::new(64, 1024 * 1024).unwrap();
        let (off, buf) = ring.alloc_zero_copy(12).unwrap();
        buf.copy_from_slice(b"hello-aos-zc");

        let mut hdr = FrameHeader::new(1, 0, 10, 20, 77, 12);
        hdr.flags = flags::ZERO_COPY_REF;
        hdr.payload_off = off;

        ring.try_push(hdr).unwrap();
        let (got_hdr, got_bytes) = ring.try_pop().unwrap().unwrap();
        assert_eq!(got_hdr.msg_id, 1);
        assert_eq!(got_bytes, b"hello-aos-zc");

        // Revocation severs the channel immediately.
        ring.revoke();
        assert!(matches!(ring.try_push(hdr), Err(AosError::CapRevoked(_))));
        assert!(matches!(ring.try_pop(), Err(AosError::CapRevoked(_))));
    }
}
