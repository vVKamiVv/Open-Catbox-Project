//! iOS: the few pieces of Tauri the launcher's commands use (`lib.rs`), so they build without it. `ios.rs` runs each
//! command on a thread of its own, so the blocking work runs right there.

use serde::Serialize;

pub mod async_runtime {
    pub async fn spawn_blocking<F: FnOnce() -> R, R>(f: F) -> Result<R, std::convert::Infallible> {
        Ok(f())
    }
}

pub mod ipc {
    /// Raw bytes for the page (an `ArrayBuffer` there)
    pub struct Response(pub Vec<u8>);

    impl Response {
        pub fn new(bytes: Vec<u8>) -> Self {
            Self(bytes)
        }
    }
}

/// The app, for the progress events
#[derive(Clone, Copy)]
pub struct AppHandle;

pub trait Emitter {
    fn emit<S: Serialize>(&self, event: &str, payload: S) -> Result<(), ()>;
}

impl Emitter for AppHandle {
    fn emit<S: Serialize>(&self, event: &str, payload: S) -> Result<(), ()> {
        crate::ios::event(event, payload);
        Ok(())
    }
}

pub trait Manager {}
