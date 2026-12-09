use anyhow::{Result, anyhow, bail};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::{mem::size_of, ptr::null_mut};
use windows_sys::Win32::{
    Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CAPTUREBLT, CreateCompatibleDC,
        CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC,
        SRCCOPY, SelectObject,
    },
    UI::{
        HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext},
        WindowsAndMessaging::{
            GetSystemMetrics, SM_CXSCREEN, SM_CXVIRTUALSCREEN, SM_CYSCREEN, SM_CYVIRTUALSCREEN,
            SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
        },
    },
};

pub fn capture(display: &str) -> Result<Value> {
    let all = match display {
        "all" => true,
        "primary" => false,
        _ => bail!("display must be all or primary"),
    };
    // This runs on a blocking worker; do not alter the tray thread's DPI context.
    let old_dpi =
        unsafe { SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    let result = (|| -> Result<Value> {
        let (x, y, width, height) = unsafe {
            if all {
                (
                    GetSystemMetrics(SM_XVIRTUALSCREEN),
                    GetSystemMetrics(SM_YVIRTUALSCREEN),
                    GetSystemMetrics(SM_CXVIRTUALSCREEN),
                    GetSystemMetrics(SM_CYVIRTUALSCREEN),
                )
            } else {
                (
                    0,
                    0,
                    GetSystemMetrics(SM_CXSCREEN),
                    GetSystemMetrics(SM_CYSCREEN),
                )
            }
        };
        if width <= 0 || height <= 0 {
            bail!("No interactive display available")
        }
        let byte_count = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(4))
            .ok_or_else(|| anyhow!("Display dimensions overflow"))?;
        let rgb = unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                bail!("GetDC failed: {}", std::io::Error::last_os_error())
            }
            let mem = CreateCompatibleDC(screen);
            if mem.is_null() {
                let err = std::io::Error::last_os_error();
                ReleaseDC(null_mut(), screen);
                bail!("CreateCompatibleDC failed: {err}")
            }
            let mut info: BITMAPINFO = std::mem::zeroed();
            info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            info.bmiHeader.biWidth = width;
            info.bmiHeader.biHeight = -height;
            info.bmiHeader.biPlanes = 1;
            info.bmiHeader.biBitCount = 32;
            info.bmiHeader.biCompression = BI_RGB;
            let mut bits = null_mut();
            let bmp = CreateDIBSection(screen, &info, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
            let result = (|| -> Result<Vec<u8>> {
                if bmp.is_null() || bits.is_null() {
                    bail!(
                        "CreateDIBSection failed: {}",
                        std::io::Error::last_os_error()
                    )
                }
                let original = SelectObject(mem, bmp);
                if original.is_null() {
                    bail!("SelectObject failed: {}", std::io::Error::last_os_error())
                }
                let copied = BitBlt(mem, 0, 0, width, height, screen, x, y, SRCCOPY | CAPTUREBLT);
                let err = std::io::Error::last_os_error();
                GdiFlush();
                SelectObject(mem, original);
                if copied == 0 {
                    bail!("Screen capture failed: {err}")
                }
                let pixels = std::slice::from_raw_parts(bits.cast::<u8>(), byte_count);
                let mut rgb = Vec::with_capacity(byte_count / 4 * 3);
                for bgrx in pixels.chunks_exact(4) {
                    rgb.extend_from_slice(&[bgrx[2], bgrx[1], bgrx[0]]);
                }
                Ok(rgb)
            })();
            if !bmp.is_null() {
                DeleteObject(bmp);
            }
            DeleteDC(mem);
            ReleaseDC(null_mut(), screen);
            result?
        };
        let mut png_bytes = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut png_bytes, width as u32, height as u32);
            encoder.set_color(png::ColorType::Rgb);
            encoder.set_depth(png::BitDepth::Eight);
            encoder.set_compression(png::Compression::Fast);
            let mut writer = encoder.write_header()?;
            writer.write_image_data(&rgb)?;
        }
        Ok(json!({
            "display": if all { "all" } else { "primary" },
            "x": x, "y": y, "width": width, "height": height,
            "mimeType": "image/png", "bytes": png_bytes.len(),
            "_image": STANDARD.encode(&png_bytes)
        }))
    })();
    if !old_dpi.is_null() {
        unsafe {
            SetThreadDpiAwarenessContext(old_dpi);
        }
    }
    result
}
