//! Which save the game read last. The game reaches its saves through a table of
//! methods; four of them are looked at on their way (as VC Network does in
//! xgamesave.rs, and both can be in the table). Each call goes on with what it came
//! with. Only in the answer for the load menu's list a save's name is changed (names.rs).

use std::collections::HashMap;
use std::ffi::{CStr, c_char, c_void};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};

use windows_sys::Win32::System::Diagnostics::Debug::WriteProcessMemory;
use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
use windows_sys::Win32::System::Threading::GetCurrentProcess;

use crate::title;

/// Smaller reads are only a save's name for the menu.
const LOAD_BYTES: usize = 64 << 10;
const LIST: usize = 14;
const CREATE_CONTAINER: usize = 16;
const READ_BLOBS: usize = 20;
const READ_ASYNC: usize = 21;
const READ_RESULT: usize = 22;

/// One part of a save as the system gives it (XGameSaveBlob).
#[repr(C)]
struct Part {
    name: *const c_char,
    size: u32,
    data: *mut u8,
}

#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);
const PROVIDER: Guid = Guid(0x704c_3f58, 0xe629, 0x4cc2, [0xb1, 0x97, 0x30, 0x51, 0x1b, 0x99, 0x6f, 0xe2]);
const IID: Guid = Guid(0x1bff_f3af, 0xf14a, 0x40a3, [0x8e, 0x35, 0x9a, 0xda, 0x90, 0x65, 0x93, 0xf9]);

static ORIGINALS: [AtomicUsize; 23] = [const { AtomicUsize::new(0) }; 23];
/// Container handle -> its save; read under way -> its container.
static NAMES: Mutex<Option<(HashMap<usize, u32>, HashMap<usize, usize>)>> = Mutex::new(None);
static LISTS: AtomicU32 = AtomicU32::new(0);
static LOADS: AtomicU32 = AtomicU32::new(0);
static LAST: AtomicU32 = AtomicU32::new(crate::spot::NO_SLOT);

/// How many saves were read, and which was the last.
pub fn last() -> (u32, u32) {
    let n = LOADS.load(Ordering::Acquire);
    (n, LAST.load(Ordering::Acquire))
}

fn names<T>(f: impl FnOnce(&mut HashMap<usize, u32>, &mut HashMap<usize, usize>) -> T) -> T {
    let mut g = NAMES.lock().unwrap_or_else(|e| e.into_inner());
    let (a, b) = g.get_or_insert_default();
    f(a, b)
}

fn read_whole(container: usize, size: usize) {
    if size >= LOAD_BYTES
        && let Some(slot) = names(|c, _| c.get(&container).copied())
    {
        LAST.store(slot, Ordering::Release);
        LOADS.fetch_add(1, Ordering::AcqRel);
    }
}

