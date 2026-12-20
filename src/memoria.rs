//! Memory: how much the computer has, how much of it the undo history and the caches may keep
//! (a share of it, tighter on modest computers, each with a floor and a ceiling), what the
//! program takes now (for the checks), what to let go of when it takes too much, and the
//! `YADESIGN_TEST=memoria:…` hooks that measure it. `YADESIGN_RAM_MB=n` makes the program believe
//! the computer has n MB, to try a modest one.

use crate::app::{App, DocTab};
use crate::model::*;
use eframe::egui;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::OnceLock;

pub const MB: usize = 1 << 20;

// ---------------------------------------------------------------------------------------------
// What the computer has and what the program takes

/// The computer's memory in bytes, or None when the system doesn't say.
#[cfg(any(target_os = "macos", target_os = "ios"))]
fn read_total_ram() -> Option<u64> {
    extern "C" {
        fn sysctlbyname(name: *const std::ffi::c_char, old: *mut std::ffi::c_void, old_len: *mut usize, new: *mut std::ffi::c_void, new_len: usize) -> i32;
    }
    let mut v: u64 = 0;
    let mut n = std::mem::size_of::<u64>();
    let name = b"hw.memsize\0";
    // SAFETY: `v` is 8 bytes, `n` says so, and the name ends in a zero.
    let r = unsafe { sysctlbyname(name.as_ptr().cast(), (&mut v as *mut u64).cast(), &mut n, std::ptr::null_mut(), 0) };
    (r == 0 && v > 0).then_some(v)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
fn read_total_ram() -> Option<u64> {
    proc_kb("/proc/meminfo", "MemTotal:")
}

#[cfg(windows)]
fn read_total_ram() -> Option<u64> {
    #[repr(C)]
    struct Status {
        len: u32,
        load: u32,
        total_phys: u64,
        avail_phys: u64,
        total_page: u64,
        avail_page: u64,
        total_virtual: u64,
        avail_virtual: u64,
        avail_extended: u64,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalMemoryStatusEx(s: *mut Status) -> i32;
    }
    let mut s = Status { len: std::mem::size_of::<Status>() as u32, load: 0, total_phys: 0, avail_phys: 0, total_page: 0, avail_page: 0, total_virtual: 0, avail_virtual: 0, avail_extended: 0 };
    // SAFETY: `s` is the structure the system fills, with its size said.
    let ok = unsafe { GlobalMemoryStatusEx(&mut s) };
    (ok != 0 && s.total_phys > 0).then_some(s.total_phys)
}

#[cfg(not(any(target_os = "macos", target_os = "ios", target_os = "linux", target_os = "android", windows)))]
fn read_total_ram() -> Option<u64> {
    None
}

/// How much of the computer's memory is free for programs now, in percent (None when the system
/// doesn't say): the whole computer's, not this program's.
#[cfg(target_os = "macos")]
pub fn free_percent() -> Option<u32> {
    extern "C" {
        fn sysctlbyname(name: *const std::ffi::c_char, old: *mut std::ffi::c_void, old_len: *mut usize, new: *mut std::ffi::c_void, new_len: usize) -> i32;
    }
    let mut v: i32 = 0;
    let mut n = std::mem::size_of::<i32>();
    let name = b"kern.memorystatus_level\0";
    // SAFETY: `v` is 4 bytes, `n` says so, and the name ends in a zero.
    let r = unsafe { sysctlbyname(name.as_ptr().cast(), (&mut v as *mut i32).cast(), &mut n, std::ptr::null_mut(), 0) };
    (r == 0 && (0..=100).contains(&v)).then_some(v as u32)
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn free_percent() -> Option<u32> {
    let (total, free) = (proc_kb("/proc/meminfo", "MemTotal:")?, proc_kb("/proc/meminfo", "MemAvailable:")?);
    (total > 0).then(|| (free * 100 / total).min(100) as u32)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "android")))]
pub fn free_percent() -> Option<u32> {
    None
}

/// A line of a /proc file like «MemTotal:  16384 kB», in bytes.
#[cfg(any(target_os = "linux", target_os = "android"))]
fn proc_kb(file: &str, key: &str) -> Option<u64> {
    let text = std::fs::read_to_string(file).ok()?;
    let line = text.lines().find_map(|l| l.strip_prefix(key))?;
    let kb: u64 = line.trim().trim_end_matches("kB").trim().parse().ok()?;
    Some(kb * 1024)
}

/// The computer's memory in bytes (0 when it isn't known).
pub fn ram() -> u64 {
    static RAM: OnceLock<u64> = OnceLock::new();
    *RAM.get_or_init(|| {
        if let Some(mb) = std::env::var("YADESIGN_RAM_MB").ok().and_then(|v| v.trim().parse::<u64>().ok()) {
            return mb << 20;
        }
        read_total_ram().unwrap_or(0)
    })
}

/// The longest side, in pixels, of a picture of a whole Lienzo kept to show it sharp while it
/// flies (a presentation's pages, each a texture): 4096 where there is memory to spare, less on a
/// modest computer (the Lienzo at rest is drawn at the screen's own size anyway).
pub fn sharp_side() -> f64 {
    match ram() {
        0 => 4096.0,
        r if r >= 12 << 30 => 4096.0,
        r if r >= 6 << 30 => 3072.0,
        _ => 2048.0,
    }
}

/// 1/`div` of the computer's memory (8 GB when it isn't known), kept between `lo` and `hi` bytes.
pub fn share(div: u64, lo: usize, hi: usize) -> usize {
    let r = match ram() {
        0 => 8 << 30,
        r => r,
    };
    ((r / div.max(1)).min(usize::MAX as u64) as usize).clamp(lo, hi.max(lo))
}

/// What the program takes of the computer's memory now, in bytes: its physical footprint on macOS
/// (the «Memoria» the system's monitor shows), its private memory on Windows, its resident memory on
/// Linux and Android. None where the system doesn't say.
#[cfg(target_os = "macos")]
pub fn footprint() -> Option<u64> {
    usage().map(|u| u.0)
}

/// (physical footprint, resident memory) of this program on macOS: the second counts the pages the
/// program freed that its allocator still keeps, the first doesn't.
#[cfg(target_os = "macos")]
fn usage() -> Option<(u64, u64)> {
    // rusage_info_v2: the first fields, as far as the physical footprint.
    #[repr(C)]
    struct Usage {
        uuid: [u8; 16],
        user_time: u64,
        system_time: u64,
        pkg_idle_wakeups: u64,
        interrupt_wakeups: u64,
        pageins: u64,
        wired_size: u64,
        resident_size: u64,
        phys_footprint: u64,
        rest: [u64; 32],
    }
    extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut std::ffi::c_void) -> i32;
        fn getpid() -> i32;
    }
    // SAFETY: an all-zero Usage is valid, and the system writes at most the size of
    // rusage_info_v2 (160 bytes) into a buffer of 336.
    let mut u: Usage = unsafe { std::mem::zeroed() };
    let r = unsafe { proc_pid_rusage(getpid(), 2, (&mut u as *mut Usage).cast()) };
    (r == 0 && u.phys_footprint > 0).then_some((u.phys_footprint, u.resident_size))
}

/// How much the program has freed that its allocator still keeps (macOS tells; elsewhere 0).
fn kept_free() -> u64 {
    #[cfg(target_os = "macos")]
    {
        usage().map(|(f, r)| r.saturating_sub(f)).unwrap_or(0)
    }
    #[cfg(not(target_os = "macos"))]
    {
        0
    }
}

