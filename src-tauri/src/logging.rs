//! Where the app's `tracing` lines go.
//!
//! Errors always show, `RUST_LOG` adds to that, and the press timing log (target `arlesh::press`,
//! one line per press) is on in every build, so a number can be read off a real device. A phone
//! throws an app's standard output away, so on Android the lines go to the system log under the
//! tag `arlesh`: `adb logcat -s arlesh`.

use tracing_subscriber::{filter::Directive, EnvFilter};

/// The target of the press timing log, on whatever `RUST_LOG` says.
const PRESS_LOG: &str = "arlesh::press=info";

/// What is logged.
fn filter() -> EnvFilter {
    let filter = EnvFilter::from_default_env();
    match PRESS_LOG.parse::<Directive>() {
        Ok(press) => filter.add_directive(press),
        Err(_) => filter,
    }
}

/// Starts logging for the run of the app.
pub fn init() {
    let subscriber = tracing_subscriber::fmt().with_env_filter(filter());
    #[cfg(target_os = "android")]
    let subscriber = subscriber.with_ansi(false).with_writer(|| logcat::Logcat);
    subscriber.init();
}

#[cfg(target_os = "android")]
mod logcat {
    //! Android's system log, written through `liblog`.

    use std::ffi::{c_char, c_int, CString};

    /// `ANDROID_LOG_INFO`.
    const INFO: c_int = 4;

    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }

    /// One `tracing` line: the formatter writes each event whole, in one call.
    pub struct Logcat;

    impl std::io::Write for Logcat {
        fn write(&mut self, line: &[u8]) -> std::io::Result<usize> {
            let text = String::from_utf8_lossy(line).trim_end().replace('\0', " ");
            if let Ok(text) = CString::new(text) {
                // Safety: both pointers are to NUL-terminated strings that outlive the call.
                unsafe { __android_log_write(INFO, c"arlesh".as_ptr(), text.as_ptr()) };
            }
            Ok(line.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests;
