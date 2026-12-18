use nih_plug::prelude::*;
use nih_plug::wrapper::state::ParamValue;
use std::sync::Arc;

mod generator;

use generator::{Genre, Pattern, Scale, Settings, LATEST_VERSION};

const SLIDE_OVERLAP_SECONDS: f32 = 0.005;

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
    generated_for: Option<Settings>,
    sent_note: Option<(usize, u8)>,
    pending_off: Option<(u8, u32)>,
}

#[derive(Enum, Clone, Copy, PartialEq, Eq)]
enum ScaleParam {
    #[id = "auto"]
    Auto,
    #[id = "minor"]
    Minor,
    #[id = "harmonic-minor"]
    #[name = "Harmonic Minor"]
    HarmonicMinor,
    #[id = "phrygian"]
    Phrygian,
    #[id = "major"]
    Major,
}

impl From<ScaleParam> for Option<Scale> {
    fn from(scale: ScaleParam) -> Self {
        match scale {
            ScaleParam::Auto => None,
            ScaleParam::Minor => Some(Scale::Minor),
            ScaleParam::HarmonicMinor => Some(Scale::HarmonicMinor),
            ScaleParam::Phrygian => Some(Scale::Phrygian),
            ScaleParam::Major => Some(Scale::Major),
        }
    }
}

#[derive(Enum, Clone, Copy, PartialEq, Eq)]
enum GenreParam {
    #[id = "euphoric"]
    Euphoric,
    #[id = "rawphoric"]
    Rawphoric,
    #[id = "rawstyle"]
    Rawstyle,
    #[id = "uptempo-bouncy"]
    #[name = "Uptempo Bouncy"]
    UptempoBouncy,
    #[id = "uptempo-minimal"]
    #[name = "Uptempo Minimal"]
    UptempoMinimal,
    #[id = "hard-techno-trance"]
    #[name = "Hard Techno Trance"]
    HardTechnoTrance,
    #[id = "hard-techno-acid"]
    #[name = "Hard Techno Acid"]
    HardTechnoAcid,
}

impl From<GenreParam> for Genre {
    fn from(genre: GenreParam) -> Self {
        match genre {
            GenreParam::Euphoric => Genre::Euphoric,
            GenreParam::Rawphoric => Genre::Rawphoric,
            GenreParam::Rawstyle => Genre::Rawstyle,
            GenreParam::UptempoBouncy => Genre::UptempoBouncy,
            GenreParam::UptempoMinimal => Genre::UptempoMinimal,
            GenreParam::HardTechnoTrance => Genre::HardTechnoTrance,
            GenreParam::HardTechnoAcid => Genre::HardTechnoAcid,
        }
    }
}

#[derive(Enum, Clone, Copy, PartialEq, Eq)]
enum LengthParam {
    #[name = "4 Bars"]
    Four,
    #[name = "8 Bars"]
    Eight,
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

    #[id = "genre"]
    pub genre: EnumParam<GenreParam>,

    #[id = "density"]
    pub density: FloatParam,

    #[id = "repeat"]
    pub repeat: FloatParam,

    #[id = "length"]
    pub length: EnumParam<LengthParam>,

    #[id = "preview"]
    pub preview: BoolParam,

    #[id = "gen_version"]
    pub gen_version: IntParam,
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
            pending_off: None,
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

            scale: EnumParam::new("Scale", ScaleParam::Auto),

            genre: EnumParam::new("Genre", GenreParam::Rawstyle),

            density: FloatParam::new("Density", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),

            repeat: FloatParam::new("Repeat", 0.5, FloatRange::Linear { min: 0.0, max: 1.0 })
                .with_unit("%")
                .with_value_to_string(formatters::v2s_f32_percentage(0))
                .with_string_to_value(formatters::s2v_f32_percentage()),

            length: EnumParam::new("Length", LengthParam::Four),

            preview: BoolParam::new("Preview", true),

            gen_version: IntParam::new(
                "Generator Version",
                LATEST_VERSION,
                IntRange::Linear { min: 1, max: LATEST_VERSION },
            )
            .hide()
            .non_automatable(),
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