/// Gives the system the memory the program freed and its allocator kept (after a big picture was
/// worked on, a document closed): what the program takes then is what it really uses.
pub fn give_back() {
    #[cfg(target_os = "macos")]
    {
        extern "C" {
            fn malloc_zone_pressure_relief(zone: *mut std::ffi::c_void, goal: usize) -> usize;
        }
        // SAFETY: a null zone means every zone; a goal of 0, as much as can be.
        unsafe {
            malloc_zone_pressure_relief(std::ptr::null_mut(), 0);
        }
    }
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        extern "C" {
            fn malloc_trim(pad: usize) -> i32;
        }
        // SAFETY: glibc's own call; it only returns unused memory at the top of the heap.
        unsafe {
            malloc_trim(0);
        }
    }
}

#[cfg(any(target_os = "linux", target_os = "android"))]
pub fn footprint() -> Option<u64> {
    proc_kb("/proc/self/status", "VmRSS:")
}

#[cfg(windows)]
pub fn footprint() -> Option<u64> {
    #[repr(C)]
    struct Counters {
        cb: u32,
        page_faults: u32,
        peak_working_set: usize,
        working_set: usize,
        quota_peak_paged: usize,
        quota_paged: usize,
        quota_peak_nonpaged: usize,
        quota_nonpaged: usize,
        pagefile: usize,
        peak_pagefile: usize,
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn K32GetProcessMemoryInfo(process: isize, counters: *mut Counters, cb: u32) -> i32;
    }
    let mut c = Counters { cb: std::mem::size_of::<Counters>() as u32, page_faults: 0, peak_working_set: 0, working_set: 0, quota_peak_paged: 0, quota_paged: 0, quota_peak_nonpaged: 0, quota_nonpaged: 0, pagefile: 0, peak_pagefile: 0 };
    // SAFETY: `c` is the structure the system fills, with its size said.
    let ok = unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut c, c.cb) };
    (ok != 0).then_some(c.pagefile as u64)
}

#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "android", windows)))]
pub fn footprint() -> Option<u64> {
    None
}

fn mb(bytes: u64) -> String {
    format!("{:.0} MB", bytes as f64 / MB as f64)
}

// ---------------------------------------------------------------------------------------------
// Files the system owns, mapped instead of read

/// A file's bytes. The files the operating system owns (its fonts) are mapped into memory rather
/// than read: only the pages the text touches are ever in memory, and the system can take them
/// back at any time. Any other file is read, as it may be changed while the program runs (a
/// mapped file that someone shortens ends the program).
pub struct FileBytes {
    ptr: *const u8,
    len: usize,
    owned: Option<Vec<u8>>,
}

// SAFETY: the mapping is read-only and never changes while it lives (it is of a file the
// system owns), so the bytes may be shared and sent between threads.
unsafe impl Send for FileBytes {}
unsafe impl Sync for FileBytes {}

impl std::ops::Deref for FileBytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match &self.owned {
            Some(v) => v,
            // SAFETY: `ptr` and `len` are the mapping `open` made, which lives as long as `self`.
            None => unsafe { std::slice::from_raw_parts(self.ptr, self.len) },
        }
    }
}

impl AsRef<[u8]> for FileBytes {
    fn as_ref(&self) -> &[u8] {
        self
    }
}

impl Drop for FileBytes {
    fn drop(&mut self) {
        #[cfg(all(unix, target_pointer_width = "64"))]
        {
            if self.owned.is_none() && self.len > 0 {
                extern "C" {
                    fn munmap(addr: *mut std::ffi::c_void, len: usize) -> i32;
                }
                // SAFETY: the mapping `open` made, let go of once.
                unsafe {
                    munmap(self.ptr as *mut std::ffi::c_void, self.len);
                }
            }
        }
    }
}

/// Whether the operating system owns the file (nobody changes it while the program runs).
#[cfg_attr(not(all(unix, target_pointer_width = "64")), allow(dead_code))]
fn system_owned(path: &std::path::Path) -> bool {
    let p = path.to_string_lossy();
    ["/System/", "/usr/share/", "/system/fonts/", "/system_ext/", "/product/fonts/"].iter().any(|d| p.starts_with(d))
}

impl FileBytes {
    /// The file's bytes: mapped when the system owns it, read otherwise. None when it can't be.
    pub fn open(path: &std::path::Path) -> Option<FileBytes> {
        #[cfg(all(unix, target_pointer_width = "64"))]
        {
            use std::os::fd::AsRawFd;
            extern "C" {
                fn mmap(addr: *mut std::ffi::c_void, len: usize, prot: i32, flags: i32, fd: i32, off: i64) -> *mut std::ffi::c_void;
            }
            const PROT_READ: i32 = 1;
            const MAP_PRIVATE: i32 = 2;
            if system_owned(path) {
                if let Ok(f) = std::fs::File::open(path) {
                    let len = f.metadata().map(|m| m.len() as usize).unwrap_or(0);
                    if len > 0 {
                        // SAFETY: a read-only private mapping of the whole file; it stays valid
                        // after the file is closed.
                        let at = unsafe { mmap(std::ptr::null_mut(), len, PROT_READ, MAP_PRIVATE, f.as_raw_fd(), 0) };
                        if at as isize != -1 && !at.is_null() {
                            return Some(FileBytes { ptr: at as *const u8, len, owned: None });
                        }
                    }
                }
            }
        }
        let v = std::fs::read(path).ok()?;
        Some(FileBytes { ptr: std::ptr::null(), len: v.len(), owned: Some(v) })
    }
}

// ---------------------------------------------------------------------------------------------
// The undo history, by memory

/// The most steps of history one document keeps (the person's «Niveles de deshacer»).
static UNDO_LEVELS: AtomicUsize = AtomicUsize::new(100);

pub fn set_undo_levels(n: usize) {
    UNDO_LEVELS.store(n.clamp(1, 1000), Ordering::Relaxed);
}

pub fn undo_levels() -> usize {
    UNDO_LEVELS.load(Ordering::Relaxed)
}

/// YADESIGN_MEMORIA_OLD=1: the program as it was before these limits (no limit by memory on the
/// history, everything kept for every document), to compare in the checks.
pub fn old_way() -> bool {
    static OLD: OnceLock<bool> = OnceLock::new();
    *OLD.get_or_init(|| std::env::var_os("YADESIGN_MEMORIA_OLD").is_some())
}

/// What the history of one document may take: a 24th of the computer's memory, between 96 MB and
/// 1 GB. At least the last `KEEP` steps are always kept.
pub fn history_budget() -> usize {
    if old_way() {
        return usize::MAX;
    }
    share(24, 96 * MB, 1024 * MB)
}

pub const KEEP: usize = 2;

/// Pictures this small are counted as part of their step; bigger ones are shared by the steps
/// that don't change them, and counted once.
const SHARED_MIN: usize = 256 * 1024;

/// What one step of history takes of memory, as estimated when it was made.
#[derive(Clone, Default, Debug)]
pub struct Cost {
    /// Everything but the big pictures' pixels.
    pub own: usize,
    /// The big pixel grids it holds, as (where in memory, bytes): steps that didn't change one
    /// hold the very same grid.
    pub pics: Vec<(usize, usize)>,
    /// The step was made cheap already (`compact`), whether or not it had pictures to lose.
    pub done: bool,
    /// What its pictures were replaced by: how to make them again from the state after it.
    pub deltas: Vec<Delta>,
    /// The objects and stories that are the same in the state after it, taken out of it.
    pub cuts: Vec<Cut>,
}

