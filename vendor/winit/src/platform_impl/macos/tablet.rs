//! YA! Design: a graphics tablet's pen. Its pressure and tilt come on the mouse events (as their
//! tablet-point subtype) and on the tablet's own events, which winit's events leave out; they are
//! kept here, in order, for the app to read once a frame
//! ([`crate::platform::macos::take_tablet_samples`]). A mouse or a trackpad adds nothing.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

use objc2_app_kit::{NSEvent, NSEventSubtype, NSPointingDeviceType};

use crate::platform::macos::TabletSample;

/// The samples not read yet, oldest first.
static SAMPLES: Mutex<Vec<TabletSample>> = Mutex::new(Vec::new());
/// The pen's tip is on the tablet (its button is held).
static DOWN: AtomicBool = AtomicBool::new(false);
/// The pen's eraser end is the one near the tablet.
static ERASER: AtomicBool = AtomicBool::new(false);

/// The most samples kept between two reads (the oldest go first).
const MAX_KEPT: usize = 512;

fn push(sample: TabletSample) {
    if let Ok(mut v) = SAMPLES.lock() {
        if v.len() >= MAX_KEPT {
            let extra = v.len() + 1 - MAX_KEPT;
            v.drain(..extra);
        }
        v.push(sample);
    }
}

/// A left mouse event (`down`: its button is held after it): a sample when it came from a tablet's
/// pen, and the pen coming or going when it says so.
pub(crate) fn mouse_event(event: &NSEvent, down: bool) {
    let subtype = unsafe { event.subtype() };
    if subtype == NSEventSubtype::TabletProximity {
        proximity(event);
        return;
    }
    if subtype != NSEventSubtype::TabletPoint {
        return;
    }
    DOWN.store(down, Ordering::Relaxed);
    sample(event);
}

/// The tablet's own point event (the pen's state between mouse events).
pub(crate) fn tablet_point(event: &NSEvent) {
    sample(event);
}

/// The pen came near the tablet or left it, with one end or the other.
pub(crate) fn proximity(event: &NSEvent) {
    let entering = unsafe { event.isEnteringProximity() };
    let eraser = unsafe { event.pointingDeviceType() } == NSPointingDeviceType::Eraser;
    ERASER.store(eraser, Ordering::Relaxed);
    if !entering {
        DOWN.store(false, Ordering::Relaxed);
    }
    push(TabletSample { pressure: 0.0, tilt: (0.0, 0.0), down: false, eraser, proximity: Some(entering) });
}

fn sample(event: &NSEvent) {
    let pressure = unsafe { event.pressure() };
    let tilt = unsafe { event.tilt() };
    let down = DOWN.load(Ordering::Relaxed);
    push(TabletSample {
        pressure: if pressure.is_finite() { pressure.clamp(0.0, 1.0) } else { 0.0 },
        tilt: (tilt.x as f32, tilt.y as f32),
        down,
        eraser: ERASER.load(Ordering::Relaxed),
        proximity: None,
    });
}

/// The samples since the last call, oldest first.
pub fn take_tablet_samples() -> Vec<TabletSample> {
    SAMPLES.lock().map(|mut v| std::mem::take(&mut *v)).unwrap_or_default()
}
