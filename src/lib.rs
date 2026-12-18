use nih_plug::prelude::*;
use std::sync::Arc;

const PATTERN: &[(f64, f64, u8)] = &[
    (0.0, 0.5, 65), (0.5, 0.5, 65), (1.0, 0.5, 68), (1.5, 0.5, 65),
    (2.0, 0.5, 72), (2.5, 0.5, 65), (3.0, 0.5, 70), (3.5, 0.5, 68),
    (4.0, 0.5, 67), (4.5, 0.5, 67), (5.0, 0.5, 70), (5.5, 0.5, 67),
    (6.0, 0.5, 73), (6.5, 0.5, 72), (7.0, 1.0, 70),
    (8.0, 0.5, 65), (8.5, 0.5, 65), (9.0, 0.5, 68), (9.5, 0.5, 65),
    (10.0, 0.5, 72), (10.5, 0.5, 65), (11.0, 0.5, 75), (11.5, 0.5, 72),
    (12.0, 0.5, 73), (12.5, 0.5, 72), (13.0, 0.5, 70), (13.5, 0.5, 68),
    (14.0, 1.0, 67), (15.0, 1.0, 72),
];
const PATTERN_LEN: f64 = 16.0;

struct Reroll {
    params: Arc<RerollParams>,

    sample_rate: f32,
    phase: f32,
    freq: f32,
    active_note: Option<u8>,
    amp: f32,
    was_playing: bool,
}

#[derive(Params)]
struct RerollParams {
    #[id = "gain"]
    pub gain: FloatParam,
}

impl Default for Reroll {
    fn default() -> Self {
        Self {
            params: Arc::new(RerollParams::default()),

            sample_rate: 44100.0,
            phase: 0.0,
            freq: 440.0,
            active_note: None,
            amp: 0.0,
            was_playing: false,
        }
    }
}

impl Default for RerollParams {
    fn default() -> Self {
        Self {
            gain: FloatParam::new(
                "Gain",
                util::db_to_gain(0.0),
                FloatRange::Skewed {
                    min: util::db_to_gain(-30.0),
                    max: util::db_to_gain(30.0),
                    factor: FloatRange::gain_skew_factor(-30.0, 30.0),
                },
            )
            .with_smoother(SmoothingStyle::Logarithmic(50.0))
            .with_unit(" dB")
            .with_value_to_string(formatters::v2s_f32_gain_to_db(2))
            .with_string_to_value(formatters::s2v_f32_gain_to_db()),
        }
    }
}

impl Plugin for Reroll {
    const NAME: &'static str = "Reroll";
    const VENDOR: &'static str = "Mitja Kurath";
    const URL: &'static str = env!("CARGO_PKG_HOMEPAGE");
    const EMAIL: &'static str = "hi@mitjakurath.ch";

    const VERSION: &'static str = env!("CARGO_PKG_VERSION");

    const AUDIO_IO_LAYOUTS: &'static [AudioIOLayout] = &[AudioIOLayout {
        main_input_channels: None,
        main_output_channels: NonZeroU32::new(2),
        ..AudioIOLayout::const_default()
    }];

    const MIDI_INPUT: MidiConfig = MidiConfig::Basic;
    const MIDI_OUTPUT: MidiConfig = MidiConfig::None;

    const SAMPLE_ACCURATE_AUTOMATION: bool = true;

    type SysExMessage = ();
    type BackgroundTask = ();

    fn params(&self) -> Arc<dyn Params> {
        self.params.clone()
    }

    fn initialize(
        &mut self,
        _audio_io_layout: &AudioIOLayout,
        buffer_config: &BufferConfig,
        _context: &mut impl InitContext<Self>,
    ) -> bool {
        self.sample_rate = buffer_config.sample_rate;
        true
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.amp = 0.0;
        self.active_note = None;
        self.was_playing = false;
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
        let transport = context.transport();
        let playback = match (transport.playing, transport.tempo, transport.pos_beats()) {
            (true, Some(tempo), Some(pos_beats)) => Some((tempo, pos_beats)),
            _ => None,
        };

        if playback.is_none() && self.was_playing {
            self.active_note = None;
        }
        self.was_playing = playback.is_some();

        let mut next_event = context.next_event();

        for (sample_id, channel_samples) in buffer.iter_samples().enumerate() {
            while let Some(event) = next_event {
                if event.timing() > sample_id as u32 {
                    break;
                }

                match event {
                    NoteEvent::NoteOn { note, .. } => {
                        self.active_note = Some(note);
                        self.freq = util::midi_note_to_freq(note);
                    }
                    NoteEvent::NoteOff { note, .. } if self.active_note == Some(note) => {
                        self.active_note = None;
                    }
                    _ => (),
                }

                next_event = context.next_event();
            }

            if let Some((tempo, pos_beats)) = playback {
                let beat = pos_beats + sample_id as f64 * tempo / 60.0 / self.sample_rate as f64;
                let loop_pos = beat.rem_euclid(PATTERN_LEN);

                let current = PATTERN
                    .iter()
                    .find(|&&(start, length, _)| start <= loop_pos && loop_pos < start + length * 0.9);

                match current {
                    Some(&(_, _, note)) => {
                        self.active_note = Some(note);
                        self.freq = util::midi_note_to_freq(note);
                    }
                    None => self.active_note = None,
                }
            }

            let target = if self.active_note.is_some() { 1.0 } else { 0.0 };
            self.amp += (target - self.amp) * 0.002;

            self.phase += self.freq / self.sample_rate;
            if self.phase >= 1.0 {
                self.phase -= 1.0;
            }
            let saw = 2.0 * self.phase - 1.0;

            let gain = self.params.gain.smoothed.next();
            let value = saw * self.amp * gain * 0.2;

            for sample in channel_samples {
                *sample = value;
            }
        }

        ProcessStatus::Normal
    }
}

impl ClapPlugin for Reroll {
    const CLAP_ID: &'static str = "ch.mitjakurath.reroll";
    const CLAP_DESCRIPTION: Option<&'static str> = Some("A melody generator for hard dance music. Roll, lock reroll.");
    const CLAP_MANUAL_URL: Option<&'static str> = Some(Self::URL);
    const CLAP_SUPPORT_URL: Option<&'static str> = None;

    const CLAP_FEATURES: &'static [ClapFeature] =
        &[ClapFeature::Instrument, ClapFeature::Synthesizer, ClapFeature::Stereo];
}

impl Vst3Plugin for Reroll {
    const VST3_CLASS_ID: [u8; 16] = *b"RerollMitjaPlug1";

    const VST3_SUBCATEGORIES: &'static [Vst3SubCategory] =
        &[Vst3SubCategory::Instrument, Vst3SubCategory::Synth];
}

nih_export_clap!(Reroll);
nih_export_vst3!(Reroll);
