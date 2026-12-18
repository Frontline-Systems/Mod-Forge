//! Test host standing in for the game: loads a dinput8.dll by absolute path, calls `DirectInput8Create` and prints the
//! result as `HRESULT=0x........`. Modes: `valid` (a real, well-formed call) and `invalid` (an unsupported version number, with valid pointers: the real library returns an error HRESULT rather than crashing).
#[cfg(windows)]
fn main() {
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    let args: Vec<String> = std::env::args().collect();
    if args.len() < 3 { eprintln!("usage: loader_host <dinput8.dll> <valid|invalid> [calls]"); std::process::exit(2); }
    let w: Vec<u16> = args[1].encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe { LoadLibraryW(w.as_ptr()) };
    if h.is_null() { println!("LOADFAIL={}", std::io::Error::last_os_error()); std::process::exit(3); }
    let f = unsafe { GetProcAddress(h, b"DirectInput8Create\0".as_ptr()) };
    let Some(f) = f else { println!("NOEXPORT"); std::process::exit(4); };
    type Create = unsafe extern "system" fn(*mut core::ffi::c_void, u32, *const [u32; 4], *mut *mut core::ffi::c_void, *mut core::ffi::c_void) -> i32;
    let f: Create = unsafe { std::mem::transmute(f) };
    // IID_IDirectInput8W {BF798031-483A-4DA2-AA99-5D64ED369700}
    let iid: [u32; 4] = [0xBF79_8031, 0x4DA2_483A, 0x645D_99AA, 0x0097_36ED];
    let calls: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(1);
    for _ in 0..calls {
        let mut out: *mut core::ffi::c_void = std::ptr::null_mut();
        let hr = if args[2] == "valid" { unsafe { f(GetModuleHandleW(std::ptr::null()) as *mut _, 0x0800, &iid, &mut out, std::ptr::null_mut()) } } else { unsafe { f(GetModuleHandleW(std::ptr::null()) as *mut _, 0x1234, &iid, &mut out, std::ptr::null_mut()) } };
        println!("HRESULT=0x{:08X} out_null={}", hr as u32, out.is_null());
        if !out.is_null() { unsafe { let vt = *(out as *const *const usize); let release: unsafe extern "system" fn(*mut core::ffi::c_void) -> u32 = std::mem::transmute(*vt.add(2)); release(out); } }
    }
    // Give a loader-started thread time to finish its work before the process exits.
    std::thread::sleep(std::time::Duration::from_millis(500));
}
#[cfg(not(windows))]
fn main() { eprintln!("loader_host runs on Windows only"); std::process::exit(2); }
