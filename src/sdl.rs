//! The part of SDL 2 the app uses, declared by hand. The TV runs our SDL-webOS 2.30 build with
//! SDL_WEBOS_BROKEN_ABI=OFF, so every structure has the upstream layout and the desktop's SDL
//! (simulator, screenshots) shares these declarations.
#![allow(non_snake_case, dead_code)]

use std::ffi::{c_char, c_int, c_void, CStr, CString};

pub enum Window {}
pub enum Renderer {}
pub enum Texture {}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct Rect {
    pub x: c_int,
    pub y: c_int,
    pub w: c_int,
    pub h: c_int,
}

#[repr(C)]
#[derive(Clone, Copy, Default, Debug)]
pub struct FRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[repr(C)]
pub struct RendererInfo {
    pub name: *const c_char,
    pub flags: u32,
    pub num_texture_formats: u32,
    pub texture_formats: [u32; 16],
    pub max_texture_width: c_int,
    pub max_texture_height: c_int,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
pub struct Version {
    pub major: u8,
    pub minor: u8,
    pub patch: u8,
}

/// SDL_Event: 56 bytes, read through the offsets of the upstream layout.
#[repr(C, align(8))]
#[derive(Clone, Copy)]
pub struct Event(pub [u8; 56]);

impl Event {
    pub fn zeroed() -> Self {
        Event([0; 56])
    }
    fn u32_at(&self, at: usize) -> u32 {
        u32::from_ne_bytes(self.0[at..at + 4].try_into().unwrap())
    }
    fn i32_at(&self, at: usize) -> i32 {
        i32::from_ne_bytes(self.0[at..at + 4].try_into().unwrap())
    }
    fn set_u32(&mut self, at: usize, v: u32) {
        self.0[at..at + 4].copy_from_slice(&v.to_ne_bytes());
    }
    fn set_i32(&mut self, at: usize, v: i32) {
        self.0[at..at + 4].copy_from_slice(&v.to_ne_bytes());
    }
    pub fn kind(&self) -> u32 {
        self.u32_at(0)
    }
    /// SDL_WindowEvent.event
    pub fn window_event(&self) -> u8 {
        self.0[12]
    }
    /// SDL_KeyboardEvent.repeat
    pub fn key_repeat(&self) -> bool {
        self.0[13] != 0
    }
    /// SDL_KeyboardEvent.keysym.scancode
    pub fn key_scancode(&self) -> i32 {
        self.i32_at(16)
    }
    /// SDL_KeyboardEvent.keysym.sym
    pub fn key_sym(&self) -> i32 {
        self.i32_at(20)
    }
    /// SDL_MouseMotionEvent / SDL_MouseButtonEvent .x and .y (logical coordinates: the renderer
    /// converts them).
    pub fn mouse_x(&self) -> i32 {
        self.i32_at(20)
    }
    pub fn mouse_y(&self) -> i32 {
        self.i32_at(24)
    }
    /// SDL_MouseButtonEvent.button (1 = left: the Magic Remote's OK on the pointer)
    pub fn mouse_button(&self) -> u8 {
        self.0[16]
    }
    /// SDL_MouseWheelEvent.y (positive: away from the user)
    pub fn wheel_y(&self) -> i32 {
        self.i32_at(20)
    }
    /// SDL_UserEvent.code
    pub fn user_code(&self) -> i32 {
        self.i32_at(12)
    }
    /// SDL_UserEvent.data1 as a small number (the patch's power state): the pointer's low 32 bits,
    /// at offset 16 on both 32- and 64-bit (little-endian) systems.
    pub fn user_data1(&self) -> i32 {
        self.i32_at(16)
    }
    pub fn user(kind: u32, code: i32) -> Self {
        let mut e = Event::zeroed();
        e.set_u32(0, kind);
        e.set_i32(12, code);
        e
    }
    /// A key press as the TV would send it (simulator and screenshots).
    pub fn key(sym: i32, scancode: i32) -> Self {
        let mut e = Event::zeroed();
        e.set_u32(0, KEYDOWN);
        e.0[12] = 1; // pressed
        e.set_i32(16, scancode);
        e.set_i32(20, sym);
        e
    }
}

pub const INIT_VIDEO: u32 = 0x20;
pub const INIT_EVENTS: u32 = 0x4000;

pub const QUIT: u32 = 0x100;
pub const APP_WILLENTERBACKGROUND: u32 = 0x103;
pub const APP_DIDENTERBACKGROUND: u32 = 0x104;
pub const APP_WILLENTERFOREGROUND: u32 = 0x105;
pub const APP_DIDENTERFOREGROUND: u32 = 0x106;
pub const WINDOWEVENT: u32 = 0x200;
pub const KEYDOWN: u32 = 0x300;
pub const KEYUP: u32 = 0x301;
pub const MOUSEMOTION: u32 = 0x400;
pub const MOUSEBUTTONDOWN: u32 = 0x401;
pub const MOUSEWHEEL: u32 = 0x403;
pub const USEREVENT: u32 = 0x8000;

pub const WINDOWEVENT_SHOWN: u8 = 1;
pub const WINDOWEVENT_HIDDEN: u8 = 2;
pub const WINDOWEVENT_EXPOSED: u8 = 3;
pub const WINDOWEVENT_SIZE_CHANGED: u8 = 6;
pub const WINDOWEVENT_MINIMIZED: u8 = 7;
pub const WINDOWEVENT_RESTORED: u8 = 9;
pub const WINDOWEVENT_ENTER: u8 = 10;
pub const WINDOWEVENT_LEAVE: u8 = 11;
pub const WINDOWEVENT_FOCUS_GAINED: u8 = 12;
pub const WINDOWEVENT_FOCUS_LOST: u8 = 13;
/// The compositor asked the window to close (with SDL_QUIT_ON_LAST_WINDOW_CLOSE=0 no quit follows).
pub const WINDOWEVENT_CLOSE: u8 = 14;

pub const WINDOW_FULLSCREEN: u32 = 0x1;
pub const WINDOW_SHOWN: u32 = 0x4;
pub const WINDOW_HIDDEN: u32 = 0x8;
pub const WINDOW_RESIZABLE: u32 = 0x20;

pub const RENDERER_SOFTWARE: u32 = 0x1;
pub const RENDERER_ACCELERATED: u32 = 0x2;
pub const RENDERER_PRESENTVSYNC: u32 = 0x4;

pub const BLENDMODE_NONE: c_int = 0;
pub const BLENDMODE_BLEND: c_int = 1;
pub const GL_ALPHA_SIZE: c_int = 3;
pub const TEXTUREACCESS_STATIC: c_int = 0;
/// SDL_PIXELFORMAT_ABGR8888: R, G, B, A bytes in memory on a little-endian CPU (ARM and x86).
pub const PIXELFORMAT_RGBA32: u32 = 0x1676_2004;

pub const K_RETURN: i32 = 13;
pub const K_ESCAPE: i32 = 27;
pub const K_BACKSPACE: i32 = 8;
pub const K_R: i32 = b'r' as i32;
pub const K_P: i32 = b'p' as i32;
pub const K_RIGHT: i32 = 0x4000_004f;
pub const K_LEFT: i32 = 0x4000_0050;
pub const K_DOWN: i32 = 0x4000_0051;
pub const K_UP: i32 = 0x4000_0052;
pub const K_KP_ENTER: i32 = 0x4000_0058;
pub const K_AC_BACK: i32 = 0x4000_010e;
pub const SCANCODE_RETURN: i32 = 40;
pub const SCANCODE_ESCAPE: i32 = 41;
pub const SCANCODE_RIGHT: i32 = 79;
pub const SCANCODE_LEFT: i32 = 80;
pub const SCANCODE_DOWN: i32 = 81;
pub const SCANCODE_UP: i32 = 82;
/// SDL-webOS: the remote's Back button (SDL_SCANCODE_WEBOS_BACK).
pub const SCANCODE_WEBOS_BACK: i32 = 482;

/// tools/sdl-webos-shades.patch pushes this SDL_USEREVENT code when the app manager relaunches us.
pub const CODE_RELAUNCH: i32 = 0x524C_4E43;
/// ... and this one when the TV's power state changes, the state in data1 (POWER_*).
pub const CODE_POWER: i32 = 0x504F_5752;
/// SDL_webOSPowerState
pub const POWER_UNKNOWN: i32 = 0;
pub const POWER_ACTIVE: i32 = 1;
pub const POWER_SCREEN_OFF: i32 = 2;
pub const POWER_SCREEN_SAVER: i32 = 3;

extern "C" {
    pub fn SDL_Init(flags: u32) -> c_int;
    pub fn SDL_Quit();
    pub fn SDL_GetError() -> *const c_char;
    pub fn SDL_SetHint(name: *const c_char, value: *const c_char) -> c_int;
    pub fn SDL_GL_SetAttribute(attr: c_int, value: c_int) -> c_int;
    pub fn SDL_GL_GetAttribute(attr: c_int, value: *mut c_int) -> c_int;
    pub fn SDL_GetVersion(v: *mut Version);
    pub fn SDL_GetCurrentVideoDriver() -> *const c_char;
    pub fn SDL_PushEvent(e: *mut Event) -> c_int;
    pub fn SDL_PollEvent(e: *mut Event) -> c_int;
    pub fn SDL_WaitEventTimeout(e: *mut Event, ms: c_int) -> c_int;
    pub fn SDL_CreateWindow(title: *const c_char, x: c_int, y: c_int, w: c_int, h: c_int, flags: u32) -> *mut Window;
    pub fn SDL_ShowWindow(w: *mut Window);
    pub fn SDL_HideWindow(w: *mut Window);
    pub fn SDL_RaiseWindow(w: *mut Window);
    pub fn SDL_MinimizeWindow(w: *mut Window);
    pub fn SDL_GetWindowFlags(w: *mut Window) -> u32;
    pub fn SDL_GetWindowSize(w: *mut Window, width: *mut c_int, height: *mut c_int);
    pub fn SDL_ShowCursor(toggle: c_int) -> c_int;
    pub fn SDL_CreateRenderer(w: *mut Window, index: c_int, flags: u32) -> *mut Renderer;
    pub fn SDL_GetRendererInfo(r: *mut Renderer, info: *mut RendererInfo) -> c_int;
    pub fn SDL_GetRendererOutputSize(r: *mut Renderer, w: *mut c_int, h: *mut c_int) -> c_int;
    pub fn SDL_RenderSetLogicalSize(r: *mut Renderer, w: c_int, h: c_int) -> c_int;
    pub fn SDL_SetRenderDrawBlendMode(r: *mut Renderer, mode: c_int) -> c_int;
    pub fn SDL_SetRenderDrawColor(r: *mut Renderer, red: u8, g: u8, b: u8, a: u8) -> c_int;
    pub fn SDL_RenderClear(r: *mut Renderer) -> c_int;
    pub fn SDL_RenderPresent(r: *mut Renderer);
    pub fn SDL_RenderFillRectF(r: *mut Renderer, rect: *const FRect) -> c_int;
    pub fn SDL_RenderCopyF(r: *mut Renderer, t: *mut Texture, src: *const Rect, dst: *const FRect) -> c_int;
    pub fn SDL_RenderCopyExF(
        r: *mut Renderer,
        t: *mut Texture,
        src: *const Rect,
        dst: *const FRect,
        angle: f64,
        center: *const c_void,
        flip: c_int,
    ) -> c_int;
    pub fn SDL_RenderSetClipRect(r: *mut Renderer, rect: *const Rect) -> c_int;
    pub fn SDL_RenderReadPixels(
        r: *mut Renderer,
        rect: *const Rect,
        format: u32,
        pixels: *mut c_void,
        pitch: c_int,
    ) -> c_int;
    pub fn SDL_CreateTexture(r: *mut Renderer, format: u32, access: c_int, w: c_int, h: c_int) -> *mut Texture;
    pub fn SDL_UpdateTexture(t: *mut Texture, rect: *const Rect, pixels: *const c_void, pitch: c_int) -> c_int;
    pub fn SDL_DestroyTexture(t: *mut Texture);
    pub fn SDL_DestroyRenderer(r: *mut Renderer);
    pub fn SDL_DestroyWindow(w: *mut Window);
    pub fn SDL_SetTextureBlendMode(t: *mut Texture, mode: c_int) -> c_int;
    pub fn SDL_SetTextureColorMod(t: *mut Texture, r: u8, g: u8, b: u8) -> c_int;
    pub fn SDL_SetTextureAlphaMod(t: *mut Texture, a: u8) -> c_int;
}

pub fn error() -> String {
    unsafe { CStr::from_ptr(SDL_GetError()).to_string_lossy().into_owned() }
}

pub fn set_hint(name: &str, value: &str) {
    let (n, v) = (CString::new(name).unwrap(), CString::new(value).unwrap());
    unsafe {
        SDL_SetHint(n.as_ptr(), v.as_ptr());
    }
}

pub fn version() -> String {
    let mut v = Version::default();
    unsafe { SDL_GetVersion(&mut v) };
    format!("{}.{}.{}", v.major, v.minor, v.patch)
}

pub fn video_driver() -> String {
    unsafe {
        let p = SDL_GetCurrentVideoDriver();
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

/// The custom event that wakes the main loop when a worker thread has a result.
pub const WAKE: u32 = USEREVENT + 1;

/// Wakes the main loop from any thread (SDL_PushEvent is thread-safe).
pub fn wake() {
    let mut e = Event::user(WAKE, 0);
    unsafe {
        SDL_PushEvent(&mut e);
    }
}

/// A texture with its size; destroyed on drop.
pub struct Tex {
    pub raw: *mut Texture,
    pub w: i32,
    pub h: i32,
}

impl Tex {
    /// A texture from straight (not premultiplied) RGBA pixels, alpha-blended when drawn.
    pub fn from_rgba(ren: *mut Renderer, w: i32, h: i32, px: &[u8]) -> Option<Tex> {
        if w <= 0 || h <= 0 || px.len() < (w * h * 4) as usize {
            return None;
        }
        unsafe {
            let raw = SDL_CreateTexture(ren, PIXELFORMAT_RGBA32, TEXTUREACCESS_STATIC, w, h);
            if raw.is_null() {
                return None;
            }
            SDL_UpdateTexture(raw, std::ptr::null(), px.as_ptr() as *const c_void, w * 4);
            SDL_SetTextureBlendMode(raw, BLENDMODE_BLEND);
            Some(Tex { raw, w, h })
        }
    }

    /// Draws into `dst`, coloured with `rgb` (multiplied) and faded with `alpha` (0..1).
    pub fn draw(&self, ren: *mut Renderer, dst: FRect, rgb: [u8; 3], alpha: f32) {
        self.draw_rotated(ren, dst, rgb, alpha, 0.0);
    }

    pub fn draw_rotated(&self, ren: *mut Renderer, dst: FRect, rgb: [u8; 3], alpha: f32, angle: f64) {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        if a == 0 {
            return;
        }
        unsafe {
            SDL_SetTextureColorMod(self.raw, rgb[0], rgb[1], rgb[2]);
            SDL_SetTextureAlphaMod(self.raw, a);
            if angle == 0.0 {
                SDL_RenderCopyF(ren, self.raw, std::ptr::null(), &dst);
            } else {
                SDL_RenderCopyExF(ren, self.raw, std::ptr::null(), &dst, angle, std::ptr::null(), 0);
            }
        }
    }
}

impl Drop for Tex {
    fn drop(&mut self) {
        unsafe { SDL_DestroyTexture(self.raw) }
    }
}
