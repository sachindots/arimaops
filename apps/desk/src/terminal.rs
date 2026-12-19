use crate::{bridge::Terminal, common::*};
use gtk::{
    gdk,
    glib::{self, translate::from_glib_none},
    prelude::*,
};
use std::{
    ffi::{c_char, c_void, CString},
    ptr::null_mut,
};
// VTE GTK 3 ABI. The runtime ships the versioned library without the development symlink.
#[link(name = "libvte-2.91.so.0", kind = "dylib", modifiers = "+verbatim")]
extern "C" {
    fn vte_terminal_new() -> *mut gtk::ffi::GtkWidget;
    fn vte_terminal_spawn_sync(
        term: *mut c_void,
        flags: u32,
        dir: *const c_char,
        argv: *mut *mut c_char,
        env: *mut *mut c_char,
        spawn_flags: u32,
        setup: *mut c_void,
        data: *mut c_void,
        pid: *mut i32,
        cancel: *mut c_void,
        error: *mut *mut glib::ffi::GError,
    ) -> i32;
    fn vte_terminal_set_scrollback_lines(term: *mut c_void, lines: libc::c_long);
    fn vte_terminal_set_allow_hyperlink(term: *mut c_void, allow: i32);
    fn vte_terminal_copy_clipboard_format(term: *mut c_void, format: i32);
    fn vte_terminal_paste_clipboard(term: *mut c_void);
}
pub fn open(spec: &Terminal) -> Result<gtk::Widget> {
    let cwd = CString::new(spec.dir.as_os_str().as_encoded_bytes())?;
    let argv = spec
        .argv
        .iter()
        .map(|s| CString::new(s.as_bytes()))
        .collect::<Result<Vec<_>, _>>()?;
    let env = spec
        .env
        .iter()
        .map(|(k, v)| CString::new(format!("{k}={v}")))
        .collect::<Result<Vec<_>, _>>()?;
    let ptrs = |v: &[CString]| {
        v.iter()
            .map(|t| t.as_ptr().cast_mut())
            .chain([null_mut()])
            .collect::<Vec<_>>()
    };
    let mut args = ptrs(&argv);
    let mut vars = ptrs(&env);
    // The floating GTK reference is sunk by from_glib_none. All C strings live through spawn_sync.
    let widget: gtk::Widget = unsafe { from_glib_none(vte_terminal_new()) };
    let term = widget.as_ptr().cast();
    let mut pid = 0;
    let mut error = null_mut();
    const NO_PARENT_ENVV: u32 = 1 << 25;
    unsafe {
        vte_terminal_set_scrollback_lines(term, if spec.auth { 300 } else { 5000 });
        vte_terminal_set_allow_hyperlink(term, 0);
        if vte_terminal_spawn_sync(
            term,
            0,
            cwd.as_ptr(),
            args.as_mut_ptr(),
            vars.as_mut_ptr(),
            NO_PARENT_ENVV,
            null_mut(),
            null_mut(),
            &mut pid,
            null_mut(),
            &mut error,
        ) == 0
        {
            if !error.is_null() {
                glib::ffi::g_error_free(error)
            }
            bail!("Could not start this terminal.")
        }
    }
    widget.connect_key_press_event(|w, event| {
        let mods = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK;
        if event.state().contains(mods) {
            let ptr = w.as_ptr().cast();
            match event.keyval().to_unicode() {
                Some('c' | 'C') => unsafe { vte_terminal_copy_clipboard_format(ptr, 0) },
                Some('v' | 'V') => unsafe { vte_terminal_paste_clipboard(ptr) },
                _ => return glib::Propagation::Proceed,
            }
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    Ok(widget)
}
