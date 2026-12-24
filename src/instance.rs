//! Only one copy of the app runs. Opening it again shows the panel of the one that is already
//! there, which may be closed to the tray.

use std::{io, thread, time::Duration};

use windows_sys::Win32::{
    Foundation::{CloseHandle, WAIT_OBJECT_0},
    System::Threading::{
        CreateEventW, EVENT_MODIFY_STATE, INFINITE, OpenEventW, SetEvent, WaitForSingleObject,
    },
    UI::WindowsAndMessaging::{ASFW_ANY, AllowSetForegroundWindow},
};

/// The other copy may have just started.
const ATTEMPTS: u32 = 10;
const RETRY_DELAY: Duration = Duration::from_millis(100);

/// Calls `on_ring` each time that another copy is opened, from a thread of its own.
pub fn listen(port: u16, on_ring: impl Fn() + Send + 'static) -> io::Result<()> {
    // SAFETY: the name ends in zero and outlives the call. The other pointers can be null.
    let event = unsafe { CreateEventW(std::ptr::null(), 0, 0, name(port).as_ptr()) };
    if event.is_null() {
        return Err(io::Error::last_os_error());
    }
    // A handle is a number, so it can go to another thread.
    let event = event as usize;
    thread::Builder::new()
        .name("instance".into())
        .spawn(move || {
            // SAFETY: the event is never closed, so it is valid while the app runs.
            while unsafe { WaitForSingleObject(event as _, INFINITE) } == WAIT_OBJECT_0 {
                on_ring();
            }
        })?;
    Ok(())
}

/// Finds the copy that uses this port and, with `show`, asks for its panel. Returns false if
/// the port belongs to another program.
pub fn find(port: u16, show: bool) -> bool {
    for attempt in 0..ATTEMPTS {
        if attempt > 0 {
            thread::sleep(RETRY_DELAY);
        }
        // SAFETY: the name ends in zero and outlives the call, and the handle is only used
        // before it is closed.
        unsafe {
            let event = OpenEventW(EVENT_MODIFY_STATE, 0, name(port).as_ptr());
            if event.is_null() {
                continue;
            }
            if show {
                // Windows only lets the program just opened by the user come to the front.
                AllowSetForegroundWindow(ASFW_ANY);
                SetEvent(event);
            }
            CloseHandle(event);
        }
        return true;
    }
    false
}

fn name(port: u16) -> Vec<u16> {
    format!("Local\\Loudroom-{port}\0").encode_utf16().collect()
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn another_copy_can_ask_for_the_panel() {
        // Port 1 is never used by the app.
        assert!(!find(1, true));
        let (sender, receiver) = mpsc::channel();
        listen(1, move || sender.send(()).unwrap()).unwrap();
        let wait = Duration::from_millis(500);
        assert!(find(1, false));
        assert!(receiver.recv_timeout(wait).is_err());
        assert!(find(1, true));
        assert!(receiver.recv_timeout(wait).is_ok());
    }
}
