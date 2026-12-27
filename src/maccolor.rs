//! The window's colours on macOS (asked for on 2026-12-27: the colour must be consistent). YA!
//! Design draws in sRGB; the Metal layer the window shows was given no colour space, so macOS
//! sent its colours to the display as they were, and on a wide-gamut display (Display P3, many
//! external monitors) they looked stronger than in the other applications and than they print.
//! Told its colours are sRGB, the system matches them to the display's profile, as it does for
//! every colour-managed application.

use std::ffi::{c_char, c_void};

type Id = *mut c_void;
type Sel = *const c_void;

#[link(name = "objc", kind = "dylib")]
extern "C" {
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_getClass(name: *const c_char) -> Id;
    fn objc_msgSend();
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    static kCGColorSpaceSRGB: *const c_void;
    fn CGColorSpaceCreateWithName(name: *const c_void) -> *mut c_void;
    fn CGColorSpaceRelease(space: *mut c_void);
}

fn sel(name: &[u8]) -> Sel {
    // SAFETY: `name` is a NUL-terminated selector name.
    unsafe { sel_registerName(name.as_ptr() as *const c_char) }
}

/// Gives the Metal layers of the window's view `view` (an NSView) the sRGB colour space: the layer
/// itself, or those inside it. How many there were.
///
/// # Safety
/// `view` must be a live NSView of this process, used on the main thread.
pub unsafe fn srgb_layers(view: *mut c_void) -> usize {
    if view.is_null() {
        return 0;
    }
    // objc_msgSend called with each signature it's used with.
    let send_id: unsafe extern "C" fn(Id, Sel) -> Id = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let send_is: unsafe extern "C" fn(Id, Sel, Id) -> i8 = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let send_set: unsafe extern "C" fn(Id, Sel, *mut c_void) = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let send_count: unsafe extern "C" fn(Id, Sel) -> usize = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let send_at: unsafe extern "C" fn(Id, Sel, usize) -> Id = std::mem::transmute(objc_msgSend as unsafe extern "C" fn());
    let metal = objc_getClass(c"CAMetalLayer".as_ptr());
    if metal.is_null() {
        return 0;
    }
    let space = CGColorSpaceCreateWithName(kCGColorSpaceSRGB);
    if space.is_null() {
        return 0;
    }
    let mut n = 0;
    let mut give = |layer: Id| {
        if !layer.is_null() && send_is(layer, sel(b"isKindOfClass:\0"), metal) != 0 {
            send_set(layer, sel(b"setColorspace:\0"), space);
            n += 1;
        }
    };
    let layer = send_id(view, sel(b"layer\0"));
    give(layer);
    if !layer.is_null() {
        let inside = send_id(layer, sel(b"sublayers\0"));
        if !inside.is_null() {
            for i in 0..send_count(inside, sel(b"count\0")) {
                give(send_at(inside, sel(b"objectAtIndex:\0"), i));
            }
        }
    }
    CGColorSpaceRelease(space);
    n
}
