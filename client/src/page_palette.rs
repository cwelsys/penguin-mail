//! The desktop's colours for the conversation page, as CSS the frontend
//! reads from its toolkit and the page appends to its own.

use std::sync::Mutex;

/// The page's colour variables as last resolved, or empty before the
/// first page. Pages are built from a `Theme` that cannot carry them.
static PAGE: Mutex<String> = Mutex::new(String::new());

/// Takes the colours of the current light or dark style.
pub fn set(css: String) {
    *PAGE.lock().unwrap() = css;
}

/// CSS appended to the page's own, overriding its colour variables.
pub fn get() -> String {
    PAGE.lock().unwrap().clone()
}
