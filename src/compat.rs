//! getauxval for the TV build. The NDK links against glibc 2.12, which lacks it (2.16+), and Rust's
//! std asks for it when it detects CPU features. Reads /proc/self/auxv with plain syscalls: no
//! allocation, nothing that could ask for getauxval again.

#[no_mangle]
pub extern "C" fn getauxval(kind: libc::c_ulong) -> libc::c_ulong {
    const WORD: usize = std::mem::size_of::<libc::c_ulong>();
    let mut buf = [0u8; 4096];
    let len = unsafe {
        let fd = libc::open(c"/proc/self/auxv".as_ptr(), libc::O_RDONLY | libc::O_CLOEXEC);
        if fd < 0 {
            return 0;
        }
        let n = libc::read(fd, buf.as_mut_ptr() as *mut libc::c_void, buf.len());
        libc::close(fd);
        if n <= 0 {
            return 0;
        }
        n as usize
    };
    let word = |at: usize| libc::c_ulong::from_ne_bytes(buf[at..at + WORD].try_into().unwrap());
    let mut at = 0;
    while at + 2 * WORD <= len {
        let (key, value) = (word(at), word(at + WORD));
        if key == 0 {
            break;
        }
        if key == kind {
            return value;
        }
        at += 2 * WORD;
    }
    0
}
