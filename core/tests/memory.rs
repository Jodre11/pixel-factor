//! Spec section 19: once `enrol` or `verify` returns, no buffer it freed holds
//! a value derived from the taps.
//!
//! The global allocator is replaced by one that inspects each buffer as it is
//! freed, while a call is under way. Built with `harness = false`, so nothing
//! else runs, and no other thread frees memory, during a check.
//!
//! The patterns come from a first, unchecked run with a pepper provider that
//! records its messages. For every prefix of two or more indices: its encoding,
//! and the same indices as a `CellIndex` buffer holds them in memory. Also the
//! stretched value, and the first two snapped points as a `Point` buffer holds
//! them. Single indices, and the revisit flags, are too short to search for
//! without false matches. A buffer the size of Argon2id's working memory must
//! also be all zeros when freed.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::RefCell;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Mutex;

use pixel_factor_core::geometry::Point;
use pixel_factor_core::{
    enrol_deterministic, verify, Error, KdfParams, PepperProvider, Policy, StaticPepper,
    ENC_OFFSETS_LEN,
};

const ASPECT: f64 = 0.75;
const IMAGE: &str = "memory-image";
const SALT: [u8; 16] = *b"0123456789abcdef";
const DOMAIN_OFFSET: &[u8] = b"pfv1/offset\0";
const DOMAIN_FINAL: &[u8] = b"pfv1/final\0";

const MAX_PATTERNS: usize = 64;
const MAX_PATTERN_LEN: usize = 256;

/// What the allocator looks for. Changed only while it is not checking.
struct Patterns {
    count: usize,
    lens: [usize; MAX_PATTERNS],
    bytes: [[u8; MAX_PATTERN_LEN]; MAX_PATTERNS],
    argon2_size: usize,
}

static PATTERNS: Mutex<Patterns> = Mutex::new(Patterns {
    count: 0,
    lens: [0; MAX_PATTERNS],
    bytes: [[0; MAX_PATTERN_LEN]; MAX_PATTERNS],
    argon2_size: 0,
});
static CHECKING: AtomicBool = AtomicBool::new(false);
static LEAKS: AtomicUsize = AtomicUsize::new(0);
static ARGON2_FREES: AtomicUsize = AtomicUsize::new(0);
static ARGON2_UNWIPED: AtomicUsize = AtomicUsize::new(0);

struct Inspecting;

