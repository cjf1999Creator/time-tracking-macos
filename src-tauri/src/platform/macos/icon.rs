use base64::{engine::general_purpose::STANDARD, Engine as _};
use objc::{class, msg_send, sel, sel_impl};

pub fn get_icon_base64(exe_path: &str) -> Option<String> {
    if exe_path.trim().is_empty() {
        return None;
    }

    unsafe {
        let workspace: *mut objc::runtime::Object = msg_send![class!(NSWorkspace), sharedWorkspace];
        let ns_path: *mut objc::runtime::Object =
            msg_send![class!(NSString), stringWithUTF8String: exe_path.as_ptr() as *const i8];
        let ns_image: *mut objc::runtime::Object = msg_send![workspace, iconForFile: ns_path];

        if ns_image.is_null() {
            return None;
        }

        let size: core_graphics::geometry::CGSize = msg_send![ns_image, size];
        let max_dim = 64.0f64;
        let scale = if size.width > max_dim || size.height > max_dim {
            let ratio = max_dim / size.width.max(size.height);
            (ratio, ratio)
        } else {
            (1.0, 1.0)
        };

        let _: () = msg_send![ns_image, setSize: core_graphics::geometry::CGSize::new(size.width * scale.0, size.height * scale.1)];

        let tiff_data: *mut objc::runtime::Object = msg_send![ns_image, TIFFRepresentation];
        if tiff_data.is_null() {
            return None;
        }

        let bitmap_rep: *mut objc::runtime::Object =
            msg_send![class!(NSBitmapImageRep), alloc];
        let bitmap_rep: *mut objc::runtime::Object =
            msg_send![bitmap_rep, initWithData: tiff_data];
        if bitmap_rep.is_null() {
            return None;
        }

        let png_data: *mut objc::runtime::Object =
            msg_send![bitmap_rep, representationUsingType: 4 properties: std::ptr::null_mut::<objc::runtime::Object>()];
        if png_data.is_null() {
            return None;
        }

        let length: usize = msg_send![png_data, length];
        let bytes: *const u8 = msg_send![png_data, bytes];

        if bytes.is_null() || length == 0 {
            return None;
        }

        let png_bytes = std::slice::from_raw_parts(bytes, length).to_vec();
        let b64 = STANDARD.encode(&png_bytes);
        Some(format!("data:image/png;base64,{}", b64))
    }
}

pub fn get_window_icon_base64(_hwnd_text: &str) -> Option<String> {
    None
}
