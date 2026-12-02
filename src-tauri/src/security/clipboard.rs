use zeroize::{Zeroize, Zeroizing};

use crate::error::{AppError, AppErrorCode};

/// Writes a secret to the platform clipboard only for an explicit copy action.
pub trait ClipboardWriter: Send + Sync {
    fn write_secret(&self, secret: &str) -> Result<(), AppError>;
}

/// The single native clipboard boundary used by API-key copy.
#[derive(Debug, Default)]
pub struct SystemClipboardWriter;

impl ClipboardWriter for SystemClipboardWriter {
    fn write_secret(&self, secret: &str) -> Result<(), AppError> {
        write_system_clipboard(secret)
    }
}

#[cfg(windows)]
fn write_system_clipboard(secret: &str) -> Result<(), AppError> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE, HGLOBAL};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};

    // CF_UNICODETEXT is the stable Win32 clipboard format value.
    const CF_UNICODETEXT: u32 = 13;

    struct ClipboardGuard;
    impl Drop for ClipboardGuard {
        fn drop(&mut self) {
            // Closing is best-effort and must happen on every path after opening.
            unsafe {
                let _ = CloseClipboard();
            }
        }
    }

    let mut wide = Zeroizing::new(
        secret
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect::<Vec<u16>>(),
    );
    let byte_length = wide
        .len()
        .checked_mul(std::mem::size_of::<u16>())
        .ok_or_else(clipboard_error)?;

    unsafe {
        OpenClipboard(None).map_err(|_| clipboard_error())?;
        let _guard = ClipboardGuard;
        EmptyClipboard().map_err(|_| clipboard_error())?;

        let handle: HGLOBAL =
            GlobalAlloc(GMEM_MOVEABLE, byte_length).map_err(|_| clipboard_error())?;
        let destination = GlobalLock(handle);
        if destination.is_null() {
            let _ = GlobalFree(Some(handle));
            return Err(clipboard_error());
        }
        std::ptr::copy_nonoverlapping(
            wide.as_ptr().cast::<u8>(),
            destination.cast::<u8>(),
            byte_length,
        );
        // A successful unlock that releases the last lock reports FALSE; ignore that result.
        let _ = GlobalUnlock(handle);

        if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(handle.0))).is_err() {
            let _ = GlobalFree(Some(handle));
            return Err(clipboard_error());
        }
    }

    // Zeroize the local UTF-16 staging copy; the clipboard owns its own copy.
    wide.zeroize();
    Ok(())
}

#[cfg(not(windows))]
fn write_system_clipboard(_secret: &str) -> Result<(), AppError> {
    Err(AppError::new(
        AppErrorCode::UnsupportedPlatform,
        "the native clipboard is only available on Windows",
    ))
}

fn clipboard_error() -> AppError {
    AppError::new(AppErrorCode::Clipboard, "clipboard operation failed")
}
