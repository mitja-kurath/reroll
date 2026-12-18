use super::{pitch, Note, Pattern, Rng, Scale, BAR_LEN};

const MAX_BAR_NOTES: usize = 16;

type Rhythm = &'static [(f64, f64)];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Genre {
    Euphoric,
    Rawstyle,
    Uptempo,
    HardTechno,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) struct Settings {
    pub seed: u32,
    pub key: u8,
    pub scale: Scale,
    pub genre: Genre,
    pub density: f32,
    pub repeat: f32,
    pub bars: usize,
}

struct Profile {
    rhythms: &'static [Rhythm],
    progressions: &'static [[i32; 4]],
    step_weights: [u32; 5],
    repeat_bias: f32,
    low: i32,
    high: i32,
    pool: &'static [i32],
    max_motif_bars: usize,
    climax_octave: bool,
}

const EUPHORIC: Profile = Profile {
    rhythms: &[
        &[(0.0, 1.0), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0)],
        &[(0.0, 1.5), (1.5, 0.5), (2.0, 2.0)],
        &[(0.0, 1.0), (1.0, 0.5), (1.5, 0.5), (2.0, 2.0)],
        &[(0.0, 0.5), (0.5, 0.5), (1.0, 1.0), (2.0, 1.0), (3.0, 1.0)],
        &[(0.0, 2.0), (2.0, 1.0), (3.0, 1.0)],
    ],
    progressions: &[[0, 5, 2, 6], [0, 3, 5, 6]],
    step_weights: [6, 3, 1, 0, 0],
    repeat_bias: 0.05,
    low: -2,
    high: 7,
    pool: &[],
    max_motif_bars: 1,
    climax_octave: true,
};

const RAWSTYLE: Profile = Profile {
    rhythms: &[
        &[(0.0, 0.75), (0.75, 0.75), (1.5, 0.5), (2.0, 0.75), (2.75, 0.75), (3.5, 0.5)],
        &[(0.0, 0.75), (0.75, 0.75), (1.5, 0.5), (2.0, 0.5), (2.5, 0.5), (3.0, 1.0)],
        &[(0.0, 0.5), (0.5, 0.25), (0.75, 0.75), (1.5, 0.5), (2.0, 0.75), (2.75, 0.75), (3.5, 0.5)],
        &[(0.0, 0.75), (0.75, 0.25), (1.0, 0.5), (1.5, 0.5), (2.0, 0.75), (2.75, 0.75), (3.5, 0.5)],
    ],
    progressions: &[[0, 5, 6, 0], [0, 3, 5, 4]],
    step_weights: [5, 3, 1, 1, 0],
    repeat_bias: 0.45,
    low: -3,
    high: 7,
    pool: &[],
    max_motif_bars: 1,
    climax_octave: false,
};

const UPTEMPO: Profile = Profile {
    rhythms: &[
        &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.0, 0.5), (2.5, 0.5), (3.0, 0.5), (3.5, 0.5)],
        &[
            (0.0, 0.25), (0.25, 0.25), (0.5, 0.5), (1.0, 0.5), (1.5, 0.5),
            (2.0, 0.25), (2.25, 0.25), (2.5, 0.5), (3.0, 0.5), (3.5, 0.5),
        ],
        &[
            (0.0, 0.5), (0.5, 0.25), (0.75, 0.25), (1.0, 0.5), (1.5, 0.5),
            (2.0, 0.5), (2.5, 0.25), (2.75, 0.25), (3.0, 0.5), (3.5, 0.5),
        ],
        &[
            (0.0, 0.25), (0.25, 0.25), (0.5, 0.25), (0.75, 0.25),
            (1.0, 0.25), (1.25, 0.25), (1.5, 0.25), (1.75, 0.25),
            (2.0, 0.25), (2.25, 0.25), (2.5, 0.25), (2.75, 0.25),
            (3.0, 0.25), (3.25, 0.25), (3.5, 0.25), (3.75, 0.25),
        ],
    ],
    progressions: &[[0, 5, 6, 0], [0, 5, 2, 6]],
    step_weights: [7, 3, 0, 0, 0],
    repeat_bias: 0.35,
    low: -1,
    high: 5,
    pool: &[],
    max_motif_bars: 1,
    climax_octave: false,
};

