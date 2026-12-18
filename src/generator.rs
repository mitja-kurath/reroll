pub const PATTERN_LEN: f64 = 16.0;
const MAX_NOTES: usize = 64;
const BAR_LEN: f64 = 4.0;

const LOWEST_DEGREE: i32 = -2;
const HIGHEST_DEGREE: i32 = 7;

const RHYTHMS: &[&[(f64, f64)]] = &[
    &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.0, 0.5), (2.5, 0.5), (3.0, 0.5), (3.5, 0.5)],
    &[(0.0, 0.5), (0.5, 0.5), (1.0, 1.0), (2.0, 0.5), (2.5, 0.5), (3.0, 1.0)],
    &[(0.0, 1.0), (1.0, 0.5), (1.5, 0.5), (2.0, 0.5), (2.5, 0.5), (3.0, 0.5), (3.5, 0.5)],
    &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.0, 1.0), (3.0, 0.5), (3.5, 0.5)],
    &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 1.0), (2.5, 0.5), (3.0, 1.0)],
];
const MAX_MOTIF: usize = 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scale {
    Minor,
    HarmonicMinor,
    Phrygian,
}

impl Scale {
    fn intervals(self) -> [i32; 7] {
        match self {
            Scale::Minor => [0, 2, 3, 5, 7, 8, 10],
            Scale::HarmonicMinor => [0, 2, 3, 5, 7, 8, 11],
            Scale::Phrygian => [0, 1, 3, 5, 7, 8, 10],
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Note {
    pub start: f64,
    pub length: f64,
    pub note: u8,
}

#[derive(Clone, Copy)]
pub struct Pattern {
    notes: [Note; MAX_NOTES],
    count: usize,
}

impl Pattern {
    pub const EMPTY: Pattern = Pattern {
        notes: [Note { start: 0.0, length: 0.0, note: 0 }; MAX_NOTES],
        count: 0,
    };

    pub fn notes(&self) -> &[Note] {
        &self.notes[..self.count]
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
}

fn step(rng: &mut Rng, degree: i32) -> i32 {
    let size = match rng.below(10) {
        0..=3 => 1,
        4..=7 => 2,
        8 => 0,
        _ => 3 + rng.below(3) as i32,
    };
    let direction = if rng.below(2) == 0 { 1 } else { -1 };

    let next = degree + direction * size;
    if (LOWEST_DEGREE..=HIGHEST_DEGREE).contains(&next) {
        next
    } else {
        degree - direction * size
    }
}

fn to_midi(degree: i32, root: i32, scale: Scale) -> u8 {
    let pitch = root + scale.intervals()[degree.rem_euclid(7) as usize] + 12 * degree.div_euclid(7);
    pitch.clamp(0, 127) as u8
}

pub fn generate(seed: u32, key: u8, scale: Scale) -> Pattern {
    let mut rng = Rng::new(seed as u64);
    let rhythm = RHYTHMS[rng.below(RHYTHMS.len())];
    let len = rhythm.len();

    let mut motif = [0i32; MAX_MOTIF];
    let mut degree = if rng.below(2) == 0 { 0 } else { 4 };
    for slot in motif.iter_mut().take(len) {
        *slot = degree;
        degree = step(&mut rng, degree);
    }

    let mut ending = motif;
    let half = len / 2;
    let mut degree = motif[half - 1];
    for slot in ending.iter_mut().take(len - 1).skip(half) {
        degree = step(&mut rng, degree);
        *slot = degree;
    }
    ending[len - 1] = if ending[len - 2] >= 4 { 7 } else { 0 };

    let root = 60 + key as i32;
    let bars = [(&motif, 0), (&motif, 0), (&motif, -2), (&ending, 0)];

    let mut pattern = Pattern::EMPTY;
    for (bar, (degrees, shift)) in bars.iter().enumerate() {
        for (i, &(start, length)) in rhythm.iter().enumerate() {
            pattern.push(Note {
                start: bar as f64 * BAR_LEN + start,
                length,
                note: to_midi(degrees[i] + shift, root, scale),
            });
        }
    }

    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALES: [Scale; 3] = [Scale::Minor, Scale::HarmonicMinor, Scale::Phrygian];

    fn all_patterns() -> impl Iterator<Item = (u32, u8, Scale, Pattern)> {
        (0..500u32).flat_map(|seed| {
            (0..12u8).flat_map(move |key| {
                SCALES
                    .into_iter()
                    .map(move |scale| (seed, key, scale, generate(seed, key, scale)))
            })
        })
    }

    #[test]
    fn same_seed_gives_same_pattern() {
        for (seed, key, scale, pattern) in all_patterns() {
            assert_eq!(pattern.notes(), generate(seed, key, scale).notes());
        }
    }

    #[test]
    fn every_note_is_in_scale() {
        for (seed, key, scale, pattern) in all_patterns() {
            for note in pattern.notes() {
                let interval = (note.note as i32 - key as i32).rem_euclid(12);
                assert!(
                    scale.intervals().contains(&interval),
                    "seed {seed}, key {key}, {scale:?}: note {} is out of scale",
                    note.note
                );
            }
        }
    }

    #[test]
    fn every_note_starts_before_pattern_end() {
        for (seed, _, _, pattern) in all_patterns() {
            assert!(!pattern.notes().is_empty());
            for note in pattern.notes() {
                assert!(note.start < PATTERN_LEN, "seed {seed}: note starts at {}", note.start);
            }
        }
    }

    #[test]
    fn last_note_is_root() {
        for (seed, key, scale, pattern) in all_patterns() {
            let last = pattern.notes().last().unwrap();
            assert_eq!(
                (last.note as i32 - key as i32).rem_euclid(12),
                0,
                "seed {seed}, key {key}, {scale:?}: ends on {}",
                last.note
            );
        }
    }
}
