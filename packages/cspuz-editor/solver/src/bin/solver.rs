use std::cell::RefCell;

// Each worker handles one request at a time. The response stays valid until
// the next reserve_input call, including when the WASM heap grows.
thread_local! {
    static BUFFER: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve_input(len: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|buffer| {
        buffer.resize(len, 0);
        buffer.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn process_request() -> *const u8 {
    BUFFER.with_borrow_mut(|buffer| {
        *buffer = cspuz_editor_solver::handle_request(buffer);
        buffer.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn response_len() -> usize {
    BUFFER.with_borrow(Vec::len)
}

fn main() {}
