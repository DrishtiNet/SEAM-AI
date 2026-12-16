//! Read only the explicitly focused, external top-level X11 window.
//! Fail closed rather than falling back to the root display.
use seam_core::{Cancel, CaptureError, Frame};
use x11rb::{
    connection::Connection,
    protocol::xproto::{self, AtomEnum, ConnectionExt, ImageFormat, MapState, VisualClass},
    rust_connection::RustConnection,
};

fn channel(value: u32, mask: u32) -> u8 {
    let shift = mask.trailing_zeros();
    (((value & mask) >> shift) * 255 / (mask >> shift)) as u8
}
fn active(c: &RustConnection, root: u32) -> Option<u32> {
    let atom = c
        .intern_atom(true, b"_NET_ACTIVE_WINDOW")
        .ok()?
        .reply()
        .ok()?
        .atom;
    if atom == 0 {
        return None;
    }
    let r = c
        .get_property(false, root, atom, AtomEnum::WINDOW, 0, 1)
        .ok()?
        .reply()
        .ok()?;
    let win = r.value32()?.next()?;
    (win != 0 && win != root).then_some(win)
}
pub fn snapshot() -> Result<u32, CaptureError> {
    let display = std::env::var("DISPLAY").map_err(|_| CaptureError::Unsupported)?;
    if !display.starts_with(':') && !display.starts_with("unix:") {
        return Err(CaptureError::Unsupported);
    }
    let (c, s) = x11rb::connect(None).map_err(|_| CaptureError::Unsupported)?;
    active(&c, c.setup().roots[s].root).ok_or(CaptureError::Unavailable)
}
pub fn capture(expected: u32, cancel: &Cancel) -> Result<Frame, CaptureError> {
    use CaptureError::*;
    let (c, s) = x11rb::connect(None).map_err(|_| Unsupported)?;
    let setup = c.setup();
    let screen = &setup.roots[s];
    let win = active(&c, screen.root).ok_or(Unavailable)?;
    if win != expected {
        return Err(Unavailable);
    }
    let pid = c
        .intern_atom(true, b"_NET_WM_PID")
        .map_err(|_| Unavailable)?
        .reply()
        .map_err(|_| Unavailable)?
        .atom;
    if pid == 0 {
        return Err(Unavailable);
    }
    let owner = c
        .get_property(false, win, pid, AtomEnum::CARDINAL, 0, 1)
        .map_err(|_| Unavailable)?
        .reply()
        .map_err(|_| Unavailable)?;
    if owner
        .value32()
        .and_then(|mut v| v.next())
        .is_none_or(|p| p == 0 || p == std::process::id())
    {
        return Err(Unavailable);
    }
    let a = c
        .get_window_attributes(win)
        .map_err(|_| Unavailable)?
        .reply()
        .map_err(|_| Unavailable)?;
    if a.map_state != MapState::VIEWABLE {
        return Err(Unavailable);
    }
    let geo = c
        .get_geometry(win)
        .map_err(|_| Unavailable)?
        .reply()
        .map_err(|_| Unavailable)?;
    let (w, h) = (u32::from(geo.width), u32::from(geo.height));
    if w == 0 || h == 0 || w * h > 4096 * 4096 {
        return Err(Unsupported);
    }
    let visual = screen
        .allowed_depths
        .iter()
        .flat_map(|d| &d.visuals)
        .find(|v| v.visual_id == a.visual && v.class == VisualClass::TRUE_COLOR)
        .ok_or(Unsupported)?;
    let masks = [visual.red_mask, visual.green_mask, visual.blue_mask];
    if masks.contains(&0) {
        return Err(Unsupported);
    }
    let fmt = setup
        .pixmap_formats
        .iter()
        .find(|p| p.depth == geo.depth)
        .ok_or(Unsupported)?;
    let bpp = usize::from(fmt.bits_per_pixel / 8);
    if !matches!(bpp, 2..=4) || fmt.scanline_pad == 0 {
        return Err(Unsupported);
    }
    let pad = usize::from(fmt.scanline_pad / 8).max(1);
    let stride = (w as usize * bpp).div_ceil(pad) * pad;
    if cancel.is_cancelled() {
        return Err(Cancelled);
    }
    let pixels = c
        .get_image(
            ImageFormat::Z_PIXMAP,
            win,
            0,
            0,
            geo.width,
            geo.height,
            u32::MAX,
        )
        .map_err(|_| Failed)?
        .reply()
        .map_err(|_| Unavailable)?;
    if pixels.visual != a.visual
        || pixels.data.len() < stride * h as usize
        || active(&c, screen.root) != Some(win)
    {
        return Err(Unavailable);
    }
    let le = setup.image_byte_order == xproto::ImageOrder::LSB_FIRST;
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for row in pixels.data.chunks_exact(stride).take(h as usize) {
        if cancel.is_cancelled() {
            return Err(Cancelled);
        }
        for pixel in row.chunks_exact(bpp).take(w as usize) {
            let mut bytes = [0; 4];
            let value = if le {
                bytes[..bpp].copy_from_slice(pixel);
                u32::from_le_bytes(bytes)
            } else {
                bytes[4 - bpp..].copy_from_slice(pixel);
                u32::from_be_bytes(bytes)
            };
            out.extend(masks.map(|mask| channel(value, mask)));
            out.push(255)
        }
    }
    Frame::new(w, h, out)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scales_truecolor_channels() {
        assert_eq!(channel(0xf800, 0xf800), 255);
        assert_eq!(channel(0x7f0000, 0xff0000), 127);
        assert_eq!(channel(0, 0x0000ff), 0)
    }
}
