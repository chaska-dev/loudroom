//! Optional start with Windows, through the current user's `Run` registry key.

use std::{env, io};

use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const VALUE_NAME: &str = "Loudroom";
/// Name used before the app was called Loudroom.
const OLD_VALUE_NAME: &str = "discordgif";

/// False if the entry points to another copy of the app.
pub fn is_enabled() -> bool {
    let saved: io::Result<String> = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(RUN_KEY)
        .and_then(|key| key.get_value(VALUE_NAME));
    matches!((saved, command()), (Ok(saved), Ok(expected)) if saved == expected)
}

pub fn set_enabled(enabled: bool) -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if enabled {
        return key.set_value(VALUE_NAME, &command()?);
    }
    match key.delete_value(VALUE_NAME) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The old entry starts a program that no longer exists, so this one takes its place.
pub fn replace_old_entry() -> io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(RUN_KEY)?;
    if key.get_raw_value(OLD_VALUE_NAME).is_ok() {
        set_enabled(true)?;
        key.delete_value(OLD_VALUE_NAME)?;
    }
    Ok(())
}

fn command() -> io::Result<String> {
    Ok(format!("\"{}\" --hidden", env::current_exe()?.display()))
}
