#[cfg(windows)]
use tauri::WebviewWindow;

/// Shared backdrop configuration for every frosted-glass window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlassSettings {
    pub tint: [u8; 3],
    pub strength_percent: u8,
}

impl Default for GlassSettings {
    fn default() -> Self {
        Self {
            tint: [0x00, 0x34, 0x5A],
            strength_percent: 30,
        }
    }
}

impl GlassSettings {
    /// Legacy accent gradientColor is packed as `0xAABBGGRR`, not RGB.
    pub fn gradient_color(self) -> u32 {
        let strength = u32::from(self.strength_percent.min(100));
        let alpha = (strength * 255 + 50) / 100;
        u32::from(self.tint[0])
            | (u32::from(self.tint[1]) << 8)
            | (u32::from(self.tint[2]) << 16)
            | (alpha << 24)
    }
}

#[cfg(windows)]
pub fn apply_window(window: &WebviewWindow, settings: GlassSettings) -> Result<(), String> {
    let hwnd = window
        .hwnd()
        .map_err(|error| format!("native window handle unavailable: {error}"))?;
    let accent = apply_accent(hwnd, settings);
    // Apply the backdrop before DWM rounding so the corners clip the acrylic surface.
    if let Err(error) = set_round_corners(hwnd) {
        eprintln!("glass: rounded corners unavailable: {error}");
    }
    accent
}

/// Clips the whole native window (including the acrylic backdrop) to a rounded shape.
/// Radius is in CSS pixels so it stays aligned with the page's border-radius at any DPI.
#[cfg(windows)]
pub fn clip_rounded(window: &WebviewWindow, logical_radius: f64) -> Result<(), String> {
    use std::ffi::c_void;

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateRoundRectRgn(
            left: i32,
            top: i32,
            right: i32,
            bottom: i32,
            width_ellipse: i32,
            height_ellipse: i32,
        ) -> *mut c_void;
    }

    #[link(name = "user32")]
    extern "system" {
        fn SetWindowRgn(hwnd: *mut c_void, region: *mut c_void, redraw: i32) -> i32;
    }

    let hwnd = window
        .hwnd()
        .map_err(|error| format!("native window handle unavailable: {error}"))?;
    let size = window
        .outer_size()
        .map_err(|error| format!("window size unavailable: {error}"))?;
    let scale = window
        .scale_factor()
        .map_err(|error| format!("window scale unavailable: {error}"))?;
    let radius = (logical_radius * scale).round().max(0.0) as i32;
    let region = unsafe {
        CreateRoundRectRgn(
            0,
            0,
            size.width as i32 + 1,
            size.height as i32 + 1,
            radius * 2,
            radius * 2,
        )
    };
    if region.is_null() {
        return Err("CreateRoundRectRgn failed".into());
    }
    // On success the system owns the region handle, so it must not be deleted here.
    if unsafe { SetWindowRgn(hwnd.0, region, 1) } == 0 {
        return Err("SetWindowRgn failed".into());
    }
    Ok(())
}

/// Uses the legacy accent API because the Windows 11 system backdrop renders
/// opaque on this target. `AccentFlags` must stay 0 or the backdrop goes solid.
#[cfg(windows)]
fn apply_accent(
    hwnd: windows::Win32::Foundation::HWND,
    settings: GlassSettings,
) -> Result<(), String> {
    use std::ffi::c_void;

    #[repr(C)]
    struct AccentPolicy {
        state: u32,
        flags: u32,
        gradient: u32,
        animation: u32,
    }

    #[repr(C)]
    struct WindowCompositionAttribData {
        attrib: u32,
        data: *mut c_void,
        size: usize,
    }

    type SetWindowCompositionAttributeFn =
        unsafe extern "system" fn(hwnd: *mut c_void, data: *mut WindowCompositionAttribData) -> i32;

    #[link(name = "kernel32")]
    extern "system" {
        fn GetModuleHandleW(name: *const u16) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }

    let user32: Vec<u16> = "user32.dll\0".encode_utf16().collect();
    let module = unsafe { GetModuleHandleW(user32.as_ptr()) };
    if module.is_null() {
        return Err("user32.dll is unavailable".into());
    }
    let procedure =
        unsafe { GetProcAddress(module, c"SetWindowCompositionAttribute".as_ptr().cast()) };
    if procedure.is_null() {
        return Err("SetWindowCompositionAttribute is unavailable".into());
    }
    let set_window_composition_attribute: SetWindowCompositionAttributeFn =
        unsafe { std::mem::transmute(procedure) };

    let apply = |state: u32| {
        let mut policy = AccentPolicy {
            state,
            flags: 0,
            gradient: settings.gradient_color(),
            animation: 0,
        };
        let mut data = WindowCompositionAttribData {
            attrib: 0x13,
            data: &mut policy as *mut _ as *mut c_void,
            size: std::mem::size_of::<AccentPolicy>(),
        };
        unsafe { set_window_composition_attribute(hwnd.0, &mut data) != 0 }
    };

    // 4 = ACCENT_ENABLE_ACRYLICBLURBEHIND; 3 = ACCENT_ENABLE_BLURBEHIND fallback.
    if apply(4) || apply(3) {
        return Ok(());
    }
    Err("SetWindowCompositionAttribute failed for acrylic and blur fallback".into())
}

#[cfg(windows)]
fn set_round_corners(hwnd: windows::Win32::Foundation::HWND) -> Result<(), String> {
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    };

    let preference = DWMWCP_ROUND;
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &preference as *const _ as *const _,
            std::mem::size_of_val(&preference) as u32,
        )
    }
    .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::GlassSettings;

    #[test]
    fn default_tint_is_packed_abgr_at_thirty_percent() {
        assert_eq!(GlassSettings::default().gradient_color(), 0x4D5A3400);
    }

    #[test]
    fn gradient_color_orders_bytes_as_abgr() {
        let settings = GlassSettings {
            tint: [0x12, 0x34, 0x56],
            strength_percent: 100,
        };
        assert_eq!(settings.gradient_color(), 0xFF563412);
    }
}
