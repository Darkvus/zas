//! A picture of part of the screen, and where the windows are.

use windows::core::BOOL;
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Dwm::{
    DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetClassNameW, GetSystemMetrics, GetWindowTextLengthW, IsIconic, IsWindowVisible,
    SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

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

/// Where the screens are together: the corner and the size of the virtual screen.
pub fn virtual_screen() -> (i32, i32, u32, u32) {
    // SAFETY: the calls take a constant and return a number.
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            u32::try_from(GetSystemMetrics(SM_CXVIRTUALSCREEN)).unwrap_or(0),
            u32::try_from(GetSystemMetrics(SM_CYVIRTUALSCREEN)).unwrap_or(0),
        )
    }
}

/// A window on the screen: where it is, in pixels of the virtual screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Windows that the user sees, from the one on top down. Minimised, hidden,
/// cloaked (on another virtual desktop) and untitled windows are left out, and so
/// are the desktop itself and the taskbar.
pub fn visible_windows() -> Vec<Placed> {
    unsafe extern "system" fn each(window: HWND, found: LPARAM) -> BOOL {
        // SAFETY: `found` is the address of the vector passed below, which lives
        // for the whole of `EnumWindows`.
        let found = unsafe { &mut *(found.0 as *mut Vec<Placed>) };
        if let Some(placed) = placed(window) {
            found.push(placed);
        }
        true.into()
    }
    let mut found: Vec<Placed> = Vec::new();
    // SAFETY: the callback only runs during the call and the vector outlives it.
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize)) };
    found
}

fn placed(window: HWND) -> Option<Placed> {
    // SAFETY: every call receives a handle that the enumeration just gave, and
    // buffers that are as large as the sizes passed with them.
    unsafe {
        if !IsWindowVisible(window).as_bool() || IsIconic(window).as_bool() {
            return None;
        }
        if GetWindowTextLengthW(window) == 0 {
            return None;
        }
        let mut class = [0u16; 64];
        let length = GetClassNameW(window, &mut class);
        let class = String::from_utf16_lossy(&class[..usize::try_from(length).unwrap_or(0)]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
            return None;
        }
        let mut cloaked = 0u32;
        let _ = DwmGetWindowAttribute(
            window,
            DWMWA_CLOAKED,
            (&mut cloaked as *mut u32).cast(),
            size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return None;
        }
        // The frame that is drawn, without the invisible borders of Windows 10 and 11.
        let mut frame = RECT::default();
        DwmGetWindowAttribute(
            window,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            (&mut frame as *mut RECT).cast(),
            size_of::<RECT>() as u32,
        )
        .ok()?;
        let (width, height) = (frame.right - frame.left, frame.bottom - frame.top);
        (width > 8 && height > 8).then_some(Placed {
            x: frame.left,
            y: frame.top,
            width,
            height,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Needs a desktop session, so it runs on request: `cargo test -- --ignored`.
    #[test]
    #[ignore = "needs a desktop"]
    fn finds_the_windows_of_a_desktop() {
        let windows = visible_windows();
        println!("{} windows, first: {:?}", windows.len(), windows.first());
        assert!(!windows.is_empty());
        let (_, _, width, height) = virtual_screen();
        assert!(width > 0 && height > 0);
    }
}
