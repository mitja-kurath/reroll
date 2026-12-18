use nih_plug::prelude::*;
use std::sync::Arc;

mod generator;

use generator::{Pattern, Scale, PATTERN_LEN};

const KEY_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

struct Reroll {
    params: Arc<RerollParams>,

    sample_rate: f32,
    phase: f32,
    freq: f32,
    active_note: Option<u8>,
    amp: f32,
    was_playing: bool,

    pattern: Pattern,
    generated_for: Option<(i32, i32, ScaleParam)>,
    sent_note: Option<(usize, u8)>,
}

#[derive(Enum, Clone, Copy, PartialEq, Eq)]
enum ScaleParam {
    Minor,
    #[name = "Harmonic Minor"]
    HarmonicMinor,
    Phrygian,
}

impl From<ScaleParam> for Scale {
    fn from(scale: ScaleParam) -> Self {
        match scale {
            ScaleParam::Minor => Scale::Minor,
            ScaleParam::HarmonicMinor => Scale::HarmonicMinor,
            ScaleParam::Phrygian => Scale::Phrygian,
        }
    }
}

#[derive(Params)]
struct RerollParams {
    #[id = "gain"]
    pub gain: FloatParam,

    #[id = "seed"]
    pub seed: IntParam,

    #[id = "key"]
    pub key: IntParam,

    #[id = "scale"]
    pub scale: EnumParam<ScaleParam>,

    #[id = "preview"]
    pub preview: BoolParam,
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

            pattern: Pattern::EMPTY,
            generated_for: None,
            sent_note: None,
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

            seed: IntParam::new("Seed", 0, IntRange::Linear { min: 0, max: 9999 }),

            key: IntParam::new("Key", 5, IntRange::Linear { min: 0, max: 11 })
                .with_value_to_string(Arc::new(|value| {
                    KEY_NAMES[value.clamp(0, 11) as usize].to_string()
                }))
                .with_string_to_value(Arc::new(|string| {
                    KEY_NAMES
                        .iter()
                        .position(|name| name.eq_ignore_ascii_case(string.trim()))
                        .map(|index| index as i32)
                })),

            scale: EnumParam::new("Scale", ScaleParam::Minor),

            preview: BoolParam::new("Preview", true),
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
    const MIDI_OUTPUT: MidiConfig = MidiConfig::Basic;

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
        let settings = (
            self.params.seed.value(),
            self.params.key.value(),
            self.params.scale.value(),
        );
        if self.generated_for != Some(settings) {
            self.pattern = generator::generate(settings.0 as u32, settings.1 as u8, settings.2.into());
            self.generated_for = Some(settings);
        }

        let transport = context.transport();
        let playback = match (transport.playing, transport.tempo, transport.pos_beats()) {
            (true, Some(tempo), Some(pos_beats)) => Some((tempo, pos_beats)),
            _ => None,
        };

        if playback.is_none() && self.was_playing {
            self.active_note = None;
        }
        self.was_playing = playback.is_some();

        if playback.is_none() {
            if let Some((_, note)) = self.sent_note.take() {
                context.send_event(NoteEvent::NoteOff {
                    timing: 0,
                    voice_id: None,
                    channel: 0,
                    note,
                    velocity: 0.0,
                });
            }
        }

        let preview = self.params.preview.value();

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

                let notes = self.pattern.notes();
                let current = notes
                    .iter()
                    .position(|n| n.start <= loop_pos && loop_pos < n.start + n.length * 0.9)
                    .map(|index| (index, notes[index].note));

                if current != self.sent_note {
                    if let Some((_, note)) = self.sent_note {
                        context.send_event(NoteEvent::NoteOff {
                            timing: sample_id as u32,
                            voice_id: None,
                            channel: 0,
                            note,
                            velocity: 0.0,
                        });
                    }
                    if let Some((_, note)) = current {
                        context.send_event(NoteEvent::NoteOn {
                            timing: sample_id as u32,
                            voice_id: None,
                            channel: 0,
                            note,
                            velocity: 0.8,
                        });
                    }
                    self.sent_note = current;
                }

                match current {
                    Some((_, note)) => {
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
            let value = if preview { saw * self.amp * gain * 0.2 } else { 0.0 };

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