const HARD_TECHNO: Profile = Profile {
    rhythms: &[
        &[(0.0, 0.5), (0.5, 0.5), (1.0, 0.5), (1.5, 0.5), (2.0, 0.5), (2.5, 0.5), (3.0, 0.5), (3.5, 0.5)],
        &[(0.0, 0.25), (0.5, 0.25), (0.75, 0.25), (1.5, 0.5), (2.0, 0.25), (2.5, 0.25), (2.75, 0.25), (3.5, 0.5)],
        &[(0.0, 0.75), (0.75, 0.75), (1.5, 0.5), (2.0, 0.75), (2.75, 0.75), (3.5, 0.5)],
    ],
    progressions: &[[0, 0, 0, 0]],
    step_weights: [1, 0, 0, 0, 0],
    repeat_bias: 0.3,
    low: -3,
    high: 7,
    pool: &[0, 0, 0, 4, 4, 7, -3],
    max_motif_bars: 2,
    climax_octave: false,
};

fn profile(genre: Genre) -> &'static Profile {
    match genre {
        Genre::Euphoric => &EUPHORIC,
        Genre::Rawstyle => &RAWSTYLE,
        Genre::Uptempo => &UPTEMPO,
        Genre::HardTechno => &HARD_TECHNO,
    }
}

fn is_strong(position_in_bar: f64) -> bool {
    position_in_bar == 0.0 || position_in_bar == 2.0
}

fn is_chord_tone(degree: i32, chord: i32) -> bool {
    matches!((degree - chord).rem_euclid(7), 0 | 2 | 4)
}

fn chord_at(progression: &[i32; 4], bars: usize, bar: usize, position_in_bar: f64) -> i32 {
    if bar + 1 == bars && position_in_bar >= 2.0 {
        0
    } else {
        progression[bar % 4]
    }
}

fn snap_to_chord(degree: i32, chord: i32, profile: &Profile) -> i32 {
    let target = degree.clamp(profile.low, profile.high);
    (0..=7)
        .flat_map(|distance| [target - distance, target + distance])
        .find(|&d| (profile.low..=profile.high).contains(&d) && is_chord_tone(d, chord))
        .unwrap_or(chord)
}

fn next_degree(rng: &mut Rng, previous: i32, profile: &Profile, repeat: f32) -> i32 {
    if rng.chance(repeat) {
        return previous;
    }
    if !profile.pool.is_empty() {
        return profile.pool[rng.below(profile.pool.len())];
    }

    let size = rng.weighted(&profile.step_weights) as i32 + 1;
    let direction = if rng.below(2) == 0 { 1 } else { -1 };
    let next = previous + direction * size;
    if (profile.low..=profile.high).contains(&next) {
        next
    } else {
        (previous - direction * size).clamp(profile.low, profile.high)
    }
}

fn apply_density(rng: &mut Rng, template: Rhythm, density: f32) -> ([(f64, f64); MAX_BAR_NOTES], usize) {
    let drop_chance = ((0.5 - density) * 2.0).max(0.0) * 0.6;
    let split_chance = ((density - 0.5) * 2.0).max(0.0) * 0.6;

    let mut rhythm = [(0.0, 0.0); MAX_BAR_NOTES];
    let mut len = 0;
    let mut push = |note: (f64, f64)| {
        if len < MAX_BAR_NOTES {
            rhythm[len] = note;
            len += 1;
        }
    };

    for &(start, length) in template {
        if !is_strong(start) && rng.chance(drop_chance) {
            continue;
        }
        if length >= 0.5 && rng.chance(split_chance) {
            push((start, 0.25));
            push((start + 0.25, length - 0.25));
        } else {
            push((start, length));
        }
    }

    (rhythm, len)
}

fn chord_shift(chord: i32) -> i32 {
    (chord + 3).rem_euclid(7) - 3
}