/// Where a step's objects or stories were taken out from.
#[derive(Clone, Debug)]
enum Holder {
    /// A page's layers (a master's when `master`).
    Layers { master: bool, page: usize },
    /// An object's children.
    Children(u64),
    /// The document's stories.
    Stories,
}

/// Parts of a step's document that the state after it has just the same: taken out of it, and
/// copied from that state again when the step is undone.
#[derive(Clone, Debug)]
pub struct Cut {
    from: Holder,
    /// How many there were in the list, and which (by place, ascending, and id) were taken out.
    len: usize,
    out: Vec<(usize, u64)>,
}

impl Cut {
    fn bytes(&self) -> usize {
        std::mem::size_of::<Cut>() + self.out.len() * std::mem::size_of::<(usize, u64)>()
    }
}

/// A big picture of a step of history, kept as what differs from the same picture in the state
/// after it (its tiles as they were) instead of as all its pixels.
#[derive(Clone, Debug)]
pub struct Delta {
    /// The picture's object.
    pub id: u64,
    pub w: u32,
    pub h: u32,
    /// The 1 × 1 stand-in left in the step's document (where it is in memory).
    stand_in: usize,
    /// None: the very picture the state after it has. Else the tiles that differ.
    tiles: Option<Vec<Tile>>,
}

/// A part of a picture, `w` × `h` pixels with its corner at (`x`, `y`).
#[derive(Clone, Debug)]
struct Tile {
    x: u32,
    y: u32,
    w: u32,
    h: u32,
    data: Vec<u8>,
}

impl Delta {
    fn bytes(&self) -> usize {
        std::mem::size_of::<Delta>() + self.tiles.as_ref().map(|t| t.iter().map(|t| t.data.len() + std::mem::size_of::<Tile>()).sum::<usize>()).unwrap_or(0)
    }
}

impl Cost {
    fn add_pixels(&mut self, at: usize, bytes: usize) {
        if bytes < SHARED_MIN {
            self.own += bytes;
        } else if !self.pics.iter().any(|p| p.0 == at) {
            self.pics.push((at, bytes));
        }
    }
}

/// What a shape's geometry holds besides the shape itself.
fn geom_bytes(g: &Geom) -> usize {
    match g {
        Geom::Path(p) => p.subs.iter().map(|s| std::mem::size_of::<SubPath>() + s.nodes.len() * std::mem::size_of::<PNode>()).sum(),
        Geom::Table(t) => 1500 + t.cells.iter().map(|c| 24 + c.len()).sum::<usize>(),
        Geom::Diagram(d) => 4000 + d.nodes.len() * 600 + d.links.len() * 120,
        Geom::Chart(c) => 6000 + c.categories.len() * 60 + c.series.len() * 1500,
        Geom::Pack(_) => 6000,
        Geom::Code(_) | Geom::Math(_) => 2500,
        Geom::Dim(_) => 1200,
        _ => 0,
    }
}

fn node_cost(n: &Node, c: &mut Cost) {
    c.own += std::mem::size_of::<Node>() + n.name.len() + n.appearance.len() * 256;
    match &n.kind {
        Kind::Shape(s) => c.own += geom_bytes(&s.geom),
        Kind::Pixel(p) => c.add_pixels(std::sync::Arc::as_ptr(&p.raster.0) as usize, p.raster.0.data().len()),
        _ => {}
    }
    if let Some(m) = &n.mask {
        c.add_pixels(std::sync::Arc::as_ptr(&m.raster.0) as usize, m.raster.0.data().len());
    }
    if let Some(x) = n.pixfx.as_deref() {
        for e in &x.fx {
            if let Some(m) = &e.mask {
                c.add_pixels(std::sync::Arc::as_ptr(&m.data) as usize, m.data.len());
            }
        }
        for e in &x.extra {
            c.add_pixels(std::sync::Arc::as_ptr(&e.plane.data) as usize, e.plane.data.len());
        }
    }
}

/// What keeping a copy of `doc` takes of memory (an estimate: the document's own data, counted
/// from its sizes, and its big pictures' pixels by where they are).
pub fn cost_of(doc: &Document) -> Cost {
    let mut c = Cost { own: std::mem::size_of::<Document>(), ..Default::default() };
    for page in doc.pages.iter().chain(doc.masters.iter()) {
        c.own += std::mem::size_of::<Page>() + page.name.len() + page.guides.len() * 32;
        for l in &page.layers {
            l.walk(&mut |n| node_cost(n, &mut c));
        }
    }
    for s in &doc.stories {
        for p in s.paras.iter().chain(s.notes.iter().flat_map(|n| n.paras.iter())) {
            c.own += std::mem::size_of::<Para>() + p.text.len() + p.runs.len() * std::mem::size_of::<Run>();
        }
    }
    c.own += doc.swatches.len() * 96 + doc.styles.len() * 600 + doc.symbols.len() * 2000 + doc.color_defs.len() * 96 + (doc.para_styles.len() + doc.char_styles.len()) * 400;
    c
}

/// What a whole history takes: each step's own data, and each big pixel grid once.
pub fn history_bytes(costs: &[Cost]) -> usize {
    let mut seen: Vec<usize> = vec![];
    let mut total = 0;
    for c in costs {
        total += c.own;
        for (at, bytes) in &c.pics {
            if !seen.contains(at) {
                seen.push(*at);
                total += bytes;
            }
        }
    }
    total
}

/// Lets go of the oldest steps while there are more than the person allows, or the history takes
/// more than `budget` (the last `KEEP` stay anyway). `undo` and `costs` go together.
pub fn trim(undo: &mut Vec<(String, Document)>, costs: &mut Vec<Cost>, budget: usize) {
    trim_to(undo, costs, budget, undo_levels());
}

/// The same, keeping at most `steps` of them.
pub fn trim_to(undo: &mut Vec<(String, Document)>, costs: &mut Vec<Cost>, budget: usize, steps: usize) {
    let mut drop_n = undo.len().saturating_sub(steps);
    while budget != usize::MAX && undo.len() - drop_n > KEEP && history_bytes(&costs[drop_n..]) > budget {
        drop_n += 1;
    }
    if drop_n > 0 {
        undo.drain(..drop_n);
        costs.drain(..drop_n);
    }
}

// ---------------------------------------------------------------------------------------------
// Steps of history that keep only what changed

/// The newest steps of a history that keep their pictures whole: the step just taken, and the
/// ones the program takes back by hand (they stay as they were made).
pub const HOT: usize = 3;

/// A picture's side in a tile, in pixels.
const TILE: usize = 64;

/// The tiles of `old` that are not the same in `new` (as `old` has them): None when they are more
/// than half the picture (a filter changes it all: nothing is gained by keeping tiles).
fn diff_tiles(old: &tiny_skia::Pixmap, new: &tiny_skia::Pixmap) -> Option<Vec<Tile>> {
    let (w, h) = (old.width() as usize, old.height() as usize);
    let (od, nd) = (old.data(), new.data());
    let limit = od.len() / 2;
    let (mut bytes, mut tiles) = (0usize, vec![]);
    for ty in (0..h).step_by(TILE) {
        let th = TILE.min(h - ty);
        for tx in (0..w).step_by(TILE) {
            let tw = TILE.min(w - tx);
            let at = |r: usize| ((ty + r) * w + tx) * 4;
            if (0..th).any(|r| od[at(r)..at(r) + tw * 4] != nd[at(r)..at(r) + tw * 4]) {
                let mut data = Vec::with_capacity(tw * th * 4);
                for r in 0..th {
                    data.extend_from_slice(&od[at(r)..at(r) + tw * 4]);
                }
                bytes += data.len();
                if bytes > limit {
                    return None;
                }
                tiles.push(Tile { x: tx as u32, y: ty as u32, w: tw as u32, h: th as u32, data });
            }
        }
    }
    Some(tiles)
}

