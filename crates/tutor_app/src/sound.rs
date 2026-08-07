use std::time::Duration;

use rodio::source::SineWave;
use rodio::{DeviceSinkBuilder, MixerDeviceSink, Source};

use crate::TutorApp;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum SoundCue {
    Correct,
    Incorrect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct ToneSpec {
    frequency_hz: f32,
    duration: Duration,
    amplitude: f32,
}

#[derive(Debug, Default)]
pub(crate) struct SoundPlayer {
    sink: Option<MixerDeviceSink>,
    unavailable: bool,
}

impl SoundPlayer {
    fn play(&mut self, cue: SoundCue, enabled: bool, volume: f32) -> Result<(), String> {
        let Some(tone) = tone_spec(cue, enabled, volume) else {
            return Ok(());
        };
        if self.unavailable {
            return Ok(());
        }
        if self.sink.is_none() {
            match DeviceSinkBuilder::open_default_sink() {
                Ok(mut sink) => {
                    sink.log_on_drop(false);
                    self.sink = Some(sink);
                }
                Err(error) => {
                    self.unavailable = true;
                    return Err(error.to_string());
                }
            }
        }
        let source = SineWave::new(tone.frequency_hz)
            .take_duration(tone.duration)
            .fade_in(Duration::from_millis(5))
            .fade_out(Duration::from_millis(15))
            .amplify(tone.amplitude);
        if let Some(sink) = &self.sink {
            sink.mixer().add(source);
        }
        Ok(())
    }
}

impl TutorApp {
    pub(crate) fn play_pending_sound(&mut self) {
        let Some(cue) = self.runtime.pending_sound.take() else {
            return;
        };
        let settings = self.runtime.settings();
        let enabled = settings.sound_enabled;
        let volume = settings.sound_volume;
        if let Err(error) = self.sound_player.play(cue, enabled, volume) {
            tracing::warn!(error, "sound feedback is unavailable");
            let message =
                "Sound feedback is unavailable; learning and progress are unaffected.".to_owned();
            self.record_error(format!("{message} Audio backend: {error}"));
            self.runtime.user_error = Some(message);
        }
    }
}

fn tone_spec(cue: SoundCue, enabled: bool, volume: f32) -> Option<ToneSpec> {
    if !enabled || !volume.is_finite() || volume <= 0.0 {
        return None;
    }
    let (frequency_hz, duration, maximum_amplitude) = match cue {
        SoundCue::Correct => (659.25, Duration::from_millis(90), 0.12),
        SoundCue::Incorrect => (220.0, Duration::from_millis(130), 0.10),
    };
    Some(ToneSpec {
        frequency_hz,
        duration,
        amplitude: volume.clamp(0.0, 1.0) * maximum_amplitude,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mute_and_zero_volume_suppress_feedback() {
        assert_eq!(tone_spec(SoundCue::Correct, false, 1.0), None);
        assert_eq!(tone_spec(SoundCue::Correct, true, 0.0), None);
        assert_eq!(tone_spec(SoundCue::Correct, true, f32::NAN), None);
    }

    #[test]
    fn cues_are_distinct_and_volume_is_independent() {
        let quiet = tone_spec(SoundCue::Correct, true, 0.25).expect("quiet cue");
        let loud = tone_spec(SoundCue::Correct, true, 1.0).expect("loud cue");
        let incorrect = tone_spec(SoundCue::Incorrect, true, 1.0).expect("incorrect cue");
        assert!(quiet.amplitude < loud.amplitude);
        assert_ne!(loud.frequency_hz, incorrect.frequency_hz);
        assert_ne!(loud.duration, incorrect.duration);
    }
}
