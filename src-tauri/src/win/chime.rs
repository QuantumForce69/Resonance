//! The soft low battery chime, played by Windows on the default output.

use windows::{
    core::PCWSTR,
    Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
};

static CHIME: &[u8] = include_bytes!("../../sounds/chime.wav");

pub fn play() {
    // SAFETY: SND_MEMORY takes a pointer to a whole WAV file. It's static, so it outlives the playback.
    let started = unsafe { PlaySoundW(PCWSTR(CHIME.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    if !started.as_bool() {
        tracing::warn!("couldn't play the low battery chime");
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_chime_is_a_complete_wav_file() {
        let size = u32::from_le_bytes(super::CHIME[4..8].try_into().unwrap()) as usize;
        assert_eq!(
            (&super::CHIME[..4], &super::CHIME[8..12], size + 8),
            (&b"RIFF"[..], &b"WAVE"[..], super::CHIME.len())
        );
    }
}