/// Every object of a tree by id.
fn index_nodes<'a>(n: &'a Node, into: &mut std::collections::HashMap<u64, &'a Node>) {
    into.insert(n.id, n);
    for c in &n.children {
        index_nodes(c, into);
    }
}

/// Takes out of `list` the objects the state after it (`next`, by id) has just the same, and
/// goes down into the others for theirs.
fn cut_list(list: &mut Vec<Node>, from: Holder, next: &std::collections::HashMap<u64, &Node>, out: &mut Vec<Cut>) {
    let len = list.len();
    let mut gone: Vec<(usize, u64)> = vec![];
    let mut kept: Vec<Node> = Vec::with_capacity(len);
    for (i, mut n) in std::mem::take(list).into_iter().enumerate() {
        if next.get(&n.id).is_some_and(|b| **b == n) {
            gone.push((i, n.id));
        } else {
            let id = n.id;
            cut_list(&mut n.children, Holder::Children(id), next, out);
            kept.push(n);
        }
    }
    *list = kept;
    if !gone.is_empty() {
        out.push(Cut { from, len, out: gone });
    }
}

/// What `doc` has just the same as `next`, taken out of it: objects (of any page, master or
/// group) and stories.
fn cut_same(doc: &mut Document, next: &Document) -> Vec<Cut> {
    let mut out = vec![];
    let mut by_id = std::collections::HashMap::new();
    for page in next.pages.iter().chain(next.masters.iter()) {
        for l in &page.layers {
            index_nodes(l, &mut by_id);
        }
    }
    for master in [false, true] {
        for (pi, page) in doc.page_list_mut(master).iter_mut().enumerate() {
            cut_list(&mut page.layers, Holder::Layers { master, page: pi }, &by_id, &mut out);
        }
    }
    let stories: std::collections::HashMap<u64, &Story> = next.stories.iter().map(|s| (s.id, s)).collect();
    let (len, mut gone, mut kept) = (doc.stories.len(), vec![], vec![]);
    for (i, s) in std::mem::take(&mut doc.stories).into_iter().enumerate() {
        if stories.get(&s.id).is_some_and(|b| **b == s) {
            gone.push((i, s.id));
        } else {
            kept.push(s);
        }
    }
    doc.stories = kept;
    if !gone.is_empty() {
        out.push(Cut { from: Holder::Stories, len, out: gone });
    }
    out
}

/// A list as it was: the ones kept in their places and, between them, the ones taken out, got
/// again by their ids from `fetch`.
fn put_back<T>(list: &mut Vec<T>, len: usize, out: &[(usize, u64)], mut fetch: impl FnMut(u64) -> Option<T>) {
    let mut kept = std::mem::take(list).into_iter();
    let mut whole = Vec::with_capacity(len);
    let mut next_out = 0;
    for at in 0..len {
        if next_out < out.len() && out[next_out].0 == at {
            if let Some(x) = fetch(out[next_out].1) {
                whole.push(x);
            }
            next_out += 1;
        } else if let Some(x) = kept.next() {
            whole.push(x);
        }
    }
    whole.extend(kept);
    *list = whole;
}

/// What `cut_same` took out of `doc`, put back from `now`.
fn restore_cuts(doc: &mut Document, cuts: &[Cut], now: &Document) {
    let mut by_id = std::collections::HashMap::new();
    for page in now.pages.iter().chain(now.masters.iter()) {
        for l in &page.layers {
            index_nodes(l, &mut by_id);
        }
    }
    // What isn't in the document after it (it can't be, for a step made cheap against it) is an
    // empty object or story in its place, so the lists keep their shape.
    let object = |id: u64| Some(by_id.get(&id).map(|n| (*n).clone()).unwrap_or_else(|| Node::new(id, "", Kind::Group)));
    let story = |id: u64| Some(now.stories.iter().find(|s| s.id == id).cloned().unwrap_or_else(|| Story { id, ..Default::default() }));
    for c in cuts {
        match c.from {
            Holder::Stories => put_back(&mut doc.stories, c.len, &c.out, story),
            Holder::Layers { master, page } => {
                if let Some(p) = doc.page_list_mut(master).get_mut(page) {
                    put_back(&mut p.layers, c.len, &c.out, object);
                }
            }
            Holder::Children(id) => {
                if let Some(n) = doc.get_mut(id) {
                    put_back(&mut n.children, c.len, &c.out, object);
                }
            }
        }
    }
}

/// Makes a step of history cheap: the objects and stories that `next` (the state that came after
/// it) has just the same are taken out of `doc`, and each big picture left is replaced by a 1 × 1
/// stand-in, with what is needed to make it again from `next` kept instead.
fn compact_step(doc: &mut Document, next: &Document) -> (Vec<Cut>, Vec<Delta>) {
    let cuts = cut_same(doc, next);
    (cuts, compact_pictures(doc, next))
}

/// The pictures of `doc` as stand-ins and what makes them again from `next`.
fn compact_pictures(doc: &mut Document, next: &Document) -> Vec<Delta> {
    let mut found: Vec<u64> = vec![];
    for page in doc.pages.iter().chain(doc.masters.iter()) {
        for l in &page.layers {
            l.walk(&mut |n| {
                if matches!(&n.kind, Kind::Pixel(p) if p.raster.0.data().len() >= SHARED_MIN) {
                    found.push(n.id);
                }
            });
        }
    }
    let mut out = vec![];
    for id in found {
        let tiles = {
            let (Some(Kind::Pixel(then)), Some(Kind::Pixel(after))) = (doc.get(id).map(|n| &n.kind), next.get(id).map(|n| &n.kind)) else { continue };
            let (a, b) = (&then.raster.0, &after.raster.0);
            if a.width() != b.width() || a.height() != b.height() {
                continue;
            }
            if std::sync::Arc::ptr_eq(a, b) {
                None
            } else {
                match diff_tiles(a, b) {
                    Some(t) => Some(t),
                    None => continue,
                }
            }
        };
        if let Some(Node { kind: Kind::Pixel(p), .. }) = doc.get_mut(id) {
            let (w, h) = (p.raster.w(), p.raster.h());
            let stand_in = Raster::new(1, 1);
            let at = std::sync::Arc::as_ptr(&stand_in.0) as usize;
            p.raster = stand_in;
            out.push(Delta { id, w, h, stand_in: at, tiles });
        }
    }
    out
}

/// Makes the older steps of a history cheap, all but the newest `hot` (a step is made cheap
/// against the one after it, so the newest never is). The oldest first: the step after each one
/// still has its pictures. `costs` goes with `steps`.
pub fn compact(steps: &mut [(String, Document)], costs: &mut [Cost], hot: usize) {
    if old_way() || steps.len() <= hot.max(1) || costs.len() != steps.len() {
        return;
    }
    for j in 0..steps.len() - hot.max(1) {
        if costs[j].done {
            continue;
        }
        let (before, after) = steps.split_at_mut(j + 1);
        let (cuts, deltas) = compact_step(&mut before[j].1, &after[0].1);
        let mut c = cost_of(&before[j].1);
        c.own += deltas.iter().map(Delta::bytes).sum::<usize>() + cuts.iter().map(Cut::bytes).sum::<usize>();
        c.deltas = deltas;
        c.cuts = cuts;
        c.done = true;
        costs[j] = c;
    }
}

