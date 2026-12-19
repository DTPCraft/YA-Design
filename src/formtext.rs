//! Form's text frames as professional page layout sets them:
//! - «Equilibrar columnas» (Opciones de marco de texto): in the frame a story ends in, the text
//!   is shared out among the columns so they end at the same depth;
//! - «Encajar marco a contenido» (Objeto ▸ Encaje) on a text frame: as tall as the text it holds
//!   (its top stays): shorter when the text ends higher up (its columns even), taller when the
//!   story doesn't fit and it's the story's last frame; a frame the text goes on from keeps the
//!   lines it holds.

use crate::compose::{compose_story, StoryLayout};
use crate::model::*;
use crate::text::FontDb;
use std::collections::HashMap;

/// The frame `out`'s text ends in (the last one with lines).
fn ending_frame(out: &StoryLayout) -> Option<u64> {
    out.frames.iter().rev().find(|f| !f.lines.is_empty()).map(|f| f.node)
}

/// `story` set with frame `fid` `h` points tall, when its text then ends in that frame and fits.
fn fits_in(doc: &Document, fonts: &FontDb, story: &Story, fid: u64, h: f64) -> Option<StoryLayout> {
    let l = compose_story(doc, fonts, story, Some((fid, h)));
    (!l.overset && ending_frame(&l) == Some(fid)).then_some(l)
}

/// The lowest height between `lo` (too low) and `hi` (enough; `best` is its layout, when known)
/// that frame `fid` can have with the story still ending in it, to half a point; with its layout.
fn lowest(doc: &Document, fonts: &FontDb, story: &Story, fid: u64, mut lo: f64, mut hi: f64, mut best: Option<StoryLayout>) -> (f64, Option<StoryLayout>) {
    for _ in 0..16 {
        if hi - lo <= 0.5 {
            break;
        }
        let mid = (lo + hi) / 2.0;
        match fits_in(doc, fonts, story, fid, mid) {
            Some(l) => {
                hi = mid;
                best = Some(l);
            }
            None => lo = mid,
        }
    }
    (hi, best)
}

/// Whether frame `t` is one whose height these work out (a frame of text in lines, not one that
/// grows with its text).
fn plain_frame(t: &TextData) -> bool {
    t.kind == TextKind::Frame && !t.opts.autosize && t.opts.path.is_none()
}

/// Balanced columns (`FrameOpts::balance`): the frame the story ends in is set as short as it can
/// be with the text still ending in it, so its columns end at the same depth. Nothing changes
/// while the text doesn't fit.
pub fn balance(doc: &Document, fonts: &FontDb, story: &Story, out: &mut StoryLayout) {
    if out.overset {
        return;
    }
    let Some(fid) = ending_frame(out) else { return };
    let Some(Node { kind: Kind::Text(t), .. }) = doc.get(fid) else { return };
    if !t.opts.balance || t.columns < 2 || !plain_frame(t) {
        return;
    }
    let top = t.opts.insets.map(|i| i[0]).unwrap_or(t.inset);
    if let (_, Some(l)) = lowest(doc, fonts, story, fid, top + 1.0, t.h, None) {
        *out = l;
    }
}

/// «Encajar marco a contenido» for the text frames among `ids`: each one's new height.
pub fn fit_heights(doc: &Document, fonts: &FontDb, layouts: &HashMap<u64, StoryLayout>, ids: &[u64]) -> Vec<(u64, f64)> {
    let mut out = vec![];
    for &id in ids {
        let Some(Node { kind: Kind::Text(t), .. }) = doc.get(id) else { continue };
        if !plain_frame(t) {
            continue;
        }
        let Some(story) = doc.story(t.story) else { continue };
        let fresh;
        let l = match layouts.get(&t.story) {
            Some(l) => l,
            None => {
                fresh = crate::text::layout_story(doc, fonts, story);
                &fresh
            }
        };
        let [top, _, bottom, _] = t.opts.insets.unwrap_or([t.inset; 4]);
        let Some(fl) = l.frame(id) else { continue };
        let h = if l.overset && story.frames.last() == Some(&id) {
            // Taller until the story fits (when some height lets it).
            let mut hi = t.h.max(top + bottom + 12.0);
            let mut found = None;
            for _ in 0..8 {
                hi *= 2.0;
                if let Some(x) = fits_in(doc, fonts, story, id, hi) {
                    found = Some(x);
                    break;
                }
            }
            let Some(x) = found else { continue };
            lowest(doc, fonts, story, id, t.h, hi, Some(x)).0
        } else if !l.overset && ending_frame(l) == Some(id) {
            lowest(doc, fonts, story, id, top + 1.0, t.h, None).0
        } else if !fl.lines.is_empty() {
            // The text goes on in another frame: as deep as its lines go.
            fl.lines.iter().map(|ln| ln.bottom).fold(0.0, f64::max) + bottom
        } else {
            continue;
        };
        if (h - t.h).abs() > 0.01 {
            out.push((id, h.max(4.0)));
        }
    }
    out
}

/// The heights `fit_heights` worked out, given to their frames.
pub fn set_heights(doc: &mut Document, heights: &[(u64, f64)]) {
    for (id, h) in heights {
        if let Some(Node { kind: Kind::Text(t), .. }) = doc.get_mut(*id) {
            t.h = *h;
        }
    }
}
