//! Hire Tree demo: the story (one job, a tree of 3 parts, fixed-rule checks).
//! Native: used by the `hire-tree-demo` server. Wasm: the same code runs in
//! the browser on the hosted page, through the exports below.

pub mod story;

#[cfg(target_arch = "wasm32")]
mod wasm {
    use crate::story::{self, Behavior};

    fn out(s: String) -> u64 {
        let b = s.into_bytes().into_boxed_slice();
        let len = b.len() as u64;
        let ptr = Box::into_raw(b) as *mut u8 as u64;
        (ptr << 32) | len
    }

    fn beh(n: u32) -> Behavior {
        match n {
            1 => Behavior::Cheat,
            2 => Behavior::Lazy,
            _ => Behavior::Honest,
        }
    }

    /// A buffer of `len` bytes for the page to write into.
    #[no_mangle]
    pub extern "C" fn ht_alloc(len: u32) -> *mut u8 {
        Box::into_raw(vec![0u8; len as usize].into_boxed_slice()) as *mut u8
    }

    /// Free a buffer from `ht_alloc` or a result.
    ///
    /// # Safety
    /// `ptr` and `len` must come from `ht_alloc` or a returned result.
    #[no_mangle]
    pub unsafe extern "C" fn ht_free(ptr: *mut u8, len: u32) {
        drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(
            ptr,
            len as usize,
        )));
    }

    /// The whole job as JSON. Behaviours: 0 honest, 1 cheat, 2 lazy.
    /// Returns `ptr << 32 | len`.
    #[no_mangle]
    pub extern "C" fn ht_story(a: u32, b: u32, h: u32) -> u64 {
        out(story::run(beh(a), beh(b), beh(h)).to_string())
    }

    /// Check a delivery (UTF-8 at `ptr`, `len` bytes) for part 0 A, 1 B, 2 B1.
    ///
    /// # Safety
    /// `ptr`/`len` must be a buffer from `ht_alloc`.
    #[no_mangle]
    pub unsafe extern "C" fn ht_check(part: u32, ptr: *const u8, len: u32) -> u64 {
        let csv = String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len as usize));
        let p = &story::PARTS[(part as usize).min(2)];
        out(story::report_json(&story::check(p, &csv)).to_string())
    }
}