/// A step of history that was made cheap, whole again: `doc` is the step taken off the history,
/// `cost` what it kept (what was taken out of it and how to make its pictures again), `now` the
/// document as it is as the step is undone (the state the step was made cheap against).
pub fn restore(doc: &mut Document, cost: Cost, now: &Document) {
    if !cost.cuts.is_empty() {
        restore_cuts(doc, &cost.cuts, now);
    }
    restore_pictures(doc, cost.deltas, now);
}

/// The pictures of a step made cheap, whole again.
fn restore_pictures(doc: &mut Document, deltas: Vec<Delta>, now: &Document) {
    for d in deltas {
        let after = match now.get(d.id).map(|n| &n.kind) {
            Some(Kind::Pixel(p)) if p.raster.w() == d.w && p.raster.h() == d.h => Some(p.raster.0.clone()),
            _ => None,
        };
        let whole = match (&d.tiles, after) {
            (None, Some(a)) => a,
            (Some(tiles), Some(a)) => {
                let mut pm = (*a).clone();
                let w = pm.width() as usize;
                let data = pm.data_mut();
                for t in tiles {
                    for r in 0..t.h as usize {
                        let o = ((t.y as usize + r) * w + t.x as usize) * 4;
                        let row = t.w as usize * 4;
                        data[o..o + row].copy_from_slice(&t.data[r * row..(r + 1) * row]);
                    }
                }
                std::sync::Arc::new(pm)
            }
            // The picture isn't in the document after it (it can't be, for a step made cheap
            // against it): an empty one of its size.
            _ => Raster::new(d.w, d.h).0,
        };
        if let Some(Node { kind: Kind::Pixel(p), .. }) = doc.get_mut(d.id) {
            if std::sync::Arc::as_ptr(&p.raster.0) as usize == d.stand_in {
                p.raster = Raster(whole);
            }
        }
    }
}

impl DocTab {
    /// The costs of the history's steps follow the steps themselves (code that takes steps off
    /// `undo` or clears `redo` by hand leaves them behind).
    pub fn sync_costs(&mut self) {
        if self.undo_cost.len() > self.undo.len() {
            self.undo_cost.truncate(self.undo.len());
        }
        while self.undo_cost.len() < self.undo.len() {
            let c = cost_of(&self.undo[self.undo_cost.len()].1);
            self.undo_cost.push(c);
        }
        if self.redo_cost.len() > self.redo.len() {
            self.redo_cost.truncate(self.redo.len());
        }
        while self.redo_cost.len() < self.redo.len() {
            let c = cost_of(&self.redo[self.redo_cost.len()].1);
            self.redo_cost.push(c);
        }
    }

    /// Between frames: the older steps of the history keep only what changed in their pictures,
    /// and the oldest go when the history takes more memory than it may (a step taken makes
    /// the one before it eligible; doing it here and not in the step keeps a brush stroke from
    /// waiting for it).
    pub fn maintain_history(&mut self) {
        self.sync_costs();
        let budget = history_budget();
        compact(&mut self.undo, &mut self.undo_cost, HOT);
        compact(&mut self.redo, &mut self.redo_cost, HOT);
        // Still more than it may take (pictures too big for the newest steps to stay whole): all
        // but the newest are made cheap, before any step is let go.
        if history_bytes(&self.undo_cost) > budget {
            compact(&mut self.undo, &mut self.undo_cost, 1);
        }
        if history_bytes(&self.redo_cost) > budget {
            compact(&mut self.redo, &mut self.redo_cost, 1);
        }
        trim(&mut self.undo, &mut self.undo_cost, budget);
        trim_to(&mut self.redo, &mut self.redo_cost, budget, 1000);
    }

    /// What this document's history takes of memory now.
    pub fn history_bytes(&mut self) -> usize {
        self.sync_costs();
        history_bytes(&self.undo_cost)
    }

    /// Lets go of what the document keeps only to show itself faster (its view's picture and its
    /// thumbnails): they are made again when it is in front.
    pub fn release_view(&mut self) {
        let c = &mut self.canvas;
        if c.pm.is_some() || c.tex.is_some() {
            c.pm = None;
            c.tex = None;
            c.key = None;
            c.rest = None;
        }
        if !self.thumbs.is_empty() {
            self.thumbs.clear();
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Every frame: what isn't in front is let go; too much memory is given back

/// The footprint beyond which the caches are emptied: a third of the computer's memory, between
/// 768 MB and 6 GB.
pub fn soft_limit() -> u64 {
    share(3, 768 * MB, 6144 * MB) as u64
}

/// Empties what only makes things faster (made again when needed): the pictures kept of what
/// documents showed, the effects and stitches made, and the fonts nothing uses.
fn forget_caches(app: &mut App) {
    app.composite_cache = None;
    app.font_samples.clear();
    app.sym_thumbs.clear();
    crate::pixfx::forget_made();
    crate::stitch::forget_caches();
    app.release_unused_fonts(None);
    give_back();
}

/// Empties the caches and shortens the histories.
pub fn free_memory(app: &mut App) {
    forget_caches(app);
    for t in &mut app.docs {
        t.thumbs.clear();
    }
    let quarter = history_budget() / 4;
    for t in &mut app.docs {
        t.sync_costs();
        trim(&mut t.undo, &mut t.undo_cost, quarter);
        trim_to(&mut t.redo, &mut t.redo_cost, quarter, 1000);
    }
}

/// Called once a frame.
pub fn frame(app: &mut App, ctx: &egui::Context) {
    set_undo_levels(app.settings.undo_levels);
    // YADESIGN_MEMORIA_TRACE=1: what the program takes at some of its first frames (where the
    // memory of the start goes).
    if matches!(app.frame_no, 1 | 2 | 5 | 10 | 30 | 60 | 120) && std::env::var_os("YADESIGN_MEMORIA_TRACE").is_some() {
        println!("YADESIGN_MEMORIA: cuadro {}: memoria {}", app.frame_no, footprint().map(mb).unwrap_or_else(|| "?".into()));
    }
    if old_way() {
        test_step(app, ctx);
        return;
    }
    // Between strokes and drags: the histories made cheap and cut (never while the pointer is
    // down: a stroke on a big picture shouldn't wait for it).
    if !ctx.input(|i| i.pointer.any_down()) {
        for t in app.docs.iter_mut() {
            t.maintain_history();
        }
    }
    for (i, t) in app.docs.iter_mut().enumerate() {
        if i != app.active {
            t.release_view();
        }
    }
    // A page's composite kept for the eyedropper and the magic wand is of no use once its
    // document changed (it's a picture of the whole page).
    if let Some((rev, _, _)) = &app.composite_cache {
        if app.docs.get(app.active).is_none_or(|t| t.rev != *rev) {
            app.composite_cache = None;
        }
    }
    // Out of Stitch: its stitches and the pictures made of them (made again on coming back).
    static MODE: AtomicUsize = AtomicUsize::new(usize::MAX);
    let mode = app.persona.idx();
    let was = MODE.swap(mode, Ordering::Relaxed);
    if was == crate::app::Persona::Stitch.idx() && mode != was {
        crate::stitch::forget_caches();
    }
    // A document closed: what was kept of it (its pictures, in the effects made) goes too.
    static OPEN: AtomicUsize = AtomicUsize::new(usize::MAX);
    let open = app.docs.len();
    let before = OPEN.swap(open, Ordering::Relaxed);
    if before != usize::MAX && open < before {
        forget_caches(app);
    }
    // Now and then: the program's memory against what this computer can give.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let now = ctx.input(|i| i.time);
    if now >= f64::from_bits(NEXT.load(Ordering::Relaxed)) {
        NEXT.store((now + 4.0).to_bits(), Ordering::Relaxed);
        // Over a third of the computer's memory, or the computer itself short of it: what only
        // makes things faster is let go, and the histories shortened.
        if footprint().is_some_and(|f| f > soft_limit()) || free_percent().is_some_and(|p| p < 8) {
            free_memory(app);
        } else if kept_free() > 96 * MB as u64 {
            // A big picture or a trace was worked on and let go: what the allocator kept goes back.
            give_back();
        }
    }
    test_step(app, ctx);
}

// ---------------------------------------------------------------------------------------------
// The checks

/// A picture of `w` × `h` pixels with something in it.
fn picture(w: u32, h: u32) -> tiny_skia::Pixmap {
    let mut pm = tiny_skia::Pixmap::new(w, h).expect("pixmap");
    for (i, p) in pm.pixels_mut().iter_mut().enumerate() {
        let v = (i % 251) as u8;
        *p = tiny_skia::PremultipliedColorU8::from_rgba(v, 255 - v, v / 2, 255).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
    }
    pm
}

/// A document of `n` shapes of `nodes` points each.
fn shapes_doc(n: usize, nodes: usize) -> Document {
    let mut doc = crate::sample::new_document(&crate::sample::NewDoc {
        title: "Formas".into(),
        kind: DocKind::Vector,
        w: 800.0,
        h: 600.0,
        pages: 1,
        facing: false,
        margins: 0.0,
        columns: 1,
        gutter: 0.0,
        bleed: 0.0,
        dpi: 72.0,
        unit: Unit::Px,
        color: ColorMode::Rgb,
        profile: None,
        transparent: false,
    });
    let mut list = vec![];
    for k in 0..n {
        let pts: Vec<PNode> = (0..nodes).map(|j| PNode::corner((j * 7 % 90) as f64, (j * 13 % 70) as f64)).collect();
        let geom = Geom::Path(VPath { subs: vec![SubPath { nodes: pts, closed: true }] });
        let id = doc.new_id();
        let node = Node::new(id, &format!("Forma {k}"), Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::hex(0x7B5CFF)), stroke: StrokeStyle::solid(Rgba::BLACK, 1.0), xf: Xf::translate((k % 40) as f64 * 18.0, (k / 40 % 30) as f64 * 18.0), frame: false }));
        list.push(node);
    }
    if let Some(l) = doc.pages[0].layers.first_mut() {
        l.children.extend(list);
    }
    doc
}

