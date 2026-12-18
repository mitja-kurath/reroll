use nih_plug::prelude::*;
use std::sync::Arc;

struct Reroll {
    params: Arc<RerollParams>,

    sample_rate: f32,
    phase: f32,
    freq: f32,
    active_note: Option<u8>,
    amp: f32,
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
    }

    fn process(
        &mut self,
        buffer: &mut Buffer,
        _aux: &mut AuxiliaryBuffers,
        context: &mut impl ProcessContext<Self>,
    ) -> ProcessStatus {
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