// SAFETY: every call is passed straight to `System`. The only addition reads
// the buffer being freed, which is still allocated and `layout.size()` long.
// Part of it may never have been written (a `Vec`'s unused capacity), which
// Rust counts as uninitialised: there is no sound way to inspect such bytes,
// and this is accepted for a test. The bytes are whatever `System` left there,
// so the worst case is a false alarm from stale memory, never a missed leak.
unsafe impl GlobalAlloc for Inspecting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded unchanged.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: forwarded unchanged.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // A move to a new buffer frees the old one, so it is inspected too.
        if CHECKING.load(Ordering::SeqCst) {
            // SAFETY: `ptr` is live and `layout.size()` long until realloc returns.
            inspect(unsafe { std::slice::from_raw_parts(ptr, layout.size()) });
        }
        // SAFETY: forwarded unchanged.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if CHECKING.load(Ordering::SeqCst) {
            // SAFETY: `ptr` is live and `layout.size()` long until dealloc returns.
            inspect(unsafe { std::slice::from_raw_parts(ptr, layout.size()) });
        }
        // SAFETY: forwarded unchanged.
        unsafe { System.dealloc(ptr, layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Inspecting = Inspecting;

/// Count the patterns found in a buffer being freed. Allocates nothing.
fn inspect(freed: &[u8]) {
    let Ok(patterns) = PATTERNS.lock() else {
        return;
    };
    if freed.len() == patterns.argon2_size {
        ARGON2_FREES.fetch_add(1, Ordering::SeqCst);
        if freed.iter().any(|b| *b != 0) {
            ARGON2_UNWIPED.fetch_add(1, Ordering::SeqCst);
        }
    }
    for (bytes, len) in patterns
        .bytes
        .iter()
        .zip(patterns.lens)
        .take(patterns.count)
    {
        let pattern = &bytes[..len];
        if freed.windows(len).any(|w| w == pattern) {
            LEAKS.fetch_add(1, Ordering::SeqCst);
        }
    }
}

/// Cheap Argon2id settings so the check runs quickly. Not for production.
fn policy() -> Policy {
    Policy {
        kdf: KdfParams {
            m_kib: 256,
            t: 1,
            p: 1,
        },
        ..Policy::standard(ASPECT)
    }
}

fn pepper() -> StaticPepper {
    StaticPepper::new(1, b"test pepper, never use in production".to_vec())
}

/// Six taps with a revisit, so the revisit pattern is exercised too.
fn taps() -> Vec<Point> {
    vec![
        Point::new(0.10, 0.10),
        Point::new(0.80, 0.20),
        Point::new(0.30, 0.60),
        Point::new(0.10, 0.10),
        Point::new(0.55, 0.35),
        Point::new(0.90, 0.70),
    ]
}

/// Records every message, for the unchecked first run.
struct Recording {
    inner: StaticPepper,
    seen: RefCell<Vec<Vec<u8>>>,
}

impl PepperProvider for Recording {
    fn current_version(&self) -> u32 {
        self.inner.current_version()
    }

    fn hmac(&self, version: u32, msg: &[u8]) -> Result<[u8; 32], Error> {
        self.seen.borrow_mut().push(msg.to_vec());
        self.inner.hmac(version, msg)
    }
}

/// Fails the final HMAC, so the error path is checked too.
struct FailingFinal(StaticPepper);

impl PepperProvider for FailingFinal {
    fn current_version(&self) -> u32 {
        self.0.current_version()
    }

    fn hmac(&self, version: u32, msg: &[u8]) -> Result<[u8; 32], Error> {
        if msg.starts_with(DOMAIN_FINAL) {
            return Err(Error::Pepper("refused for the test".to_owned()));
        }
        self.0.hmac(version, msg)
    }
}

/// The patterns a run of `taps()` must never leave in freed memory.
fn patterns_from_messages(messages: &[Vec<u8>]) -> Vec<Vec<u8>> {
    // The context is a 4-byte length, the image id, then r and aspect.
    let skip = DOMAIN_OFFSET.len() + SALT.len() + 4 + IMAGE.len() + 16;
    let mut found = Vec::new();
    for msg in messages {
        if msg.starts_with(DOMAIN_OFFSET) {
            // Drop the count byte: the same indices appear in longer prefixes
            // and in the Argon2id password with other counts.
            let indices = &msg[skip + 1..];
            if indices.len() >= 16 {
                found.push(indices.to_vec());
                // In memory: each i32 in native byte order, q then t.
                let native: Vec<u8> = indices
                    .chunks(4)
                    .flat_map(|c| i32::from_be_bytes(c.try_into().unwrap()).to_ne_bytes())
                    .collect();
                found.push(native);
            }
        } else if let Some(stretched) = msg.strip_prefix(DOMAIN_FINAL) {
            found.push(stretched.to_vec());
        }
    }
    found
}

/// The first two points as a `Point` buffer holds them: x then y, native order.
fn points_pattern(taps: &[Point]) -> Vec<u8> {
    taps[..2]
        .iter()
        .flat_map(|p| [p.x.to_ne_bytes(), p.y.to_ne_bytes()])
        .flatten()
        .collect()
}

fn set_patterns(found: &[Vec<u8>], argon2_size: usize) {
    assert!(found.len() <= MAX_PATTERNS, "too many patterns");
    let mut patterns = PATTERNS.lock().unwrap();
    patterns.count = found.len();
    patterns.argon2_size = argon2_size;
    for (i, p) in found.iter().enumerate() {
        assert!(p.len() <= MAX_PATTERN_LEN, "pattern too long");
        patterns.lens[i] = p.len();
        patterns.bytes[i][..p.len()].copy_from_slice(p);
    }
}

/// Run `call` with the allocator checking.
fn watched<T>(call: impl FnOnce() -> T) -> T {
    LEAKS.store(0, Ordering::SeqCst);
    ARGON2_FREES.store(0, Ordering::SeqCst);
    ARGON2_UNWIPED.store(0, Ordering::SeqCst);
    CHECKING.store(true, Ordering::SeqCst);
    let out = call();
    CHECKING.store(false, Ordering::SeqCst);
    out
}

/// Run `call` with the allocator checking, and report what it found.
fn checked<T>(name: &str, call: impl FnOnce() -> T) -> (T, bool) {
    let out = watched(call);
    let leaks = LEAKS.load(Ordering::SeqCst);
    let frees = ARGON2_FREES.load(Ordering::SeqCst);
    let unwiped = ARGON2_UNWIPED.load(Ordering::SeqCst);
    let ok = leaks == 0 && frees > 0 && unwiped == 0;
    println!(
        "{} {name}: {leaks} buffers with a pattern, {unwiped} of {frees} Argon2id buffers unwiped",
        if ok { "ok  " } else { "FAIL" }
    );
    (out, ok)
}

fn main() {
    let fill = [0x5a; ENC_OFFSETS_LEN];
    let recording = Recording {
        inner: pepper(),
        seen: RefCell::new(Vec::new()),
    };
    let record = enrol_deterministic(&taps(), IMAGE, &policy(), &recording, SALT, fill)
        .unwrap()
        .record;
    let taps = taps();
    let mut found = patterns_from_messages(&recording.seen.borrow());
    // Four prefixes of two to five indices, each in two forms, and one
    // stretched value.
    assert_eq!(found.len(), 9, "unexpected messages from the recording run");
    found.push(points_pattern(&taps));
    set_patterns(&found, policy().kdf.m_kib as usize * 1024);

    // Built before checking starts, so freeing them is not counted.
    let (policy, pepper, failing) = (policy(), pepper(), FailingFinal(pepper()));
    let mut all_ok = true;

    // The check must be able to fail: an unwiped buffer holding a pattern.
    watched(|| drop(found[0].clone()));
    let caught = LEAKS.load(Ordering::SeqCst) == 1;
    println!(
        "{} self-test: an unwiped buffer is caught",
        if caught { "ok  " } else { "FAIL" }
    );
    all_ok &= caught;

    let (enrolled, ok) = checked("enrol", || {
        enrol_deterministic(&taps, IMAGE, &policy, &pepper, SALT, fill)
    });
    all_ok &= ok && enrolled.map(|e| e.record) == Ok(record.clone());

    let (matched, ok) = checked("verify", || verify(&taps, &record, &pepper));
    all_ok &= ok && matched == Ok(true);

    let (failed, ok) = checked("verify, pepper fails", || verify(&taps, &record, &failing));
    all_ok &= ok && matches!(failed, Err(Error::Pepper(_)));

    if !all_ok {
        std::process::exit(1);
    }
}
