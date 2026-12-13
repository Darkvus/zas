//! Putting text and pictures on the Windows clipboard.

use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, IsClipboardFormatAvailable, OpenClipboard,
    SetClipboardData,
};
use windows::Win32::System::Memory::{
    GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock, GMEM_MOVEABLE,
};

/// Another program may hold the clipboard for a moment.
const TRIES: u32 = 5;
const WAIT: Duration = Duration::from_millis(15);

const CF_DIB: u32 = 8;
const CF_UNICODETEXT: u32 = 13;

pub fn copy_text(text: &str) -> Result<(), String> {
    let bytes: Vec<u8> = text
        .encode_utf16()
        .chain([0])
        .flat_map(u16::to_le_bytes)
        .collect();
    put(CF_UNICODETEXT, &bytes)
}

/// The text on the clipboard, if there is any.
pub fn read_text() -> Option<String> {
    // SAFETY: no input but the format.
    if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) }.is_err() {
        return None;
    }
    open_checked().ok()?;
    let _open = Open;
    // SAFETY: the clipboard is open; the memory behind the handle is locked only
    // while it is read, and not read past its size.
    unsafe {
        let handle = GetClipboardData(CF_UNICODETEXT).ok()?;
        let global = HGLOBAL(handle.0);
        let pointer = GlobalLock(global).cast::<u16>();
        if pointer.is_null() {
            return None;
        }
        let slice = std::slice::from_raw_parts(pointer, GlobalSize(global) / 2);
        let end = slice
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(slice.len());
        let text = String::from_utf16_lossy(&slice[..end]);
        // Fails with "no error" once the lock count reaches zero.
        GlobalUnlock(global).ok();
        Some(text)
    }
}

/// Copies a picture of `width` x `height` pixels, given as rows of RGBA from the top.
pub fn copy_image(width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    put(CF_DIB, &dib(width, height, rgba)?)
}

/// A device independent bitmap: 24 bits per pixel, rows from the bottom, each row
/// padded to four bytes. Every program that reads pictures understands it.
fn dib(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let (w, h) = (width as usize, height as usize);
    if w == 0 || h == 0 || rgba.len() != w * h * 4 {
        return Err(format!(
            "{} bytes are not a {width}x{height} picture",
            rgba.len()
        ));
    }
    let stride = (w * 3).div_ceil(4) * 4;
    let size = u32::try_from(stride * h).map_err(|_| "the picture is too large")?;
    let mut out = Vec::with_capacity(40 + stride * h);
    out.extend(40u32.to_le_bytes()); // size of this header
    out.extend(width.to_le_bytes());
    out.extend(height.to_le_bytes()); // positive: rows start at the bottom
    out.extend(1u16.to_le_bytes()); // planes
    out.extend(24u16.to_le_bytes()); // bits per pixel
    out.extend(0u32.to_le_bytes()); // BI_RGB, not compressed
    out.extend(size.to_le_bytes());
    out.extend([0u8; 16]); // resolution and palette: unused
    for row in rgba.chunks_exact(w * 4).rev() {
        for pixel in row.chunks_exact(4) {
            out.extend([pixel[2], pixel[1], pixel[0]]);
        }
        out.extend(std::iter::repeat_n(0u8, stride - w * 3));
    }
    Ok(out)
}

/// Closes the clipboard when dropped.
struct Open;

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: only constructed while this thread has the clipboard open.
        if let Err(error) = unsafe { CloseClipboard() } {
            eprintln!("Cannot close the clipboard: {error}");
        }
    }
}

/// Opens the clipboard, which another program may hold for a moment. Pair with
/// `Open`, which closes it.
fn open_checked() -> Result<(), windows::core::Error> {
    let mut opened = Err(windows::core::Error::empty());
    for _ in 0..TRIES {
        // SAFETY: no window owns the clipboard; the call has no other inputs.
        opened = unsafe { OpenClipboard(None) };
        if opened.is_ok() {
            break;
        }
        thread::sleep(WAIT);
    }
    opened
}

fn put(format: u32, bytes: &[u8]) -> Result<(), String> {
    open_checked().map_err(|error| format!("the clipboard is in use: {error}"))?;
    let _open = Open;
    // SAFETY: the clipboard is open. `memory` is ours until `SetClipboardData`
    // succeeds, from then on the system owns it; the lock covers the whole copy.
    unsafe {
        EmptyClipboard().map_err(|error| error.to_string())?;
        let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len()).map_err(|error| error.to_string())?;
        let target = GlobalLock(memory).cast::<u8>();
        if target.is_null() {
            free(memory);
            return Err("cannot lock the memory for the clipboard".into());
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), target, bytes.len());
        // Fails with "no error" once the lock count reaches zero.
        GlobalUnlock(memory).ok();
        if let Err(error) = SetClipboardData(format, Some(HANDLE(memory.0))) {
            free(memory);
            return Err(error.to_string());
        }
    }
    Ok(())
}

/// # Safety
/// `memory` must be a block from `GlobalAlloc` that nothing else owns.
unsafe fn free(memory: HGLOBAL) {
    if let Err(error) = GlobalFree(Some(memory)) {
        eprintln!("Cannot free memory: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_a_bottom_up_bgr_bitmap_with_padded_rows() {
        // 2 x 2: red, green / blue, white.
        let rgba = [
            255, 0, 0, 255, 0, 255, 0, 255, //
            0, 0, 255, 255, 255, 255, 255, 255,
        ];
        let dib = dib(2, 2, &rgba).unwrap();
        assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40);
        assert_eq!(u32::from_le_bytes(dib[4..8].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(dib[8..12].try_into().unwrap()), 2);
        assert_eq!(u16::from_le_bytes(dib[14..16].try_into().unwrap()), 24);
        // A row is 6 bytes of pixels and 2 of padding; the bottom row comes first.
        let size = u32::from_le_bytes(dib[20..24].try_into().unwrap());
        assert_eq!(size, 16);
        assert_eq!(&dib[40..48], &[255, 0, 0, 255, 255, 255, 0, 0]);
        assert_eq!(&dib[48..56], &[0, 0, 255, 0, 255, 0, 0, 0]);
        assert_eq!(dib.len(), 56);
    }

    #[test]
    fn refuses_data_that_is_not_the_stated_picture() {
        assert!(dib(2, 2, &[0; 15]).is_err());
        assert!(dib(0, 2, &[]).is_err());
    }
}
