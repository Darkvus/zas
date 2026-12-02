//! A picture of part of the screen.

use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, CAPTUREBLT, DIB_RGB_COLORS,
    HBITMAP, HDC, SRCCOPY,
};

pub struct Frame {
    pub width: u32,
    pub height: u32,
    /// Rows from the top, four bytes a pixel, fully opaque.
    pub rgba: Vec<u8>,
}

/// Releases a screen context when dropped.
struct Screen(HDC);

impl Drop for Screen {
    fn drop(&mut self) {
        // SAFETY: the context came from `GetDC(None)` and is released once.
        unsafe { ReleaseDC(None, self.0) };
    }
}

struct Memory(HDC);

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: the context came from `CreateCompatibleDC` and is deleted once.
        unsafe { DeleteDC(self.0).ok().ok() };
    }
}

struct Bitmap(HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: the bitmap came from `CreateCompatibleBitmap`, no context holds it.
        unsafe { DeleteObject(self.0.into()).ok().ok() };
    }
}

/// Copies the rectangle at (`x`, `y`) of `width` x `height` pixels of the virtual
/// screen, as Windows draws it now.
pub fn capture(x: i32, y: i32, width: u32, height: u32) -> Result<Frame, String> {
    let (w, h) = (
        i32::try_from(width).map_err(|_| "the screen is too wide")?,
        i32::try_from(height).map_err(|_| "the screen is too tall")?,
    );
    // SAFETY: each handle is checked and released by the guards above; `pixels`
    // has exactly the size that `GetDIBits` is told to fill.
    unsafe {
        let screen = Screen(GetDC(None));
        if screen.0.is_invalid() {
            return Err("cannot read the screen".into());
        }
        let memory = Memory(CreateCompatibleDC(Some(screen.0)));
        let bitmap = Bitmap(CreateCompatibleBitmap(screen.0, w, h));
        if memory.0.is_invalid() || bitmap.0.is_invalid() {
            return Err("cannot allocate a picture of the screen".into());
        }
        let previous = SelectObject(memory.0, bitmap.0.into());
        // CAPTUREBLT also takes windows that are layered, such as menus.
        let copied = BitBlt(
            memory.0,
            0,
            0,
            w,
            h,
            Some(screen.0),
            x,
            y,
            SRCCOPY | CAPTUREBLT,
        );
        SelectObject(memory.0, previous);
        copied.map_err(|error| error.to_string())?;

        let mut info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                // Negative: rows from the top.
                biHeight: -h,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; width as usize * height as usize * 4];
        let rows = GetDIBits(
            memory.0,
            bitmap.0,
            0,
            height,
            Some(pixels.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        if rows == 0 {
            return Err("cannot read the pixels of the screen".into());
        }
        // Windows gives blue, green, red and an unused byte.
        for pixel in pixels.chunks_exact_mut(4) {
            pixel.swap(0, 2);
            pixel[3] = 255;
        }
        Ok(Frame {
            width,
            height,
            rgba: pixels,
        })
    }
}
