use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DwmExtendFrameIntoClientArea, DwmGetWindowAttribute,
    DwmSetWindowAttribute,
};
use windows_sys::Win32::UI::Controls::MARGINS;

#[derive(Default)]
pub struct WindowBackdrop {
    original_material: Option<DWM_SYSTEMBACKDROP_TYPE>,
    dark: Option<bool>,
    original_caption: Option<bool>,
}

impl WindowBackdrop {
    pub fn active(&self) -> bool {
        self.original_material.is_some()
    }

    pub fn supported(window: &impl HasWindowHandle) -> bool {
        hwnd(window).and_then(material).is_some()
    }

    /// Applies the material to the same HWND. An opaque frame can still be
    /// drawn over it while the regular theme reveal captures the old UI.
    pub fn update(&mut self, window: &impl HasWindowHandle, active: bool, dark: bool) -> bool {
        if self.active() == active && (!active || self.dark == Some(dark)) {
            return true;
        }
        let Some(hwnd) = hwnd(window) else {
            return false;
        };
        if self.active() != active {
            let Some(previous) = material(hwnd) else {
                return false;
            };
            let kind = self.original_material.unwrap_or(DWMSBT_TRANSIENTWINDOW);
            let result = set_material(hwnd, kind);
            if result < 0 {
                log::warn!("Could not change the Windows backdrop: {result:#x}");
                return false;
            }
            let extended = extend_frame(hwnd, if active { -1 } else { 0 });
            if extended < 0 {
                set_material(hwnd, previous);
                log::warn!("Could not change the Windows backdrop margins: {extended:#x}");
                return false;
            }
            if active {
                self.original_material = Some(previous);
                self.original_caption = caption_theme(hwnd);
            } else {
                self.original_material = None;
                if let Some(original) = self.original_caption.take() {
                    set_caption_theme(hwnd, original);
                }
                self.dark = None;
            }
        }
        if active && self.original_caption.is_some() && self.dark != Some(dark) {
            set_caption_theme(hwnd, dark);
            self.dark = Some(dark);
        }
        true
    }
}

fn material(hwnd: HWND) -> Option<DWM_SYSTEMBACKDROP_TYPE> {
    read_attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE as u32)
}

fn caption_theme(hwnd: HWND) -> Option<bool> {
    read_attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE as u32).map(|value| value != 0)
}

// Both attributes read here are 32-bit values.
fn read_attribute(hwnd: HWND, attribute: u32) -> Option<i32> {
    let mut value = 0i32;
    // SAFETY: hwnd is live and value is a writable buffer of the requested size.
    let result = unsafe {
        DwmGetWindowAttribute(
            hwnd,
            attribute,
            (&raw mut value).cast(),
            size_of_val(&value) as u32,
        )
    };
    (result >= 0).then_some(value)
}

fn hwnd(window: &impl HasWindowHandle) -> Option<HWND> {
    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(window) => Some(window.hwnd.get() as HWND),
        _ => None,
    }
}

fn set_material(hwnd: HWND, kind: DWM_SYSTEMBACKDROP_TYPE) -> i32 {
    // SAFETY: hwnd belongs to the borrowed window and DWM reads kind during the call.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE as u32,
            (&raw const kind).cast(),
            size_of_val(&kind) as u32,
        )
    }
}

fn extend_frame(hwnd: HWND, margin: i32) -> i32 {
    let margins = MARGINS {
        cxLeftWidth: margin,
        cxRightWidth: margin,
        cyTopHeight: margin,
        cyBottomHeight: margin,
    };
    // SAFETY: hwnd is live and margins outlives the synchronous call.
    unsafe { DwmExtendFrameIntoClientArea(hwnd, &raw const margins) }
}

fn set_caption_theme(hwnd: HWND, dark: bool) {
    let dark = i32::from(dark);
    // SAFETY: hwnd is live and DWM reads a Win32 BOOL during the call.
    unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE as u32,
            (&raw const dark).cast(),
            size_of_val(&dark) as u32,
        );
    }
}
