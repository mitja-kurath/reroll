mod v1;
mod v2;

pub const LATEST_VERSION: i32 = 2;
pub const MAX_NOTES: usize = 128;
const BAR_LEN: f64 = 4.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scale {
    Minor,
    HarmonicMinor,
    Phrygian,
    Major,
}

impl Scale {
    fn intervals(self) -> [i32; 7] {
        match self {
            Scale::Minor => [0, 2, 3, 5, 7, 8, 10],
            Scale::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
            Scale::Phrygian => [0, 1, 3, 5, 7, 8, 10],
            Scale::Major => [0, 2, 4, 5, 7, 9, 11],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Genre {
    Euphoric,
    Rawphoric,
    Rawstyle,
    UptempoBouncy,
    UptempoMinimal,
    HardTechnoTrance,
    HardTechnoAcid,
}

impl Genre {
    pub fn default_scale(self) -> Scale {
        v2::profile(self).default_scale
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    pub seed: u32,
    pub key: u8,
    pub scale: Option<Scale>,
    pub genre: Genre,
    pub density: f32,
    pub repeat: f32,
    pub bars: usize,
    pub version: i32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Note {
    pub start: f64,
    pub len: f64,
    pub pitch: u8,
    pub velocity: f32,
    pub slide: bool,
}

#[derive(Clone, Copy)]
pub struct Pattern {
    notes: [Note; MAX_NOTES],
    count: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    progression: [i32; 4],
    bars: usize,
}

impl Pattern {
    pub const EMPTY: Pattern = Pattern {
        notes: [Note { start: 0.0, len: 0.0, pitch: 0, velocity: 0.0, slide: false }; MAX_NOTES],
        count: 0,
        progression: [0; 4],
        bars: 4,
    };

    fn new(progression: [i32; 4], bars: usize) -> Self {
        Pattern { progression, bars, ..Pattern::EMPTY }
    }

    pub fn notes(&self) -> &[Note] {
        &self.notes[..self.count]
    }

    pub fn length(&self) -> f64 {
        self.bars as f64 * BAR_LEN
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn chord_at(&self, beat: f64) -> i32 {
        let bar = (beat / BAR_LEN) as usize;
        let position = beat - bar as f64 * BAR_LEN;
        if bar + 1 == self.bars && position >= 2.0 {
            0
        } else {
            self.progression[bar % 4]
        }
    }

    fn push(&mut self, note: Note) {
        if self.count < MAX_NOTES {
            self.notes[self.count] = note;
            self.count += 1;
        }
    }
}

struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        Rng(if z == 0 { 1 } else { z })
    }

    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn unit(&mut self) -> f32 {
        (self.next() >> 40) as f32 / (1u64 << 24) as f32
    }

    fn chance(&mut self, probability: f32) -> bool {
        ((self.next() >> 40) as f32 / (1u64 << 24) as f32) < probability
    }

    fn weighted(&mut self, weights: &[u32]) -> usize {
        let total: u32 = weights.iter().sum();
        let mut roll = self.below(total as usize) as u32;
        for (index, &weight) in weights.iter().enumerate() {
            if roll < weight {
                return index;
            }
            roll -= weight;
        }
        0
    }
}

fn pitch(degree: i32, semitones: i32, root: i32, scale: Scale) -> u8 {
    let pitch = root + scale.intervals()[degree.rem_euclid(7) as usize] + 12 * degree.div_euclid(7) + semitones;
    pitch.clamp(0, 127) as u8
}

pub fn generate(settings: &Settings) -> Pattern {
    let scale = settings.scale.unwrap_or(settings.genre.default_scale());
    match settings.version {
        1 => v1::generate(&v1::Settings {
            seed: settings.seed,
            key: settings.key,
            scale,
            genre: match settings.genre {
                Genre::Euphoric => v1::Genre::Euphoric,
                Genre::Rawphoric | Genre::Rawstyle => v1::Genre::Rawstyle,
                Genre::UptempoBouncy | Genre::UptempoMinimal => v1::Genre::Uptempo,
                Genre::HardTechnoTrance | Genre::HardTechnoAcid => v1::Genre::HardTechno,
            },
            density: settings.density,
            repeat: settings.repeat,
            bars: settings.bars,
        }),
        _ => v2::generate(settings, scale),
    }
}