/// Whether two documents have the same pictures with the same pixels (comparing the pixels, not
/// where they are in memory).
fn same_pictures(a: &Document, b: &Document) -> bool {
    let ids = |d: &Document| {
        let mut v: Vec<u64> = vec![];
        for page in d.pages.iter().chain(d.masters.iter()) {
            for l in &page.layers {
                l.walk(&mut |n| {
                    if matches!(n.kind, Kind::Pixel(_)) {
                        v.push(n.id);
                    }
                });
            }
        }
        v
    };
    let (ia, ib) = (ids(a), ids(b));
    ia == ib
        && ia.iter().all(|id| match (a.get(*id).map(|n| &n.kind), b.get(*id).map(|n| &n.kind)) {
            (Some(Kind::Pixel(x)), Some(Kind::Pixel(y))) => x.raster.w() == y.raster.w() && x.raster.h() == y.raster.h() && x.raster.0.data() == y.raster.0.data(),
            _ => false,
        })
}

/// The checks of `--selftest`.
pub fn selftest_checks() -> Vec<(String, bool)> {
    let mut out = vec![];
    // The history is cut by memory: pictures that every step changes whole cost a grid each, and
    // the last steps always stay.
    {
        let mut tab = DocTab::new(crate::fileio::doc_from_pixmap(picture(600, 400), "Prueba"), None);
        let id = tab.doc.pages[0].layers[0].children[0].id;
        let one = 600 * 400 * 4;
        set_undo_levels(100);
        for k in 0..12 {
            tab.snapshot("Cambio");
            if let Some(Node { kind: Kind::Pixel(p), .. }) = tab.doc.get_mut(id) {
                p.raster.make_mut().fill(tiny_skia::Color::from_rgba8(k as u8 * 20, 50, 90, 255));
            }
            // (What the program does between frames.)
            tab.maintain_history();
        }
        let all = tab.history_bytes();
        let sharing = all >= 12 * one && all < 14 * one;
        // A budget of three grids and a bit keeps three or four steps.
        trim(&mut tab.undo, &mut tab.undo_cost, one * 3 + one / 2);
        let kept = tab.undo.len();
        let cut = (3..=4).contains(&kept) && tab.undo_cost.len() == kept && tab.undo.last().is_some_and(|u| u.0 == "Cambio");
        // A tiny budget still keeps the last steps.
        trim(&mut tab.undo, &mut tab.undo_cost, 1);
        let floor = tab.undo.len() == KEEP;
        // Steps taken off by hand don't unsettle the costs.
        tab.snapshot("Otro");
        tab.undo.pop();
        tab.sync_costs();
        let synced = tab.undo_cost.len() == tab.undo.len();
        set_undo_levels(100);
        out.push((format!("historial por memoria: se descartan los pasos más viejos al pasarse y quedan al menos los últimos (12 pasos que cambian toda la imagen, {} MB, quedan {kept}, suelo {floor}, sincronía {synced})", all / MB), sharing && cut && floor && synced));
    }
    // The older steps keep only the tiles of a picture that changed, and undoing and redoing give
    // every picture back exactly: two pictures, steps that paint in one, the other or neither.
    {
        let mut doc = crate::fileio::doc_from_pixmap(picture(700, 400), "Dos");
        let first = doc.pages[0].layers[0].children[0].id;
        let second = doc.new_id();
        if let Some(l) = doc.pages[0].layers.first_mut() {
            l.children.push(Node::new(second, "Otra", Kind::Pixel(PixelData { raster: Raster(std::sync::Arc::new(picture(700, 400))), xf: Xf::default(), source: None })));
        }
        let mut tab = DocTab::new(doc, None);
        set_undo_levels(100);
        let steps = 24usize;
        let mut before: Vec<Document> = vec![];
        for k in 0..steps {
            before.push(tab.doc.clone());
            tab.snapshot("Paso");
            let which = match k % 4 {
                0 | 3 => Some(first),
                1 => Some(second),
                _ => None,
            };
            match which {
                Some(id) => {
                    if let Some(Node { kind: Kind::Pixel(p), .. }) = tab.doc.get_mut(id) {
                        let pm = p.raster.make_mut();
                        for y in 10..30 {
                            for x in (k * 20)..(k * 20 + 50) {
                                pm.pixels_mut()[y * 700 + x] = tiny_skia::PremultipliedColorU8::from_rgba(250, 0, k as u8, 255).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
                            }
                        }
                    }
                }
                None => tab.doc.title = format!("Paso {k}"),
            }
            tab.maintain_history();
        }
        let last = tab.doc.clone();
        let cheap = tab.undo_cost.iter().filter(|c| c.done).count();
        let all = tab.history_bytes();
        // 18 steps change a picture of 1.1 MB: kept whole they would be 20 MB.
        let small = all < 8 * MB;
        let mut exact = true;
        for k in (0..steps).rev() {
            exact &= tab.undo() && same_pictures(&tab.doc, &before[k]) && tab.doc.title == before[k].title;
            tab.maintain_history();
        }
        // The steps undone wait in `redo` made cheap too.
        let redo_cheap = tab.redo_cost.iter().filter(|c| c.done).count();
        for k in 0..steps {
            let want = if k + 1 < steps { &before[k + 1] } else { &last };
            exact &= tab.redo() && same_pictures(&tab.doc, want) && tab.doc.title == want.title;
            tab.maintain_history();
        }
        // Jumps in the history, and a new step after going back.
        tab.goto_history(5);
        tab.maintain_history();
        exact &= same_pictures(&tab.doc, &before[5]);
        tab.goto_history(20);
        tab.maintain_history();
        exact &= same_pictures(&tab.doc, &before[20]);
        tab.goto_history(8);
        tab.snapshot("Otro paso");
        let new_ok = tab.redo.is_empty() && tab.redo_cost.is_empty() && tab.undo_cost.len() == tab.undo.len();
        exact &= tab.undo() && same_pictures(&tab.doc, &before[8]);
        exact &= tab.undo() && same_pictures(&tab.doc, &before[7]);
        out.push((format!("pasos viejos con solo lo que cambió de sus imágenes: {cheap} de {steps} guardados así ({redo_cheap} al rehacer), {} MB en total (enteros serían 20 MB), deshacer y rehacer devuelven cada imagen exacta (exacto {exact}, tras un paso nuevo {new_ok})", all / MB), cheap >= steps - HOT - 1 && redo_cheap >= steps - HOT - 1 && small && exact && new_ok));
    }
    // A long brush session on a big picture: 40 strokes of 20 × 20 pixels on 1200 × 1000 pixels.
    {
        let mut tab = DocTab::new(crate::fileio::doc_from_pixmap(picture(1200, 1000), "Grande"), None);
        let id = tab.doc.pages[0].layers[0].children[0].id;
        let first = tab.doc.clone();
        set_undo_levels(100);
        for k in 0..40usize {
            tab.snapshot("Trazo");
            if let Some(Node { kind: Kind::Pixel(p), .. }) = tab.doc.get_mut(id) {
                let pm = p.raster.make_mut();
                for y in 0..20 {
                    for x in 0..20 {
                        pm.pixels_mut()[(100 + y + k * 3) * 1200 + 30 * k % 1100 + x] = tiny_skia::PremultipliedColorU8::from_rgba(0, 200, 0, 255).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
                    }
                }
            }
            tab.maintain_history();
        }
        let all = tab.history_bytes();
        let whole = 40 * 1200 * 1000 * 4;
        // Short of memory the newest steps are made cheap too (all but the very last).
        compact(&mut tab.undo, &mut tab.undo_cost, 1);
        let tight = tab.history_bytes();
        let mut back = true;
        for _ in 0..40 {
            back &= tab.undo();
        }
        out.push((format!("40 trazos sobre una imagen de 1200 × 1000: el historial ocupa {} MB (entero serían {} MB), {} MB con poca memoria, y se deshacen hasta la imagen primera ({back})", all / MB, whole / MB, tight / MB), all < 24 * MB && tight < all && tight < 12 * MB && back && same_pictures(&tab.doc, &first)));
    }
    // The same for objects and text: the older steps keep only the objects and stories that
    // changed (the magazine of the samples: move an object, change a story, paint a shape, delete
    // an object, add one).
    {
        let mut tab = DocTab::new(crate::sample::sample_document(), None);
        set_undo_levels(100);
        let steps = 20usize;
        let mut before: Vec<Document> = vec![];
        for k in 0..steps {
            before.push(tab.doc.clone());
            tab.snapshot("Paso");
            match k % 5 {
                0 => {
                    if let Some(n) = tab.doc.pages[0].layers.first_mut().and_then(|l| l.children.first_mut()) {
                        n.transform_by(kurbo::Affine::translate((3.0, 2.0)));
                    }
                }
                1 => {
                    if let Some(p) = tab.doc.stories.first_mut().and_then(|s| s.paras.first_mut()) {
                        p.style = format!("Estilo {k}");
                    }
                }
                2 => {
                    if let Some(l) = tab.doc.pages[1].layers.first_mut() {
                        if let Some(Node { kind: Kind::Shape(s), .. }) = l.children.iter_mut().find(|n| matches!(n.kind, Kind::Shape(_))) {
                            s.fill = Paint::Solid(Rgba::hex(0x112233 + k as u32));
                        }
                    }
                }
                3 => {
                    if let Some(l) = tab.doc.pages[0].layers.first_mut() {
                        if l.children.len() > 3 {
                            l.children.pop();
                        }
                    }
                }
                _ => {
                    let id = tab.doc.new_id();
                    let geom = Geom::Rect { w: 30.0, h: 20.0, r: 0.0, rc: None, ck: None };
                    let n = Node::new(id, "Nueva", Kind::Shape(ShapeData { geom, fill: Paint::Solid(Rgba::BLACK), stroke: StrokeStyle::default(), xf: Xf::translate(10.0, 10.0), frame: false }));
                    if let Some(l) = tab.doc.pages[0].layers.first_mut() {
                        l.children.push(n);
                    }
                }
            }
            tab.maintain_history();
        }
        let last = tab.doc.clone();
        let cheap = tab.undo_cost.iter().filter(|c| !c.cuts.is_empty()).count();
        let kept: usize = tab.undo_cost.iter().map(|c| c.own).sum();
        let whole = cost_of(&last).own * steps;
        let mut exact = true;
        for k in (0..steps).rev() {
            exact &= tab.undo() && tab.doc == before[k];
            tab.maintain_history();
        }
        for k in 0..steps {
            let want = if k + 1 < steps { &before[k + 1] } else { &last };
            exact &= tab.redo() && tab.doc == *want;
            tab.maintain_history();
        }
        out.push((format!("pasos viejos con solo los objetos y textos que cambiaron: {cheap} de {steps} guardados así, {} KB (enteros serían {} KB), deshacer y rehacer devuelven el documento exacto ({exact})", kept / 1024, whole / 1024), cheap >= steps - HOT - 1 && kept * 3 < whole && exact));
    }
    // Deshacer y rehacer devuelven el documento aunque se hayan recortado pasos.
    {
        let mut tab = DocTab::new(shapes_doc(20, 6), None);
        set_undo_levels(5);
        for k in 0..9 {
            tab.snapshot(&format!("Paso {k}"));
            tab.doc.title = format!("Título {k}");
        }
        let capped = tab.undo.len() == 5 && tab.undo_cost.len() == 5;
        let first = tab.undo.first().map(|u| u.1.title.clone());
        let back = tab.undo() && tab.doc.title == "Título 7" && tab.undo_cost.len() == tab.undo.len();
        let fwd = tab.redo() && tab.doc.title == "Título 8" && tab.undo_cost.len() == tab.undo.len();
        set_undo_levels(100);
        out.push((format!("los niveles de deshacer de las preferencias se cumplen (quedan {}, el más viejo «{}»)", tab.undo.len(), first.unwrap_or_default()), capped && back && fwd));
    }
    // A document's own cost grows with what it holds.
    {
        let small = cost_of(&shapes_doc(10, 4));
        let big = cost_of(&shapes_doc(1000, 12));
        out.push((format!("el coste de un documento crece con su contenido ({} KB y {} KB; cada objeto ocupa {} bytes)", small.own / 1024, big.own / 1024, std::mem::size_of::<Node>()), big.own > small.own * 20 && big.own > 500_000));
    }
    // A scroll moves the view's last picture where it is: what stays is what drawing it moved
    // would give.
    {
        let (w, h) = (37u32, 23u32);
        let mut base = tiny_skia::Pixmap::new(w, h).expect("pixmap");
        for (i, p) in base.pixels_mut().iter_mut().enumerate() {
            let v = (i * 7 % 251) as u8;
            *p = tiny_skia::PremultipliedColorU8::from_rgba(v / 2, v / 3, v / 5, v.max(128)).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
        }
        let mut same = true;
        for (dx, dy) in [(5i64, 0i64), (-5, 0), (0, 4), (0, -4), (6, 3), (-6, 3), (6, -3), (-6, -3), (17, 11), (-17, -11)] {
            let mut want = tiny_skia::Pixmap::new(w, h).expect("pixmap");
            want.draw_pixmap(dx as i32, dy as i32, base.as_ref(), &tiny_skia::PixmapPaint { blend_mode: tiny_skia::BlendMode::Source, ..Default::default() }, tiny_skia::Transform::identity(), None);
            let mut got = base.clone();
            crate::canvas::shift_rows(got.data_mut(), w as usize, h as usize, dx, dy);
            for y in 0..h as i64 {
                for x in 0..w as i64 {
                    let (sx, sy) = (x - dx, y - dy);
                    if sx >= 0 && sy >= 0 && sx < w as i64 && sy < h as i64 && got.pixel(x as u32, y as u32) != want.pixel(x as u32, y as u32) {
                        same = false;
                    }
                }
            }
        }
        out.push(("el Lienzo se desplaza en su sitio igual que dibujándolo desplazado".to_string(), same));
    }
    // The limits follow the memory: more memory never means less.
    {
        let lo = share(24, 96 * MB, 1024 * MB);
        out.push((format!("los límites de memoria van entre su suelo y su techo ({} MB de historial)", lo / MB), (96 * MB..=1024 * MB).contains(&lo) && soft_limit() >= (768 * MB) as u64));
    }
    out
}

