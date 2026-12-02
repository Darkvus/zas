//! The icon of an installed application, as the shell draws it.

use windows::core::{Interface, HSTRING};
use windows::Win32::Foundation::SIZE;
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows::Win32::UI::Shell::{
    IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
    SIIGBF_ICONONLY,
};

use super::apps::Com;

/// Side of the square icon, in pixels. The list shows it at about half of this.
pub const SIZE_PX: i32 = 64;

/// The width and the height as two little-endian numbers, then the pixels: four
/// bytes each, RGBA, rows from the top.
pub fn app_icon(app_id: &str) -> Result<Vec<u8>, String> {
    let _com = Com::init().map_err(|error| error.to_string())?;
    // SAFETY: COM is initialised; every handle is released by the guards below.
    unsafe {
        let name = HSTRING::from(format!("shell:AppsFolder\\{app_id}"));
        let item: IShellItem =
            SHCreateItemFromParsingName(&name, None).map_err(|error| error.to_string())?;
        let factory: IShellItemImageFactory = item.cast().map_err(|error| error.to_string())?;
        let handle = factory
            .GetImage(
                SIZE {
                    cx: SIZE_PX,
                    cy: SIZE_PX,
                },
                SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
            )
            .map_err(|error| error.to_string())?;
        let bitmap = Bitmap(handle);
        pixels(&bitmap)
    }
}

struct Bitmap(HBITMAP);

impl Drop for Bitmap {
    fn drop(&mut self) {
        // SAFETY: the bitmap came from `GetImage` and is deleted once.
        unsafe { DeleteObject(self.0.into()).ok().ok() };
    }
}

/// # Safety
/// `bitmap` must be a valid bitmap that no device context has selected.
unsafe fn pixels(bitmap: &Bitmap) -> Result<Vec<u8>, String> {
    let mut header = BITMAP::default();
    if GetObjectW(
        bitmap.0.into(),
        size_of::<BITMAP>() as i32,
        Some((&raw mut header).cast()),
    ) == 0
    {
        return Err("cannot read the icon".into());
    }
    let (w, h) = (header.bmWidth, header.bmHeight);
    if w <= 0 || h <= 0 || w > 512 || h > 512 {
        return Err("the icon has an odd size".into());
    }
    let screen = GetDC(None);
    let memory = CreateCompatibleDC(Some(screen));
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut data = vec![0u8; w as usize * h as usize * 4];
    let rows = GetDIBits(
        memory,
        bitmap.0,
        0,
        h as u32,
        Some(data.as_mut_ptr().cast()),
        &mut info,
        DIB_RGB_COLORS,
    );
    DeleteDC(memory).ok().ok();
    ReleaseDC(None, screen);
    if rows == 0 {
        return Err("cannot read the pixels of the icon".into());
    }
    // Blue, green, red, alpha. Some icons come without alpha at all.
    let has_alpha = data.chunks_exact(4).any(|pixel| pixel[3] != 0);
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
        if !has_alpha {
            pixel[3] = 255;
        }
    }
    let mut bytes = Vec::with_capacity(8 + data.len());
    bytes.extend((w as u32).to_le_bytes());
    bytes.extend((h as u32).to_le_bytes());
    bytes.extend(data);
    Ok(bytes)
}