/// Puts `to` in the slot at `at`; the old value. Other mods write to the same table in
/// the same moment (VC Network, Chapter 1 Forever). Each makes the page writable, writes
/// and locks it again, and one locked it just before this mod's write: the game stopped
/// at its start (2026-12-26, title::swap_slot's store). So the write goes through the
/// system, which says no instead of stopping the game, and the page is left writable,
/// so that this mod never locks it under another.
///
/// # Safety
/// `at` is a method table entry whose callers take `to`'s signature.
unsafe fn put(at: usize, to: usize) -> Option<usize> {
    for _ in 0..50 {
        let mut old = 0u32;
        // SAFETY: our own process; `at` was found readable, and `to` outlives the call.
        unsafe {
            VirtualProtect(at as *const c_void, 8, PAGE_READWRITE, &mut old);
            let was = (at as *const usize).read_volatile();
            if WriteProcessMemory(GetCurrentProcess(), at as *const c_void, (&raw const to).cast(), 8, std::ptr::null_mut()) != 0 {
                return Some(was);
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    None
}

pub fn install(base: usize) -> Result<(), String> {
    let dll = "api-ms-win-core-libraryloader-l1-2-0.dll";
    let import = |f: &str| title::import_slot(base, dll, f).and_then(|s| title::bound(base, s, 60)).ok_or(format!("no {f}"));
    let (load, proc) = (import("LoadLibraryExA")?, import("GetProcAddress")?);
    // SAFETY: the loader's functions as the title has them bound, called as the
    // title calls them; the object is a COM one whose slots have the signatures below.
    unsafe {
        let load: unsafe extern "win64" fn(*const c_char, *mut c_void, u32) -> *mut c_void = std::mem::transmute(load);
        let proc: unsafe extern "win64" fn(*mut c_void, *const c_char) -> *mut c_void = std::mem::transmute(proc);
        let runtime = load(c"xgameruntime.dll".as_ptr(), std::ptr::null_mut(), 0);
        if runtime.is_null() {
            return Err("no xgameruntime.dll".into());
        }
        let query = proc(runtime, c"QueryApiImpl".as_ptr());
        if query.is_null() {
            return Err("no QueryApiImpl".into());
        }
        let query: unsafe extern "win64" fn(*const Guid, *const Guid, *mut *mut c_void) -> i32 = std::mem::transmute(query);
        let mut object: *mut c_void = std::ptr::null_mut();
        if query(&PROVIDER, &IID, &mut object) < 0 || object.is_null() {
            object = std::ptr::null_mut();
            if query(&PROVIDER, &PROVIDER, &mut object) < 0 || object.is_null() {
                return Err("no object for the saves".into());
            }
        }
        let table = *(object as *const *mut usize);
        for (slot, to) in [
            (LIST, list as *const () as usize),
            (CREATE_CONTAINER, create_container as *const () as usize),
            (READ_BLOBS, read_blobs as *const () as usize),
            (READ_ASYNC, read_async as *const () as usize),
            (READ_RESULT, read_result as *const () as usize),
        ] {
            let at = table.add(slot);
            if !title::readable(at as usize, 8) {
                return Err("the table of the saves can't be read".into());
            }
            // Known before the first call can come through.
            ORIGINALS[slot].store(at.read_volatile(), Ordering::Release);
            let was = put(at as usize, to).ok_or("the table of the saves can't be written")?;
            ORIGINALS[slot].store(was, Ordering::Release);
        }
    }
    Ok(())
}

fn original(slot: usize) -> usize {
    ORIGINALS[slot].load(Ordering::Acquire)
}

/// The game asks which saves there are: told in the log, to see when it does.
unsafe extern "win64" fn list(this: *mut c_void, provider: *mut c_void, context: *mut c_void, each: *mut c_void) -> i32 {
    type F = unsafe extern "win64" fn(*mut c_void, *mut c_void, *mut c_void, *mut c_void) -> i32;
    let n = LISTS.fetch_add(1, Ordering::Relaxed);
    if n < 20 {
        crate::host::log(&format!("SAVE the game asks which saves there are, time {}", n + 1));
    }
    // SAFETY: the method that was there.
    unsafe { std::mem::transmute::<usize, F>(original(LIST))(this, provider, context, each) }
}

unsafe extern "win64" fn create_container(this: *mut c_void, provider: *mut c_void, name: *const c_char, out: *mut *mut c_void) -> i32 {
    type F = unsafe extern "win64" fn(*mut c_void, *mut c_void, *const c_char, *mut *mut c_void) -> i32;
    // SAFETY: the method that was there.
    let hr = unsafe { std::mem::transmute::<usize, F>(original(CREATE_CONTAINER))(this, provider, name, out) };
    if hr >= 0 && !out.is_null() && !name.is_null() {
        // SAFETY: the game's name ends in NUL; the handle was just written.
        let (slot, handle) = unsafe { (crate::spot::slot_of(&CStr::from_ptr(name).to_string_lossy()), *out as usize) };
        // A handle is used again for another container: the old name goes.
        names(|c, _| c.insert(handle, slot));
    }
    hr
}

unsafe extern "win64" fn read_blobs(this: *mut c_void, container: *mut c_void, blobs: *const *const c_char, count: *mut u32, size: usize, out: *mut u8) -> i32 {
    type F = unsafe extern "win64" fn(*mut c_void, *mut c_void, *const *const c_char, *mut u32, usize, *mut u8) -> i32;
    // SAFETY: the method that was there.
    let hr = unsafe { std::mem::transmute::<usize, F>(original(READ_BLOBS))(this, container, blobs, count, size, out) };
    if hr >= 0 {
        read_whole(container as usize, size);
        // One part asked for, and a small one: a row of the menu's list.
        // SAFETY: the method went well, so `out` holds the `count` parts it tells of, in `size` bytes.
        unsafe {
            if size < LOAD_BYTES
                && size >= size_of::<Part>()
                && !out.is_null()
                && !count.is_null()
                && *count == 1
                && let part = out.cast::<Part>().read_unaligned()
                && part.size as usize == crate::names::PART
                && (part.data as usize).checked_sub(out as usize).is_some_and(|at| at >= size_of::<Part>() && at + crate::names::PART <= size)
                && let Some(slot) = names(|c, _| c.get(&(container as usize)).copied())
            {
                crate::names::shown(slot, std::slice::from_raw_parts_mut(part.data, crate::names::PART));
            }
        }
    }
    hr
}

unsafe extern "win64" fn read_async(this: *mut c_void, container: *mut c_void, blobs: *const *const c_char, count: u32, block: *mut c_void) -> i32 {
    type F = unsafe extern "win64" fn(*mut c_void, *mut c_void, *const *const c_char, u32, *mut c_void) -> i32;
    names(|_, r| r.insert(block as usize, container as usize));
    // SAFETY: the method that was there.
    unsafe { std::mem::transmute::<usize, F>(original(READ_ASYNC))(this, container, blobs, count, block) }
}

unsafe extern "win64" fn read_result(this: *mut c_void, block: *mut c_void, size: usize, out: *mut u8, count: *mut u32) -> i32 {
    type F = unsafe extern "win64" fn(*mut c_void, *mut c_void, usize, *mut u8, *mut u32) -> i32;
    // SAFETY: the method that was there.
    let hr = unsafe { std::mem::transmute::<usize, F>(original(READ_RESULT))(this, block, size, out, count) };
    let container = names(|_, r| r.remove(&(block as usize)));
    if hr >= 0
        && let Some(c) = container
    {
        read_whole(c, size);
    }
    hr
}

#[cfg(test)]
mod tests {
    use super::*;

    static MADE: Mutex<Vec<u8>> = Mutex::new(Vec::new());

    /// As the system answers: the parts' heads first, then their names and bytes.
    unsafe extern "win64" fn answers(_: *mut c_void, _: *mut c_void, _: *const *const c_char, count: *mut u32, size: usize, out: *mut u8) -> i32 {
        let part = MADE.lock().unwrap();
        assert!(size >= 32 + part.len());
        // SAFETY: the test's own buffer, long enough.
        unsafe {
            out.add(24).copy_from(c"1".as_ptr().cast(), 2);
            out.add(32).copy_from(part.as_ptr(), part.len());
            out.cast::<Part>().write_unaligned(Part { name: out.add(24).cast(), size: part.len() as u32, data: out.add(32) });
            *count = 1;
        }
        0
    }

    fn ask(container: usize) -> Vec<u8> {
        let mut out = vec![0u64; 60];
        let mut count = 1;
        // SAFETY: `answers` takes no more than these.
        let hr = unsafe { read_blobs(std::ptr::null_mut(), container as *mut c_void, std::ptr::null(), &mut count, 480, out.as_mut_ptr().cast()) };
        assert_eq!(hr, 0);
        // SAFETY: the buffer just filled.
        unsafe { std::slice::from_raw_parts(out.as_ptr().cast::<u8>().add(32), MADE.lock().unwrap().len()).to_vec() }
    }

    /// The menu's list, through the method the game calls.
    #[test]
    fn a_row_gets_its_name() {
        ORIGINALS[READ_BLOBS].store(answers as *const () as usize, Ordering::Release);
        names(|c, _| (c.insert(70, 7), c.insert(150, 15)));
        let real = crate::names::made_like("Honest Abe", 0x85ec_6400, 77, u32::MAX);
        MADE.lock().unwrap().clone_from(&real);
        // Not in a game this mod is on in: as it is.
        assert_eq!(ask(70), real);
        crate::names::rests(true);
        assert_eq!(ask(99), real, "a container nobody knows");
        let new = ask(70);
        assert_ne!(new, real);
        assert_eq!(new[0x18..0x1c], 0x85ec_0000u32.to_le_bytes());
        // Later too, and never a part of another size.
        crate::names::rests(false);
        assert_eq!(ask(70), new);
        MADE.lock().unwrap().truncate(100);
        assert_eq!(ask(70), real[..100]);
    }
}
