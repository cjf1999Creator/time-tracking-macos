use objc::{class, msg_send, sel, sel_impl};

pub fn is_primary_mouse_button_down() -> bool {
    unsafe {
        let pressed: u64 = msg_send![class!(NSEvent), pressedMouseButtons];
        (pressed & 1) != 0
    }
}