// ---------------------------------------------------------------------------------------------
// YADESIGN_TEST=memoria:<case>: edits made one after another while the footprint is told.

fn say(what: &str, app: &mut App, edits: usize) {
    let hist = app.docs.iter_mut().map(|t| t.history_bytes()).sum::<usize>();
    let steps: usize = app.docs.iter().map(|t| t.undo.len()).sum();
    let fp = footprint().map(mb).unwrap_or_else(|| "?".into());
    println!("YADESIGN_MEMORIA: {what}: {edits} cambios, memoria {fp}, historial {steps} pasos (~{} MB), documentos {}", hist / MB, app.docs.len());
}

/// `--studio pixel` with `YADESIGN_TEST=memoria:pix` makes 200 edits (one a frame) on a picture of
/// `YADESIGN_MEMORIA_MP` megapixels (12 by default); `--studio draw` with `memoria:vec` makes 200
/// edits on a drawing of 4000 shapes; `memoria:docs` opens eight documents and looks at each;
/// `--studio trace` with `memoria:trace` traces a photo of that size.
fn test_step(app: &mut App, ctx: &egui::Context) {
    let Ok(test) = std::env::var("YADESIGN_TEST") else { return };
    let Some(case) = test.strip_prefix("memoria:") else { return };
    let f = app.frame_no;
    match case {
        "pix" => {
            if f == 20 {
                let mp: f64 = std::env::var("YADESIGN_MEMORIA_MP").ok().and_then(|v| v.parse().ok()).unwrap_or(12.0);
                let (w, h) = (((mp * 1e6 * 4.0 / 3.0).sqrt()) as u32, ((mp * 1e6 * 3.0 / 4.0).sqrt()) as u32);
                let doc = crate::fileio::doc_from_pixmap(picture(w, h), "Grande");
                let id = doc.pages[0].layers[0].children[0].id;
                app.docs.push(DocTab::new(doc, None));
                app.active = app.docs.len() - 1;
                app.persona = crate::app::Persona::Pixel;
                app.docs[app.active].sel = vec![id];
                say("antes", app, 0);
            } else if (21..=220).contains(&f) {
                let k = f - 21;
                let Some(id) = app.tab().and_then(|t| t.active_pixel()) else { return };
                app.pixel_op_on(id, "Prueba", &move |pm| {
                    let n = pm.pixels().len();
                    pm.pixels_mut()[(k as usize * 7919) % n] = tiny_skia::PremultipliedColorU8::from_rgba(200, 10, 10, 255).unwrap_or(tiny_skia::PremultipliedColorU8::TRANSPARENT);
                });
                if (k + 1) % 40 == 0 {
                    say("imagen", app, k as usize + 1);
                }
            }
        }
        "vec" => {
            if f == 20 {
                let doc = shapes_doc(4000, 24);
                app.docs.push(DocTab::new(doc, None));
                app.active = app.docs.len() - 1;
                app.persona = crate::app::Persona::Vector;
                say("antes", app, 0);
            } else if f == 21 {
                // All the edits in one frame: drawing 4000 shapes takes the frames too long.
                for k in 0..200usize {
                    app.edit("Prueba", |t| {
                        let id = t.doc.pages[0].layers[0].children[(k * 31) % 4000].id;
                        if let Some(n) = t.doc.get_mut(id) {
                            n.transform_by(kurbo::Affine::translate((0.5, 0.25)));
                        }
                    });
                    // (What the program does between frames.)
                    if !old_way() {
                        if let Some(t) = app.tab_mut() {
                            t.maintain_history();
                        }
                    }
                    if (k + 1) % 40 == 0 {
                        say("dibujo", app, k + 1);
                    }
                }
                // Nothing to show: the run ends here, its peak told by the system.
                std::process::exit(0);
            }
        }
        // `--studio trace`: a photo of `YADESIGN_MEMORIA_MP` megapixels traced (the peak is what the
        // run's `maximum resident set size` and `peak memory footprint` tell).
        "trace" => {
            if f == 20 {
                let mp: f64 = std::env::var("YADESIGN_MEMORIA_MP").ok().and_then(|v| v.parse().ok()).unwrap_or(12.0);
                let (w, h) = (((mp * 1e6 * 4.0 / 3.0).sqrt()) as u32, ((mp * 1e6 * 3.0 / 4.0).sqrt()) as u32);
                let doc = crate::fileio::doc_from_pixmap(crate::raster::landscape(w, h, false), "Grande");
                app.docs.push(DocTab::new(doc, None));
                app.active = app.docs.len() - 1;
                app.persona = crate::app::Persona::Trace;
                say("antes", app, 0);
            } else if f == 250 {
                say("después", app, 0);
            }
        }
        "docs" => {
            if (20..28).contains(&f) {
                app.open_sample(crate::app::Persona::Layout);
                say("abierto", app, f as usize - 19);
            } else if (40..80).contains(&f) && f % 5 == 0 {
                app.active = ((f - 40) / 5) as usize % app.docs.len();
            } else if f == 100 {
                say("revisados", app, 0);
                free_memory(app);
            } else if f == 110 {
                say("liberado", app, 0);
            }
        }
        _ => {}
    }
    let _ = ctx;
}
