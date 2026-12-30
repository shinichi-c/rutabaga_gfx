#![cfg(target_os = "android")]

use std::ffi::{c_char, c_int, c_void};
use std::ops::{BitAnd, BitOr, BitOrAssign};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::ptr::NonNull;

#[repr(C)]
pub struct AHardwareBuffer {
    _private: [u8; 0],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct AHardwareBuffer_Desc {
    pub width: u32,
    pub height: u32,
    pub layers: u32,
    pub format: u32,
    pub usage: u64,
    pub stride: u32,
    pub rfu0: u32,
    pub rfu1: u64,
}

#[repr(C)]
struct NativeHandleHeader {
    version: c_int,
    num_fds: c_int,
    num_ints: c_int,
}

#[link(name = "nativewindow")]
extern "C" {
    fn AHardwareBuffer_allocate(
        desc: *const AHardwareBuffer_Desc,
        out_buffer: *mut *mut AHardwareBuffer,
    ) -> c_int;
    fn AHardwareBuffer_acquire(buffer: *mut AHardwareBuffer);
    fn AHardwareBuffer_release(buffer: *mut AHardwareBuffer);
    fn AHardwareBuffer_describe(
        buffer: *const AHardwareBuffer,
        out_desc: *mut AHardwareBuffer_Desc,
    );
    fn AHardwareBuffer_sendHandleToUnixSocket(
        buffer: *const AHardwareBuffer,
        socket_fd: c_int,
    ) -> c_int;
    fn AHardwareBuffer_recvHandleFromUnixSocket(
        socket_fd: c_int,
        out_buffer: *mut *mut AHardwareBuffer,
    ) -> c_int;
}

#[allow(non_snake_case)]
pub mod AHardwareBuffer_Format {
    pub type Type = u32;
    pub const AHARDWAREBUFFER_FORMAT_R8G8B8A8_UNORM: Type = 1;
    pub const AHARDWAREBUFFER_FORMAT_R8G8B8X8_UNORM: Type = 2;
    pub const AHARDWAREBUFFER_FORMAT_R8G8B8_UNORM: Type = 3;
    pub const AHARDWAREBUFFER_FORMAT_R5G6B5_UNORM: Type = 4;
    pub const AHARDWAREBUFFER_FORMAT_R16G16B16A16_FLOAT: Type = 0x16;
    pub const AHARDWAREBUFFER_FORMAT_BLOB: Type = 0x21;
    pub const AHARDWAREBUFFER_FORMAT_R10G10B10A2_UNORM: Type = 0x2b;
    pub const AHARDWAREBUFFER_FORMAT_R8_UNORM: Type = 0x38;
}

#[allow(non_camel_case_types)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AHardwareBuffer_UsageFlags(pub u64);

impl AHardwareBuffer_UsageFlags {
    pub const AHARDWAREBUFFER_USAGE_CPU_READ_OFTEN: Self = Self(3);
    pub const AHARDWAREBUFFER_USAGE_CPU_READ_MASK: Self = Self(0xF);
    pub const AHARDWAREBUFFER_USAGE_CPU_WRITE_RARELY: Self = Self(2 << 4);
    pub const AHARDWAREBUFFER_USAGE_CPU_WRITE_OFTEN: Self = Self(3 << 4);
    pub const AHARDWAREBUFFER_USAGE_CPU_WRITE_MASK: Self = Self(0xF << 4);
    pub const AHARDWAREBUFFER_USAGE_GPU_SAMPLED_IMAGE: Self = Self(1 << 8);
    pub const AHARDWAREBUFFER_USAGE_GPU_FRAMEBUFFER: Self = Self(1 << 9);
    pub const AHARDWAREBUFFER_USAGE_COMPOSER_OVERLAY: Self = Self(1 << 11);
    pub const AHARDWAREBUFFER_USAGE_PROTECTED_CONTENT: Self = Self(1 << 14);
    pub const AHARDWAREBUFFER_USAGE_GPU_DATA_BUFFER: Self = Self(1 << 24);
}

impl BitOr for AHardwareBuffer_UsageFlags {
    type Output = Self;
    fn bitor(self, rhs: Self) -> Self {
        Self(self.0 | rhs.0)
    }
}

impl BitOrAssign for AHardwareBuffer_UsageFlags {
    fn bitor_assign(&mut self, rhs: Self) {
        self.0 |= rhs.0;
    }
}

impl BitAnd for AHardwareBuffer_UsageFlags {
    type Output = Self;
    fn bitand(self, rhs: Self) -> Self {
        Self(self.0 & rhs.0)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct HardwareBufferDescription(AHardwareBuffer_Desc);

impl HardwareBufferDescription {
    pub fn new(
        width: u32,
        height: u32,
        layers: u32,
        format: AHardwareBuffer_Format::Type,
        usage: AHardwareBuffer_UsageFlags,
        stride: u32,
    ) -> Self {
        Self(AHardwareBuffer_Desc {
            width,
            height,
            layers,
            format,
            usage: usage.0,
            stride,
            rfu0: 0,
            rfu1: 0,
        })
    }

    pub fn stride(&self) -> u32 {
        self.0.stride
    }
}

pub struct ClonedNativeHandle {
    fds: Vec<OwnedFd>,
    ints: Vec<c_int>,
}

impl ClonedNativeHandle {
    pub fn fds(&self) -> &[OwnedFd] {
        &self.fds
    }

    pub fn ints(&self) -> &[c_int] {
        &self.ints
    }
}

#[derive(Debug)]
pub struct AhbInfo {
    pub fds: Vec<OwnedFd>,
    pub data: Vec<u8>,
}

pub struct HardwareBuffer(NonNull<AHardwareBuffer>);

unsafe impl Send for HardwareBuffer {}
unsafe impl Sync for HardwareBuffer {}

impl Drop for HardwareBuffer {
    fn drop(&mut self) {
        unsafe { AHardwareBuffer_release(self.0.as_ptr()) };
    }
}

impl Clone for HardwareBuffer {
    fn clone(&self) -> Self {
        unsafe { AHardwareBuffer_acquire(self.0.as_ptr()) };
        Self(self.0)
    }
}

impl HardwareBuffer {
    pub fn new(desc: &HardwareBufferDescription) -> Option<Self> {
        let mut out: *mut AHardwareBuffer = std::ptr::null_mut();
        let ret = unsafe { AHardwareBuffer_allocate(&desc.0, &mut out) };
        if ret != 0 {
            return None;
        }
        NonNull::new(out).map(Self)
    }

    pub fn description(&self) -> HardwareBufferDescription {
        let mut desc = AHardwareBuffer_Desc {
            width: 0,
            height: 0,
            layers: 0,
            format: 0,
            usage: 0,
            stride: 0,
            rfu0: 0,
            rfu1: 0,
        };
        unsafe { AHardwareBuffer_describe(self.0.as_ptr(), &mut desc) };
        HardwareBufferDescription(desc)
    }

    pub unsafe fn from_raw(ptr: NonNull<AHardwareBuffer>) -> Self {
        Self(ptr)
    }

    pub unsafe fn clone_from_raw(ptr: NonNull<AHardwareBuffer>) -> Self {
        AHardwareBuffer_acquire(ptr.as_ptr());
        Self(ptr)
    }

    pub fn into_raw(self) -> NonNull<AHardwareBuffer> {
        let ptr = self.0;
        std::mem::forget(self);
        ptr
    }

    pub fn cloned_native_handle(&self) -> Option<ClonedNativeHandle> {
        type GetNativeHandleFn =
            unsafe extern "C" fn(*const AHardwareBuffer) -> *const NativeHandleHeader;
        let sym = unsafe {
            libc::dlsym(
                libc::RTLD_DEFAULT,
                b"AHardwareBuffer_getNativeHandle\0".as_ptr() as *const c_char,
            )
        };
        if sym.is_null() {
            return None;
        }
        let get_handle: GetNativeHandleFn = unsafe { std::mem::transmute(sym) };
        let hdr = unsafe { get_handle(self.0.as_ptr()) };
        if hdr.is_null() {
            return None;
        }
        let num_fds = unsafe { (*hdr).num_fds.max(0) as usize };
        let num_ints = unsafe { (*hdr).num_ints.max(0) as usize };
        let data_ptr = unsafe { hdr.add(1) as *const c_int };
        let mut fds = Vec::with_capacity(num_fds);
        for i in 0..num_fds {
            let src_fd = unsafe { *data_ptr.add(i) };
            let dup_fd = unsafe { libc::dup(src_fd) };
            if dup_fd < 0 {
                return None;
            }
            fds.push(unsafe { OwnedFd::from_raw_fd(dup_fd) });
        }
        let ints = unsafe { std::slice::from_raw_parts(data_ptr.add(num_fds), num_ints).to_vec() };
        Some(ClonedNativeHandle { fds, ints })
    }
}

fn send_fd_and_bytes(sock: RawFd, data: &[u8], fds: &[OwnedFd]) -> Result<(), c_int> {
    let iov = libc::iovec {
        iov_base: data.as_ptr() as *mut c_void,
        iov_len: data.len(),
    };
    let fds_bytes = std::mem::size_of::<RawFd>() * fds.len();
    let cmsg_space = if fds.is_empty() {
        0
    } else {
        unsafe { libc::CMSG_SPACE(fds_bytes as u32) as usize }
    };
    let mut cmsg_buf = vec![0u8; cmsg_space];
    let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
    msg.msg_iov = &iov as *const _ as *mut _;
    msg.msg_iovlen = 1;
    if !fds.is_empty() {
        msg.msg_control = cmsg_buf.as_mut_ptr() as *mut c_void;
        msg.msg_controllen = cmsg_space;
        unsafe {
            let cmsg = libc::CMSG_FIRSTHDR(&msg);
            (*cmsg).cmsg_level = libc::SOL_SOCKET;
            (*cmsg).cmsg_type = libc::SCM_RIGHTS;
            (*cmsg).cmsg_len = libc::CMSG_LEN(fds_bytes as u32) as usize;
            let dst = libc::CMSG_DATA(cmsg) as *mut RawFd;
            for (i, fd) in fds.iter().enumerate() {
                *dst.add(i) = fd.as_raw_fd();
            }
        }
    }
    let ret = unsafe { libc::sendmsg(sock, &msg, 0) };
    if ret < 0 {
        Err(-1)
    } else {
        Ok(())
    }
}

fn recv_fd_and_bytes(sock: RawFd) -> Result<AhbInfo, c_int> {
    const CHUNK: usize = 8192;
    const MAX_FDS: usize = 16;
    let mut data = Vec::new();
    let mut fds = Vec::new();
    let cmsg_space =
        unsafe { libc::CMSG_SPACE((MAX_FDS * std::mem::size_of::<RawFd>()) as u32) as usize };
    let mut chunk = vec![0u8; CHUNK];
    let mut cmsg_buf = vec![0u8; cmsg_space];
    loop {
        let mut iov = libc::iovec {
            iov_base: chunk.as_mut_ptr() as *mut c_void,
            iov_len: chunk.len(),
        };
        let mut msg: libc::msghdr = unsafe { std::mem::zeroed() };
        msg.msg_iov = &mut iov;
        msg.msg_iovlen = 1;
        msg.msg_control = cmsg_buf.as_mut_ptr() as *mut c_void;
        msg.msg_controllen = cmsg_space;
        let n = unsafe { libc::recvmsg(sock, &mut msg, 0) };
        if n < 0 {
            return Err(-1);
        }
        if n == 0 {
            break;
        }
        data.extend_from_slice(&chunk[..n as usize]);
        unsafe {
            let mut cmsg = libc::CMSG_FIRSTHDR(&msg);
            while !cmsg.is_null() {
                if (*cmsg).cmsg_level == libc::SOL_SOCKET && (*cmsg).cmsg_type == libc::SCM_RIGHTS {
                    let data_len = (*cmsg).cmsg_len as usize - libc::CMSG_LEN(0) as usize;
                    let count = data_len / std::mem::size_of::<RawFd>();
                    let ptr = libc::CMSG_DATA(cmsg) as *const RawFd;
                    for i in 0..count {
                        fds.push(OwnedFd::from_raw_fd(*ptr.add(i)));
                    }
                }
                cmsg = libc::CMSG_NXTHDR(&msg, cmsg);
            }
        }
    }
    Ok(AhbInfo { fds, data })
}

impl TryFrom<HardwareBuffer> for AhbInfo {
    type Error = c_int;

    fn try_from(buffer: HardwareBuffer) -> Result<Self, Self::Error> {
        let mut sv = [-1 as c_int; 2];
        if unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, sv.as_mut_ptr()) } != 0 {
            return Err(-1);
        }
        let s0 = unsafe { OwnedFd::from_raw_fd(sv[0]) };
        let s1 = unsafe { OwnedFd::from_raw_fd(sv[1]) };
        let ret = unsafe { AHardwareBuffer_sendHandleToUnixSocket(buffer.0.as_ptr(), s0.as_raw_fd()) };
        if ret != 0 {
            return Err(ret);
        }
        drop(s0);
        recv_fd_and_bytes(s1.as_raw_fd())
    }
}

impl TryFrom<AhbInfo> for HardwareBuffer {
    type Error = c_int;

    fn try_from(info: AhbInfo) -> Result<Self, Self::Error> {
        let mut sv = [-1 as c_int; 2];
        if unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_STREAM, 0, sv.as_mut_ptr()) } != 0 {
            return Err(-1);
        }
        let s0 = unsafe { OwnedFd::from_raw_fd(sv[0]) };
        let s1 = unsafe { OwnedFd::from_raw_fd(sv[1]) };
        send_fd_and_bytes(s0.as_raw_fd(), &info.data, &info.fds)?;
        drop(s0);
        let mut out: *mut AHardwareBuffer = std::ptr::null_mut();
        let ret = unsafe { AHardwareBuffer_recvHandleFromUnixSocket(s1.as_raw_fd(), &mut out) };
        if ret != 0 {
            return Err(ret);
        }
        NonNull::new(out).map(HardwareBuffer).ok_or(-1)
    }
}