    fn filter_state(state: &mut PluginState) {
        if !state.params.contains_key("gen_version") {
            state.params.insert("gen_version".to_string(), ParamValue::I32(1));
        }

        let old_variants: [(&str, &[&str]); 2] = [
            ("scale", &["minor", "harmonic-minor", "phrygian"]),
            ("genre", &["euphoric", "rawstyle", "uptempo-bouncy", "hard-techno-trance"]),
        ];
        for (id, variants) in old_variants {
            if let Some(&ParamValue::I32(index)) = state.params.get(id) {
                if let Some(variant) = variants.get(index as usize) {
                    state.params.insert(id.to_string(), ParamValue::String(variant.to_string()));
                }
            }
        }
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
        let settings = Settings {
            seed: self.params.seed.value() as u32,
            key: self.params.key.value() as u8,
            scale: self.params.scale.value().into(),
            genre: self.params.genre.value().into(),
            density: self.params.density.value(),
            repeat: self.params.repeat.value(),
            bars: match self.params.length.value() {
                LengthParam::Four => 4,
                LengthParam::Eight => 8,
            },
            version: self.params.gen_version.value(),
        };
        if self.generated_for != Some(settings) {
            self.pattern = generator::generate(&settings);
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
            if let Some((note, _)) = self.pending_off.take() {
                send_note_off(context, 0, note);
            }
            if let Some((_, note)) = self.sent_note.take() {
                send_note_off(context, 0, note);
            }
        }

        let preview = self.params.preview.value();
        let slide_overlap = (SLIDE_OVERLAP_SECONDS * self.sample_rate) as u32;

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

            let timing = sample_id as u32;

            if let Some((note, remaining)) = self.pending_off {
                if remaining == 0 {
                    send_note_off(context, timing, note);
                    self.pending_off = None;
                } else {
                    self.pending_off = Some((note, remaining - 1));
                }
            }

            if let Some((tempo, pos_beats)) = playback {
                let beat = pos_beats + sample_id as f64 * tempo / 60.0 / self.sample_rate as f64;
                let loop_pos = beat.rem_euclid(self.pattern.length());

                let notes = self.pattern.notes();
                let current = (0..notes.len())
                    .find(|&i| {
                        let note = &notes[i];
                        let legato = notes.get(i + 1).is_some_and(|next| next.slide);
                        let gate = if legato { 1.0 } else { 0.9 };
                        note.start <= loop_pos && loop_pos < note.start + note.len * gate
                    })
                    .map(|index| (index, notes[index].pitch));

                if current != self.sent_note {
                    if let Some((note, _)) = self.pending_off.take() {
                        send_note_off(context, timing, note);
                    }

                    let slide_from = match (self.sent_note, current) {
                        (Some((old, old_pitch)), Some((new, _))) if new == old + 1 && notes[new].slide => {
                            Some(old_pitch)
                        }
                        _ => None,
                    };

                    if slide_from.is_none() {
                        if let Some((_, note)) = self.sent_note {
                            send_note_off(context, timing, note);
                        }
                    }
                    if let Some((index, note)) = current {
                        context.send_event(NoteEvent::NoteOn {
                            timing,
                            voice_id: None,
                            channel: 0,
                            note,
                            velocity: notes[index].velocity,
                        });
                    }
                    if let Some(note) = slide_from {
                        self.pending_off = Some((note, slide_overlap.saturating_sub(1)));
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

fn send_note_off(context: &mut impl ProcessContext<Reroll>, timing: u32, note: u8) {
    context.send_event(NoteEvent::NoteOff {
        timing,
        voice_id: None,
        channel: 0,
        note,
        velocity: 0.0,
    });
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn old_state(params: &[(&str, ParamValue)]) -> PluginState {
        PluginState {
            version: String::new(),
            params: params.iter().map(|(id, value)| (id.to_string(), value.clone())).collect(),
            fields: BTreeMap::new(),
        }
    }

    #[test]
    fn old_projects_keep_generator_v1_and_their_choices() {
        let mut state = old_state(&[("genre", ParamValue::I32(1)), ("scale", ParamValue::I32(2))]);
        Reroll::filter_state(&mut state);

        assert!(matches!(state.params["gen_version"], ParamValue::I32(1)));
        assert!(matches!(&state.params["genre"], ParamValue::String(id) if id == "rawstyle"));
        assert!(matches!(&state.params["scale"], ParamValue::String(id) if id == "phrygian"));
    }

    #[test]
    fn new_projects_keep_their_version() {
        let mut state = old_state(&[
            ("gen_version", ParamValue::I32(LATEST_VERSION)),
            ("genre", ParamValue::String("hard-techno-acid".to_string())),
        ]);
        Reroll::filter_state(&mut state);

        assert!(matches!(state.params["gen_version"], ParamValue::I32(v) if v == LATEST_VERSION));
        assert!(matches!(&state.params["genre"], ParamValue::String(id) if id == "hard-techno-acid"));
    }
}
