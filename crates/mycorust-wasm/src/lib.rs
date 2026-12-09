//! The mycorust engines behind a C ABI, for the gardens in `web/`.
//!
//! Built for `wasm32-unknown-unknown` without wasm-bindgen: a page calls the
//! exports of its garden and reads what it draws straight out of linear
//! memory. The module imports nothing, so the seed has to come from the page.
//!
//! One garden of each kind lives in the module: the mycelium behind `myco_*`,
//! the lichens behind `lichen_*` and the cordyceps behind `cordyceps_*`.
//! `<garden>_render` copies a garden's state into render buffers of `f32`
//! records; `<garden>_<buffer>_ptr` and `<garden>_<buffer>_len` (a record
//! count) locate them. A pointer is good
//! until the next call that is not a `_ptr`/`_len` getter: any other call may
//! move a buffer or grow the memory, which detaches every JavaScript view of
//! it.

/// A `_ptr`/`_len` pair of exports per render buffer of the garden `$with`
/// reaches; the length counts records.
macro_rules! buffers {
    ($with:ident: $($field:ident[$stride:literal] => $ptr:ident, $len:ident;)*) => {$(
        #[no_mangle]
        pub extern "C" fn $ptr() -> *const f32 {
            $with(|g| g.frame.$field.as_ptr()).unwrap_or(std::ptr::null())
        }

        #[no_mangle]
        pub extern "C" fn $len() -> u32 {
            $with(|g| (g.frame.$field.len() / $stride) as u32).unwrap_or(0)
        }
    )*};
}

mod cordyceps;
mod lichen;
mod mycelium;