pub(super) fn generate(settings: &Settings) -> Pattern {
    let profile = profile(settings.genre);
    let mut rng = Rng::new(settings.seed as u64);

    let bars = if settings.bars == 8 { 8 } else { 4 };
    let progression = profile.progressions[rng.below(profile.progressions.len())];
    let template = profile.rhythms[rng.below(profile.rhythms.len())];
    let (rhythm, len) = apply_density(&mut rng, template, settings.density.clamp(0.0, 1.0));
    let rhythm = &rhythm[..len];
    let repeat = profile.repeat_bias + (1.0 - profile.repeat_bias) * settings.repeat.clamp(0.0, 1.0);
    let motif_bars = 1 + rng.below(profile.max_motif_bars);
    let climax_jump = profile.climax_octave && rng.chance(0.5);

    let mut motif = [[0i32; MAX_BAR_NOTES]; 2];
    let mut degree = if profile.pool.is_empty() && rng.below(2) == 1 { 4 } else { 0 };
    for motif_bar in motif.iter_mut().take(motif_bars) {
        for slot in motif_bar.iter_mut().take(len) {
            *slot = degree;
            degree = next_degree(&mut rng, degree, profile, repeat);
        }
    }

    let root = 60 + settings.key as i32;
    let mut pattern = Pattern::new(progression, bars);

    for bar in 0..bars {
        let source = &motif[bar % motif_bars][..len];
        let shift = chord_shift(progression[bar % 4]);
        let shift = [shift, shift - 7, shift + 7]
            .into_iter()
            .min_by_key(|s| {
                source
                    .iter()
                    .filter(|&&d| !(profile.low..=profile.high).contains(&(d + s)))
                    .count()
            })
            .unwrap_or(shift);

        let mut degrees = [0i32; MAX_BAR_NOTES];
        for (i, &(start, _)) in rhythm.iter().enumerate() {
            let mut d = (source[i] + shift).clamp(profile.low, profile.high);
            if is_strong(start) {
                d = snap_to_chord(d, chord_at(&progression, bars, bar, start), profile);
            }
            degrees[i] = d;
        }

        let is_final = bar + 1 == bars;
        let is_call_end = bars == 8 && bar == 3;
        if is_final || is_call_end {
            let half = rhythm.iter().position(|&(start, _)| start >= 2.0).unwrap_or(len - 1).max(1);
            for i in half..len {
                let start = rhythm[i].0;
                let mut d = next_degree(&mut rng, degrees[i - 1], profile, repeat);
                if is_strong(start) {
                    d = snap_to_chord(d, chord_at(&progression, bars, bar, start), profile);
                }
                degrees[i] = d;
            }

            let last = len - 1;
            degrees[last] = if is_final {
                [0, 7, -7]
                    .into_iter()
                    .filter(|d| (profile.low..=profile.high).contains(d))
                    .min_by_key(|d| (d - degrees[last.max(1) - 1]).abs())
                    .unwrap_or(0)
            } else {
                snap_to_chord(degrees[last], chord_at(&progression, bars, bar, rhythm[last].0), profile)
            };
        }

        if climax_jump && bar + 2 == bars {
            for (i, &(start, _)) in rhythm.iter().enumerate() {
                if start >= 2.0 {
                    degrees[i] += 7;
                }
            }
        }

        for (i, &(start, length)) in rhythm.iter().enumerate() {
            pattern.push(Note {
                start: bar as f64 * BAR_LEN + start,
                len: length,
                pitch: pitch(degrees[i], 0, root, settings.scale),
                velocity: if start.fract() == 0.0 { 1.0 } else { 0.7 },
                slide: false,
            });
        }
    }

    pattern
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn output_is_frozen() {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut mix = |value: u64| {
            hash ^= value;
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        };
        for seed in 0..200u32 {
            for key in [0u8, 5, 11] {
                for scale in [Scale::Minor, Scale::HarmonicMinor, Scale::Phrygian] {
                    for genre in [Genre::Euphoric, Genre::Rawstyle, Genre::Uptempo, Genre::HardTechno] {
                        for bars in [4usize, 8] {
                            for density in [0.0f32, 0.5, 1.0] {
                                for repeat in [0.0f32, 0.2, 1.0] {
                                    let pattern =
                                        generate(&Settings { seed, key, scale, genre, density, repeat, bars });
                                    mix(pattern.notes().len() as u64);
                                    for note in pattern.notes() {
                                        mix(note.start.to_bits());
                                        mix(note.len.to_bits());
                                        mix(note.pitch as u64);
                                        mix(note.velocity.to_bits() as u64);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(hash, 0xd7c7_94d2_c9ad_dd23);
    }
}
