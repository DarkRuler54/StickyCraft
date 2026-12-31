//! User-initiated screen region selection. No desktop pixels are read while
//! choosing a rectangle. All selection feedback comes from a temporary overlay.

use image::RgbaImage;
use std::ptr::{null, null_mut};
use windows_sys::{
    core::w,
    Win32::{
        Foundation::{HWND, POINT, RECT},
        Graphics::{Dwm::DwmFlush, Gdi::*},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

const KEY_COLOR: u32 = 0xff00ff;
const SELECT_ERROR: &str = "Bildschirmbereich konnte nicht ausgewählt werden.";
const READ_ERROR: &str = "Bildschirmbereich konnte nicht aufgenommen werden.";

// Mouse positions in MSG.pt are screen coordinates. Keep the negative origins
// of monitors above or to the left of the primary display.
fn area(a: POINT, b: POINT, desktop: RECT) -> Option<RECT> {
    let r = RECT {
        left: a.x.min(b.x).max(desktop.left),
        top: a.y.min(b.y).max(desktop.top),
        right: a.x.max(b.x).saturating_add(1).min(desktop.right),
        bottom: a.y.max(b.y).saturating_add(1).min(desktop.bottom),
    };
    (r.right.saturating_sub(r.left) > 1 && r.bottom.saturating_sub(r.top) > 1).then_some(r)
}

/// Run on the window thread in response to an explicit click, after hiding
/// the calling window. Cancel returns Ok(None), with no screen read.
pub fn select() -> Result<Option<RgbaImage>, String> {
    // SAFETY: this thread owns the temporary window and class. No callbacks
    // receive pointers to Rust state. All handles are released on loop exit.
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
        let width = GetSystemMetrics(SM_CXVIRTUALSCREEN);
        let height = GetSystemMetrics(SM_CYVIRTUALSCREEN);
        let desktop = RECT {
            left: x,
            top: y,
            right: x + width,
            bottom: y + height,
        };
        let class = WNDCLASSW {
            lpfnWndProc: Some(DefWindowProcW),
            hInstance: GetModuleHandleW(null()),
            hCursor: LoadCursorW(null_mut(), IDC_CROSS),
            lpszClassName: w!("StickyCraft.RegionSelector"),
            ..Default::default()
        };
        if width <= 0 || height <= 0 || RegisterClassW(&class) == 0 {
            return Err(SELECT_ERROR.into());
        }
        let hwnd = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST,
            class.lpszClassName,
            w!("StickyCraft"),
            WS_POPUP,
            x,
            y,
            width,
            height,
            null_mut(),
            null_mut(),
            class.hInstance,
            null(),
        );
        let selection = if hwnd.is_null() {
            Err(SELECT_ERROR.into())
        } else {
            let result = drag(hwnd, desktop);
            if GetCapture() == hwnd {
                ReleaseCapture();
            }
            if IsWindow(hwnd) != 0 {
                ShowWindow(hwnd, SW_HIDE);
                DestroyWindow(hwnd);
            }
            result
        };
        UnregisterClassW(class.lpszClassName, class.hInstance);
        if let Some(rect) = selection? {
            // Wait for composition to remove the overlay before copying pixels.
            if DwmFlush() < 0 {
                return Err(READ_ERROR.into());
            }
            return read_region(rect).map(Some);
        }
        Ok(None)
    }
}

unsafe fn drag(hwnd: HWND, desktop: RECT) -> Result<Option<RECT>, String> {
    // Timer wakes the filtered message loop if a focus change arrives as a
    // sent message. The window owns the timer and destroys it on close.
    if SetLayeredWindowAttributes(hwnd, KEY_COLOR, 135, LWA_ALPHA | LWA_COLORKEY) == 0
        || SetTimer(hwnd, 1, 100, None) == 0
    {
        return Err(SELECT_ERROR.into());
    }
    ShowWindow(hwnd, SW_SHOW);
    SetForegroundWindow(hwnd);
    InvalidateRect(hwnd, null(), 0);
    let mut msg = MSG::default();
    let mut start = None;
    let mut current = None;
    loop {
        match GetMessageW(&mut msg, hwnd, 0, 0) {
            -1 => return Err(SELECT_ERROR.into()),
            0 => {
                PostQuitMessage(msg.wParam as i32);
                return Ok(None);
            }
            _ => {}
        }
        if GetForegroundWindow() != hwnd || (start.is_some() && GetCapture() != hwnd) {
            return Ok(None);
        }
        match msg.message {
            WM_CLOSE | WM_RBUTTONDOWN | WM_CANCELMODE => return Ok(None),
            WM_KEYDOWN if msg.wParam == VK_ESCAPE as usize => return Ok(None),
            WM_SYSKEYDOWN if msg.wParam == VK_F4 as usize => return Ok(None),
            WM_LBUTTONDOWN => {
                SetCapture(hwnd);
                start = Some(msg.pt);
            }
            WM_LBUTTONUP => {
                if let Some(a) = start {
                    return Ok(area(a, msg.pt, desktop));
                }
            }
            WM_MOUSEMOVE => {
                if let Some(a) = start {
                    current = area(a, msg.pt, desktop);
                    InvalidateRect(hwnd, null(), 0);
                }
            }
            WM_PAINT => paint(hwnd, desktop, current),
            _ => {
                DispatchMessageW(&msg);
            }
        }
    }
}

