use std::io;

use crate::Sound;

#[cfg(windows)]
pub fn play(sound: &Sound) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;

    use windows_sys::Win32::Media::Audio::{
        PlaySoundW, SND_FILENAME, SND_MEMORY, SND_NODEFAULT, SND_SYNC,
    };

    let path: Vec<u16>;
    let (data, source) = match sound {
        Sound::Memory(wav) => (wav.as_ptr().cast(), SND_MEMORY),
        Sound::File(file) => {
            path = file.as_os_str().encode_wide().chain(Some(0)).collect();
            (path.as_ptr(), SND_FILENAME)
        }
    };
    // SAFETY: `data` is a whole WAV whose sizes match its length, or a NUL-terminated path, and it
    // outlives the call because SND_SYNC returns only when playback ends.
    let played = unsafe {
        PlaySoundW(
            data,
            std::ptr::null_mut(),
            source | SND_SYNC | SND_NODEFAULT,
        )
    };
    if played == 0 {
        return Err(io::Error::other("Windows could not play the sound"));
    }
    Ok(())
}

#[cfg(not(windows))]
pub fn play(_: &Sound) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}
