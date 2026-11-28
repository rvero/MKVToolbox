use std::{ffi::{c_char, c_int, c_void, CString}, ptr, sync::{Arc, Mutex}};
use eframe::{egui, glow::{self, HasContext}};
use libloading::Library;

#[repr(C)] struct Param { kind: c_int, data: *mut c_void }
#[repr(C)] struct GlInit { get_proc_address: unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void, ctx: *mut c_void }
#[repr(C)] struct Fbo { fbo: c_int, w: c_int, h: c_int, internal_format: c_int }
#[cfg(windows)] #[link(name = "opengl32")] extern "system" { fn wglGetProcAddress(name: *const c_char) -> *mut c_void; }
#[cfg(windows)] #[link(name = "kernel32")] extern "system" { fn GetModuleHandleA(name: *const c_char) -> *mut c_void; fn GetProcAddress(module: *mut c_void, name: *const c_char) -> *mut c_void; }
#[cfg(windows)]
unsafe extern "C" fn gl_proc(_: *mut c_void, name: *const c_char) -> *mut c_void {
    let p = wglGetProcAddress(name);
    if p.is_null() || (p as usize) <= 3 || (p as usize) == usize::MAX { GetProcAddress(GetModuleHandleA(b"opengl32.dll\0".as_ptr().cast()), name) } else { p }
}
#[cfg(unix)]
unsafe extern "C" fn gl_proc(_: *mut c_void, name: *const c_char) -> *mut c_void {
    use std::{ffi::CStr, sync::OnceLock};
    static LIBS: OnceLock<(Option<Library>, Option<Library>)> = OnceLock::new();
    let (egl, gl) = LIBS.get_or_init(|| (Library::new("libEGL.so.1").ok(), Library::new("libGL.so.1").ok()));
    type GetProc = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type Current = unsafe extern "C" fn() -> *mut c_void;
    if let Some(egl) = egl {
        if let Ok(current) = egl.get::<Current>(b"eglGetCurrentContext\0") {
            if !current().is_null() {
                if let Ok(get) = egl.get::<GetProc>(b"eglGetProcAddress\0") {
                    let ptr = get(name); if !ptr.is_null() { return ptr; }
                }
            }
        }
    }
    if let Some(gl) = gl {
        if let Ok(get) = gl.get::<GetProc>(b"glXGetProcAddressARB\0") {
            let ptr = get(name); if !ptr.is_null() { return ptr; }
        }
        if let Ok(symbol) = gl.get::<*mut c_void>(CStr::from_ptr(name).to_bytes_with_nul()) { return *symbol; }
    }
    ptr::null_mut()
}
type Create = unsafe extern "C" fn() -> *mut c_void;
type SetOption = unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int;
type Initialize = unsafe extern "C" fn(*mut c_void) -> c_int;
type Command = unsafe extern "C" fn(*mut c_void, *const *const c_char) -> c_int;
type Destroy = unsafe extern "C" fn(*mut c_void);
type RenderCreate = unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut Param) -> c_int;
type Render = unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int;
type RenderFree = unsafe extern "C" fn(*mut c_void);
struct Native { _lib: Library, mpv: *mut c_void, render_ctx: *mut c_void, command: Command, render: Render, render_free: RenderFree, destroy: Destroy }
// The renderer is only invoked by eframe on the OpenGL thread. The mutex also keeps it alive for queued paint callbacks.
unsafe impl Send for Native {}
impl Drop for Native { fn drop(&mut self) { unsafe { (self.render_free)(self.render_ctx); (self.destroy)(self.mpv); } } }
pub struct Player { native: Arc<Mutex<Native>>, fbo: glow::Framebuffer, texture: glow::Texture, texture_id: egui::TextureId, size: [i32; 2] }
impl Player {
    pub fn new(cc: &eframe::CreationContext<'_>, dll: &std::path::Path, pipe: &str) -> Result<Self, String> {
        let gl = cc.gl.as_ref().ok_or("OpenGL não está disponível")?;
        unsafe {
            let lib = Library::new(dll).map_err(|e| format!("Falha ao carregar libmpv: {e}"))?;
            let create: Create = *lib.get(b"mpv_create\0").map_err(|e| e.to_string())?;
            let set: SetOption = *lib.get(b"mpv_set_option_string\0").map_err(|e| e.to_string())?;
            let init: Initialize = *lib.get(b"mpv_initialize\0").map_err(|e| e.to_string())?;
            let command: Command = *lib.get(b"mpv_command\0").map_err(|e| e.to_string())?;
            let destroy: Destroy = *lib.get(b"mpv_terminate_destroy\0").map_err(|e| e.to_string())?;
            let render_create: RenderCreate = *lib.get(b"mpv_render_context_create\0").map_err(|e| e.to_string())?;
            let render: Render = *lib.get(b"mpv_render_context_render\0").map_err(|e| e.to_string())?;
            let render_free: RenderFree = *lib.get(b"mpv_render_context_free\0").map_err(|e| e.to_string())?;
            let mpv = create(); if mpv.is_null() { return Err("Não foi possível criar o mpv".into()); }
            for (key, val) in [("config", "no"), ("vo", "libmpv"), ("input-ipc-server", pipe), ("idle", "yes"), ("keep-open", "yes")] {
                let k = CString::new(key).unwrap(); let v = CString::new(val).map_err(|e| e.to_string())?;
                if set(mpv, k.as_ptr(), v.as_ptr()) < 0 { destroy(mpv); return Err(crate::i18n::format("Falha na opção mpv {}", &[key])); }
            }
            if init(mpv) < 0 { destroy(mpv); return Err("Falha ao iniciar libmpv".into()); }
            let mut gl_init = GlInit { get_proc_address: gl_proc, ctx: ptr::null_mut() };
            let mut params = [Param { kind: 1, data: b"opengl\0".as_ptr() as *mut _ }, Param { kind: 2, data: (&mut gl_init as *mut GlInit).cast() }, Param { kind: 0, data: ptr::null_mut() }];
            let mut render_ctx = ptr::null_mut();
            if render_create(&mut render_ctx, mpv, params.as_mut_ptr()) < 0 { destroy(mpv); return Err("Falha ao criar renderizador OpenGL do mpv".into()); }
            let native = Native { _lib: lib, mpv, render_ctx, command, render, render_free, destroy };
            let texture = gl.create_texture().map_err(|e| e.to_string())?;
            let fbo = gl.create_framebuffer().map_err(|e| e.to_string())?;
            // Registering a native texture is possible through the frame, not CreationContext.
            Ok(Self { native: Arc::new(Mutex::new(native)), fbo, texture, texture_id: egui::TextureId::User(u64::MAX), size: [0,0] })
        }
    }
    pub fn command(&self, args: &[&str]) -> Result<(), String> {
        let strings: Vec<CString> = args.iter().map(|s| CString::new(*s).map_err(|e| e.to_string())).collect::<Result<_,_>>()?;
        let mut raw: Vec<_> = strings.iter().map(|s| s.as_ptr()).collect(); raw.push(ptr::null());
        let n = self.native.lock().map_err(|e| e.to_string())?;
        if unsafe { (n.command)(n.mpv, raw.as_ptr()) } < 0 { Err("Comando do mpv falhou".into()) } else { Ok(()) }
    }
    pub fn paint(&mut self, frame: &mut eframe::Frame, ui: &mut egui::Ui, rect: egui::Rect) {
        let size = [(rect.width() * ui.ctx().pixels_per_point()).round().max(1.0) as i32, (rect.height() * ui.ctx().pixels_per_point()).round().max(1.0) as i32];
        let gl = frame.gl().unwrap().clone();
        unsafe {
            if self.size != size {
                gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::LINEAR as i32);
                gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::LINEAR as i32);
                gl.tex_image_2d(glow::TEXTURE_2D, 0, glow::RGBA8 as i32, size[0], size[1], 0, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelUnpackData::Slice(None));
                gl.bind_framebuffer(glow::FRAMEBUFFER, Some(self.fbo));
                gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(self.texture), 0);
                gl.bind_framebuffer(glow::FRAMEBUFFER, None);
                self.size = size;
            }
        }
        if self.texture_id == egui::TextureId::User(u64::MAX) { self.texture_id = frame.register_native_glow_texture(self.texture); }
        let native = self.native.clone(); let fbo = self.fbo;
        let callback = eframe::egui_glow::CallbackFn::new(move |_, painter| {
            if let Ok(n) = native.lock() {
                let mut target = Fbo { fbo: fbo.0.get() as c_int, w: size[0], h: size[1], internal_format: 0 };
                let mut flip: c_int = 0; let mut block: c_int = 0;
                let mut params = [Param {kind: 3, data: (&mut target as *mut Fbo).cast()}, Param {kind: 4, data: (&mut flip as *mut c_int).cast()}, Param {kind: 12, data: (&mut block as *mut c_int).cast()}, Param {kind: 0, data: ptr::null_mut()}];
                unsafe { (n.render)(n.render_ctx, params.as_mut_ptr()); painter.gl().bind_framebuffer(glow::FRAMEBUFFER, painter.intermediate_fbo()); }
            }
        });
        ui.painter().add(egui::PaintCallback { rect, callback: Arc::new(callback) });
        ui.painter().image(self.texture_id, rect, egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)), egui::Color32::WHITE);
    }
    pub fn close(self, gl: &glow::Context) { unsafe { gl.delete_framebuffer(self.fbo); } }
}