unsafe fn paint(hwnd: HWND, desktop: RECT, current: Option<RECT>) {
    let mut ps = PAINTSTRUCT::default();
    let dc = BeginPaint(hwnd, &mut ps);
    FillRect(dc, &ps.rcPaint, GetStockObject(BLACK_BRUSH));
    if let Some(mut region) = current {
        OffsetRect(&mut region, -desktop.left, -desktop.top);
        SetDCBrushColor(dc, KEY_COLOR);
        FillRect(dc, &region, GetStockObject(DC_BRUSH));
        InflateRect(&mut region, 1, 1);
        FrameRect(dc, &region, GetStockObject(WHITE_BRUSH));
    } else {
        let mut title = RECT {
            left: 0,
            top: 24,
            right: GetSystemMetrics(SM_CXSCREEN),
            bottom: 80,
        };
        OffsetRect(&mut title, -desktop.left, -desktop.top);
        SetTextColor(dc, 0xffffff);
        SetBkMode(dc, TRANSPARENT as i32);
        let font = SelectObject(dc, GetStockObject(DEFAULT_GUI_FONT));
        DrawTextW(
            dc,
            w!("Bereich mit der Maus aufziehen   ·   Esc zum Abbrechen"),
            -1,
            &mut title,
            DT_CENTER | DT_SINGLELINE,
        );
        SelectObject(dc, font);
    }
    EndPaint(hwnd, &ps);
}

fn capture_size(rect: RECT) -> Result<(i32, i32), String> {
    let w = rect.right.saturating_sub(rect.left);
    let h = rect.bottom.saturating_sub(rect.top);
    crate::media::check_size(w as u32, h as u32).map_err(|_| {
        "Bitte wähle einen kleineren Bildschirmausschnitt (max. 8.192 Pixel je Seite und 24 Megapixel)."
    })?;
    Ok((w, h))
}

unsafe fn read_region(rect: RECT) -> Result<RgbaImage, String> {
    // Reject selections that cannot be attached before copying any desktop pixels.
    let (w, h) = capture_size(rect)?;
    let mut pixels = RgbaImage::new(w as u32, h as u32);
    let screen = GetDC(null_mut());
    if screen.is_null() {
        return Err(READ_ERROR.into());
    }
    let dc = CreateCompatibleDC(screen);
    let bitmap = CreateCompatibleBitmap(screen, w, h);
    let mut success = false;
    if !bitmap.is_null() && !dc.is_null() {
        let old = SelectObject(dc, bitmap);
        if !old.is_null() {
            let copied = BitBlt(
                dc,
                0,
                0,
                w,
                h,
                screen,
                rect.left,
                rect.top,
                SRCCOPY | CAPTUREBLT,
            );
            // GetDIBits requires the bitmap to be deselected. A top-down 32-bit
            // DIB has exactly four bytes per pixel, with no row padding.
            SelectObject(dc, old);
            let mut info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB,
                    ..Default::default()
                },
                ..Default::default()
            };
            success = copied != 0
                && GetDIBits(
                    dc,
                    bitmap,
                    0,
                    h as u32,
                    pixels.as_mut_ptr().cast(),
                    &mut info,
                    DIB_RGB_COLORS,
                ) == h;
        }
    }
    if !dc.is_null() {
        DeleteDC(dc);
    }
    if !bitmap.is_null() {
        DeleteObject(bitmap);
    }
    ReleaseDC(null_mut(), screen);
    if !success {
        return Err(READ_ERROR.into());
    }
    bgrx_to_rgba(&mut pixels);
    Ok(pixels)
}

fn bgrx_to_rgba(pixels: &mut RgbaImage) {
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2);
        pixel[3] = 255;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reverse_drag_crosses_monitor_boundary_and_clips_at_edges() {
        let bounds = RECT {
            left: -1920,
            top: -50,
            right: 1920,
            bottom: 1080,
        };
        let a = POINT { x: 30, y: 1200 };
        let b = POINT { x: -40, y: -70 };
        for r in [area(a, b, bounds).unwrap(), area(b, a, bounds).unwrap()] {
            assert_eq!((r.left, r.top, r.right, r.bottom), (-40, -50, 31, 1080));
        }
        assert!(area(a, a, bounds).is_none());
        assert!(area(POINT::default(), POINT::default(), bounds).is_none());
    }

    #[test]
    fn color_conversion_preserves_row_order_and_ignores_reserved_byte() {
        let mut image = RgbaImage::from_raw(1, 2, vec![1, 2, 3, 0, 4, 5, 6, 72]).unwrap();
        bgrx_to_rgba(&mut image);
        assert_eq!(image.as_raw(), &[3, 2, 1, 255, 6, 5, 4, 255]);
    }

    #[test]
    fn selections_match_attachment_limits_before_screen_read() {
        let selection = |width, height| RECT {
            left: -4096,
            top: -600,
            right: width - 4096,
            bottom: height - 600,
        };
        assert_eq!(capture_size(selection(8192, 800)).unwrap(), (8192, 800));
        assert_eq!(capture_size(selection(6000, 4000)).unwrap(), (6000, 4000));
        for (w, h) in [(8193, 800), (6001, 4000), (0, 800), (100, -1)] {
            assert!(capture_size(selection(w, h)).is_err());
        }
    }
}
