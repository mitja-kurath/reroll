use super::{pitch, Genre, Note, Pattern, Rng, Scale, Settings, BAR_LEN};

const MAX_STEPS: usize = 16;
const MAX_BAR_NOTES: usize = 20;
const MAX_BARS: usize = 8;
const STUTTER_NOTES: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Tone {
    deg: i32,
    semi: i32,
}

const fn tone(deg: i32, semi: i32) -> Tone {
    Tone { deg, semi }
}

const ROOT: Tone = tone(0, 0);
const SECOND: Tone = tone(1, 0);
const THIRD: Tone = tone(2, 0);
const FIFTH: Tone = tone(4, 0);
const FLAT_FIVE: Tone = tone(4, -1);
const SEVENTH: Tone = tone(6, 0);
const OCTAVE: Tone = tone(7, 0);
const ARPEGGIO_TONES: [Tone; 4] = [tone(-3, 0), THIRD, FIFTH, OCTAVE];

#[derive(Clone, Copy, Debug)]
struct Step {
    start: f64,
    len: f64,
    accent: bool,
    slide_allowed: bool,
}

const fn n(start: f64, len: f64) -> Step {
    Step { start, len, accent: false, slide_allowed: true }
}

impl Step {
    const fn acc(self) -> Self {
        Step { accent: true, ..self }
    }
}

struct Template {
    steps: &'static [Step],
    arpeggio: bool,
}

const fn rhythm(steps: &'static [Step]) -> Template {
    Template { steps, arpeggio: false }
}

const fn arpeggio(steps: &'static [Step]) -> Template {
    Template { steps, arpeggio: true }
}

enum Accents {
    OnBeat,
    Mask,
    Random { min: usize, max: usize },
}

enum Ending {
    Notes(usize),
    Stutter,
}

pub(super) struct Profile {
    #[cfg_attr(not(test), allow(dead_code))]
    bpm_hint: (u32, u32),
    pub(super) default_scale: Scale,
    progressions: &'static [[i32; 4]],
    templates: &'static [Template],
    max_motif_bars: usize,
    pitch_pool: &'static [(Tone, u32)],
    step_weights: [u32; 4],
    max_leaps: usize,
    leaps_on_strong_beats: bool,
    low: i32,
    high: i32,
    max_distinct_pitches: usize,
    min_notes: usize,
    sparse_min_notes: usize,
    rest_probability: f32,
    sparse_rest_probability: f32,
    repeat_range: (f32, f32),
    slide_probability: f32,
    anticipation: (f32, f64),
    accents: Accents,
    ending: Ending,
    climax: bool,
}

const EUPHORIC: Profile = Profile {
    bpm_hint: (150, 155),
    default_scale: Scale::Minor,
    progressions: &[[0, 5, 2, 6], [5, 6, 0, 0], [0, 3, 5, 6], [3, 5, 6, 0]],
    templates: &[
        rhythm(&[n(0.0, 0.75), n(0.75, 0.75), n(1.5, 0.5), n(2.0, 1.0), n(3.0, 0.5)]),
        rhythm(&[n(0.0, 1.0), n(1.0, 0.5), n(1.5, 0.5), n(2.0, 0.75), n(2.75, 0.75)]),
        rhythm(&[n(0.0, 0.5), n(0.5, 0.5), n(1.0, 1.0), n(2.5, 0.5), n(3.0, 0.5)]),
        rhythm(&[n(0.0, 1.5), n(1.5, 0.5), n(2.0, 0.5), n(2.5, 0.5), n(3.0, 0.5)]),
        rhythm(&[n(0.0, 0.5), n(0.5, 0.5), n(1.0, 0.5), n(1.5, 1.0), n(3.0, 0.5), n(3.5, 0.5)]),
    ],
    max_motif_bars: 1,
    pitch_pool: &[],
    step_weights: [8, 3, 1, 0],
    max_leaps: 1,
    leaps_on_strong_beats: true,
    low: -1,
    high: 5,
    max_distinct_pitches: 5,
    min_notes: 4,
    sparse_min_notes: 3,
    rest_probability: 0.05,
    sparse_rest_probability: 0.6,
    repeat_range: (0.0, 0.25),
    slide_probability: 0.05,
    anticipation: (0.5, 0.5),
    accents: Accents::OnBeat,
    ending: Ending::Notes(3),
    climax: true,
};

const RAWPHORIC: Profile = Profile {
    bpm_hint: (150, 155),
    default_scale: Scale::HarmonicMinor,
    progressions: &[[0, 5, 6, 0], [0, 5, 2, 6], [0, 3, 5, 4]],
    templates: &[
        rhythm(&[n(0.0, 0.75), n(0.75, 0.75).acc(), n(1.5, 0.5).acc(), n(2.25, 0.75).acc(), n(3.0, 0.5)]),
        rhythm(&[n(0.0, 0.75), n(0.75, 0.5).acc(), n(1.5, 0.5).acc(), n(2.0, 0.75), n(2.75, 0.75).acc()]),
        rhythm(&[
            n(0.0, 0.75),
            n(0.75, 0.25).acc(),
            n(1.0, 0.75),
            n(1.75, 0.75).acc(),
            n(2.5, 0.5),
            n(3.25, 0.5).acc(),
        ]),
    ],
    max_motif_bars: 1,
    pitch_pool: &[],
    step_weights: [5, 3, 2, 1],
    max_leaps: 1,
    leaps_on_strong_beats: true,
    low: -3,
    high: 5,
    max_distinct_pitches: 5,
    min_notes: 4,
    sparse_min_notes: 3,
    rest_probability: 0.05,
    sparse_rest_probability: 0.6,
    repeat_range: (0.15, 0.4),
    slide_probability: 0.15,
    anticipation: (0.3, 0.25),
    accents: Accents::Mask,
    ending: Ending::Notes(3),
    climax: false,
};

const RAWSTYLE: Profile = Profile {
    bpm_hint: (150, 160),
    default_scale: Scale::Phrygian,
    progressions: &[[0, 0, 0, 0], [0, 0, 0, 0], [0, 0, 5, 6]],
    templates: &[
        rhythm(&[
            n(0.0, 0.75),
            n(0.75, 0.75).acc(),
            n(1.5, 0.5).acc(),
            n(2.0, 0.75),
            n(2.75, 0.75).acc(),
            n(3.5, 0.25).acc(),
        ]),
        rhythm(&[n(0.0, 0.5), n(0.75, 0.5).acc(), n(1.5, 0.25).acc(), n(1.75, 0.25)]),
        rhythm(&[
            n(0.0, 0.25),
            n(0.25, 0.5).acc(),
            n(1.25, 0.25).acc(),
            n(1.5, 0.5),
            n(2.75, 0.25).acc(),
            n(3.0, 0.5),
        ]),
        rhythm(&[
            n(0.0, 0.25),
            n(0.25, 0.25),
            n(0.5, 0.25),
            n(0.75, 0.5).acc(),
            n(2.0, 0.25),
            n(2.25, 0.25).acc(),
            n(2.75, 0.75).acc(),
        ]),
    ],
    max_motif_bars: 1,
    pitch_pool: &[(ROOT, 4), (SECOND, 2), (FIFTH, 2), (OCTAVE, 2), (FLAT_FIVE, 1)],
    step_weights: [1, 0, 0, 0],
    max_leaps: 0,
    leaps_on_strong_beats: false,
    low: -3,
    high: 8,
    max_distinct_pitches: 4,
    min_notes: 3,
    sparse_min_notes: 2,
    rest_probability: 0.05,
    sparse_rest_probability: 0.5,
    repeat_range: (0.5, 0.7),
    slide_probability: 0.35,
    anticipation: (0.0, 0.0),
    accents: Accents::Mask,
    ending: Ending::Notes(2),
    climax: false,
};

const UPTEMPO_BOUNCY: Profile = Profile {
    bpm_hint: (180, 200),
    default_scale: Scale::Minor,
    progressions: &[[0, 5, 2, 6], [5, 6, 0, 0]],
    templates: &[
        rhythm(&[n(0.0, 0.5), n(0.5, 0.5), n(1.0, 0.5), n(2.0, 0.5), n(2.5, 1.0)]),
        rhythm(&[n(0.0, 0.5), n(1.0, 0.5), n(1.5, 0.5), n(2.5, 0.5), n(3.0, 0.5)]),
        rhythm(&[n(0.0, 0.5), n(0.5, 0.5), n(1.0, 0.5), n(1.75, 0.25), n(2.0, 0.5), n(3.0, 0.5)]),
        rhythm(&[n(0.0, 1.0), n(1.5, 0.5), n(2.0, 0.5), n(3.0, 0.5)]),
    ],
    max_motif_bars: 1,
    pitch_pool: &[],
    step_weights: [6, 4, 1, 0],
    max_leaps: 1,
    leaps_on_strong_beats: false,
    low: -2,
    high: 5,
    max_distinct_pitches: 5,
    min_notes: 3,
    sparse_min_notes: 3,
    rest_probability: 0.05,
    sparse_rest_probability: 0.6,
    repeat_range: (0.2, 0.45),
    slide_probability: 0.05,
    anticipation: (0.0, 0.0),
    accents: Accents::OnBeat,
    ending: Ending::Notes(3),
    climax: false,
};

const UPTEMPO_MINIMAL: Profile = Profile {
    bpm_hint: (190, 220),
    default_scale: Scale::Phrygian,
    progressions: &[[0, 0, 0, 0]],
    templates: &[
        rhythm(&[n(0.5, 0.25).acc(), n(1.5, 0.25), n(2.5, 0.25).acc(), n(3.5, 0.25)]),
        rhythm(&[n(0.75, 0.5).acc(), n(2.75, 0.25).acc()]),
        rhythm(&[n(0.5, 0.5).acc(), n(1.75, 0.25), n(3.5, 0.25).acc()]),
        rhythm(&[n(1.5, 0.75).acc()]),
        rhythm(&[n(0.5, 0.25).acc(), n(0.75, 0.5), n(2.5, 0.25).acc()]),
    ],
    max_motif_bars: 1,
    pitch_pool: &[(ROOT, 4), (SECOND, 2), (OCTAVE, 2), (FLAT_FIVE, 1)],
    step_weights: [1, 0, 0, 0],
    max_leaps: 0,
    leaps_on_strong_beats: false,
    low: -3,
    high: 8,
    max_distinct_pitches: 3,
    min_notes: 1,
    sparse_min_notes: 1,
    rest_probability: 0.05,
    sparse_rest_probability: 0.7,
    repeat_range: (0.4, 0.7),
    slide_probability: 0.2,
    anticipation: (0.0, 0.0),
    accents: Accents::Mask,
    ending: Ending::Stutter,
    climax: false,
};

const HARD_TECHNO_TRANCE: Profile = Profile {
    bpm_hint: (150, 160),
    default_scale: Scale::Minor,
    progressions: &[[0, 5, 2, 6], [0, 6, 5, 6], [0, 0, 5, 6]],
    templates: &[
        arpeggio(&[
            n(0.0, 0.25),
            n(0.25, 0.25),
            n(0.5, 0.25),
            n(0.75, 0.25),
            n(1.0, 0.25),
            n(1.25, 0.25),
            n(1.5, 0.25),
            n(1.75, 0.25),
            n(2.0, 0.25),
            n(2.25, 0.25),
            n(2.5, 0.25),
            n(2.75, 0.25),
            n(3.0, 0.25),
            n(3.25, 0.25),
            n(3.5, 0.25),
            n(3.75, 0.25),
        ]),
        rhythm(&[n(0.5, 0.5), n(1.5, 0.5), n(2.5, 0.5), n(3.5, 0.5)]),
        rhythm(&[n(0.0, 0.5), n(0.5, 0.5), n(1.0, 0.5), n(1.5, 0.5), n(2.5, 0.5), n(3.0, 0.5)]),
        rhythm(&[n(0.0, 0.75), n(0.75, 0.75), n(1.5, 0.5), n(2.0, 0.5), n(2.5, 0.5), n(3.0, 0.5)]),
    ],
    max_motif_bars: 1,
    pitch_pool: &[],
    step_weights: [6, 3, 1, 0],
    max_leaps: 1,
    leaps_on_strong_beats: false,
    low: -2,
    high: 7,
    max_distinct_pitches: 5,
    min_notes: 4,
    sparse_min_notes: 4,
    rest_probability: 0.05,
    sparse_rest_probability: 0.55,
    repeat_range: (0.05, 0.3),
    slide_probability: 0.03,
    anticipation: (0.3, 0.5),
    accents: Accents::OnBeat,
    ending: Ending::Notes(3),
    climax: false,
};

const HARD_TECHNO_ACID: Profile = Profile {
    bpm_hint: (150, 160),
    default_scale: Scale::Phrygian,
    progressions: &[[0, 0, 0, 0]],
    templates: &[
        rhythm(&[
            n(0.0, 0.25),
            n(0.25, 0.25),
            n(0.5, 0.5),
            n(1.0, 0.25),
            n(1.5, 0.25),
            n(1.75, 0.25),
            n(2.25, 0.25),
            n(2.5, 0.5),
            n(3.0, 0.25),
            n(3.5, 0.25),
        ]),
        rhythm(&[
            n(0.0, 0.5),
            n(0.5, 0.25),
            n(0.75, 0.25),
            n(1.25, 0.25),
            n(1.5, 0.5),
            n(2.0, 0.25),
            n(2.25, 0.25),
            n(2.75, 0.25),
            n(3.0, 0.25),
            n(3.25, 0.25),
            n(3.75, 0.25),
        ]),
        rhythm(&[
            n(0.0, 0.25),
            n(0.5, 0.25),
            n(0.75, 0.25),
            n(1.0, 0.25),
            n(1.5, 0.25),
            n(2.0, 0.25),
            n(2.5, 0.25),
            n(2.75, 0.25),
            n(3.0, 0.25),
            n(3.5, 0.25),
        ]),
    ],
    max_motif_bars: 2,
    pitch_pool: &[(ROOT, 5), (OCTAVE, 4), (THIRD, 2), (FIFTH, 2), (SEVENTH, 2), (SECOND, 1)],
    step_weights: [1, 0, 0, 0],
    max_leaps: 0,
    leaps_on_strong_beats: false,
    low: -3,
    high: 8,
    max_distinct_pitches: 5,
    min_notes: 8,
    sparse_min_notes: 6,
    rest_probability: 0.08,
    sparse_rest_probability: 0.6,
    repeat_range: (0.1, 0.35),
    slide_probability: 0.3,
    anticipation: (0.0, 0.0),
    accents: Accents::Random { min: 2, max: 4 },
    ending: Ending::Notes(2),
    climax: false,
};

pub(super) fn profile(genre: Genre) -> &'static Profile {
    match genre {
        Genre::Euphoric => &EUPHORIC,
        Genre::Rawphoric => &RAWPHORIC,
        Genre::Rawstyle => &RAWSTYLE,
        Genre::UptempoBouncy => &UPTEMPO_BOUNCY,
        Genre::UptempoMinimal => &UPTEMPO_MINIMAL,
        Genre::HardTechnoTrance => &HARD_TECHNO_TRANCE,
        Genre::HardTechnoAcid => &HARD_TECHNO_ACID,
    }
}

fn is_strong(position_in_bar: f64) -> bool {
    position_in_bar == 0.0 || position_in_bar == 2.0
}

fn is_chord_tone(degree: i32, chord: i32) -> bool {
    matches!((degree - chord).rem_euclid(7), 0 | 2 | 4)
}

fn is_pickup(previous: &Step, step: &Step) -> bool {
    previous.len < 0.5 && previous.start + previous.len == step.start && step.start.fract() == 0.0
}

fn chord_shift(chord: i32) -> i32 {
    (chord + 3).rem_euclid(7) - 3
}

fn chord_at(progression: &[i32; 4], bars: usize, bar: usize, position_in_bar: f64) -> i32 {
    if bar + 1 == bars && position_in_bar >= 2.0 {
        0
    } else {
        progression[bar % 4]
    }
}

fn snap(degree: i32, chord: i32, range: Option<(i32, i32)>) -> i32 {
    let target = range.map_or(degree, |(low, high)| degree.clamp(low, high));
    let mut fallback = None;
    for distance in 0..=7 {
        for d in [target - distance, target + distance] {
            if is_chord_tone(d, chord) {
                if range.map_or(true, |(low, high)| (low..=high).contains(&d)) {
                    return d;
                }
                fallback.get_or_insert(d);
            }
        }
    }
    fallback.unwrap_or(target)
}

struct Used {
    tones: [Tone; MAX_STEPS],
    count: usize,
    max: usize,
}

impl Used {
    fn new(max: usize) -> Self {
        Used { tones: [ROOT; MAX_STEPS], count: 0, max }
    }

    fn contains(&self, tone: Tone) -> bool {
        self.tones[..self.count].contains(&tone)
    }

    fn allows(&self, tone: Tone) -> bool {
        self.contains(tone) || self.count < self.max
    }

    fn add(&mut self, tone: Tone) {
        if !self.contains(tone) && self.count < MAX_STEPS {
            self.tones[self.count] = tone;
            self.count += 1;
        }
    }

    fn nearest(&self, degree: i32, chord: Option<i32>) -> Option<i32> {
        self.tones[..self.count]
            .iter()
            .filter(|t| t.semi == 0 && chord.map_or(true, |c| is_chord_tone(t.deg, c)))
            .map(|t| t.deg)
            .min_by_key(|d| (d - degree).abs())
    }
}

struct Writer<'a> {
    rng: &'a mut Rng,
    profile: &'static Profile,
    repeat: f32,
    used: Used,
    leaps: usize,
}

impl Writer<'_> {
    fn next_walk(&mut self, previous: i32, strong: bool, chord: i32) -> i32 {
        let profile = self.profile;
        let range = (profile.low, profile.high);

        let mut degree = if self.rng.chance(self.repeat) {
            previous
        } else {
            let mut size = self.rng.weighted(&profile.step_weights) as i32 + 1;
            let leap_allowed = self.leaps < profile.max_leaps && (strong || !profile.leaps_on_strong_beats);
            if size >= 3 && !leap_allowed {
                size = 1 + self.rng.below(2) as i32;
            }
            let direction = if self.rng.below(2) == 0 { 1 } else { -1 };
            let next = previous + direction * size;
            if (range.0..=range.1).contains(&next) {
                next
            } else {
                (previous - direction * size).clamp(range.0, range.1)
            }
        };

        if strong {
            degree = snap(degree, chord, Some(range));
        }
        if !self.used.allows(tone(degree, 0)) {
            degree = self.used.nearest(degree, strong.then_some(chord)).unwrap_or(degree);
        }
        if (degree - previous).abs() >= 3 {
            self.leaps += 1;
        }
        self.used.add(tone(degree, 0));
        degree
    }

    fn next_from_pool(&mut self, previous: Tone) -> Tone {
        if self.rng.chance(self.repeat) {
            return previous;
        }

        let pool = self.profile.pitch_pool;
        let mut weights = [0u32; 8];
        for (weight, &(candidate, w)) in weights.iter_mut().zip(pool) {
            if candidate != previous && self.used.allows(candidate) {
                *weight = w;
            }
        }
        if weights.iter().sum::<u32>() == 0 {
            return previous;
        }

        let chosen = pool[self.rng.weighted(&weights[..pool.len()])].0;
        self.used.add(chosen);
        chosen
    }
}

const MAX_TEMPLATES: usize = 8;
const DENSE_TEMPLATE_BIAS: f32 = 7.0;

fn pick_template<'a>(rng: &mut Rng, templates: &'a [Template], density: f32) -> &'a Template {
    let lift = ((density.clamp(0.0, 1.0) - 0.5) * 2.0).max(0.0);
    let fewest = templates.iter().map(|t| t.steps.len()).min().unwrap_or(0);
    let most = templates.iter().map(|t| t.steps.len()).max().unwrap_or(0);
    if lift == 0.0 || fewest == most {
        return &templates[rng.below(templates.len())];
    }

    let count = templates.len().min(MAX_TEMPLATES);
    let mut order = [0usize; MAX_TEMPLATES];
    for (i, slot) in order.iter_mut().enumerate().take(count) {
        *slot = i;
    }
    order[..count].sort_by_key(|&i| (templates[i].steps.len(), i));

    let weight = |i: usize| {
        let relative = (templates[i].steps.len() - fewest) as f32 / (most - fewest) as f32;
        1.0 + DENSE_TEMPLATE_BIAS * lift * relative
    };
    let total: f32 = order[..count].iter().map(|&i| weight(i)).sum();
    let mut roll = rng.unit() * total;
    for &i in &order[..count] {
        roll -= weight(i);
        if roll < 0.0 {
            return &templates[i];
        }
    }
    &templates[order[count - 1]]
}

fn apply_rests(rng: &mut Rng, steps: &[Step], profile: &Profile, density: f32) -> ([Step; MAX_STEPS], usize) {
    let density = density.clamp(0.0, 1.0);
    let sparse = (1.0 - 2.0 * density).max(0.0);
    let rest = if sparse > 0.0 {
        profile.rest_probability + (profile.sparse_rest_probability - profile.rest_probability) * sparse
    } else {
        profile.rest_probability * (2.0 - 2.0 * density)
    };
    let min_notes = profile.min_notes - ((profile.min_notes - profile.sparse_min_notes) as f32 * sparse).round() as usize;
    let mut kept = [n(0.0, 0.0); MAX_STEPS];
    let mut len = 0;

    for (i, step) in steps.iter().enumerate().take(MAX_STEPS) {
        let protected = i == 0 || is_strong(step.start) || step.len >= 1.0 || (i > 0 && is_pickup(&steps[i - 1], step));
        let remaining = steps.len() - i - 1;
        if !protected && len + remaining >= min_notes && rng.chance(rest) {
            continue;
        }
        kept[len] = *step;
        len += 1;
    }

    (kept, len)
}

#[derive(Clone, Copy)]
struct BarNote {
    start: f64,
    len: f64,
    tone: Tone,
    accent: bool,
    slide: bool,
}

const EMPTY_NOTE: BarNote = BarNote { start: 0.0, len: 0.0, tone: ROOT, accent: false, slide: false };

struct Motif {
    tones: [[Tone; MAX_STEPS]; 2],
    #[cfg_attr(not(test), allow(dead_code))]
    bars: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    len: usize,
}

fn ending_tone(is_final: bool, previous: i32, chord: i32, profile: &Profile) -> Tone {
    let mut best: Option<(bool, i32, i32)> = None;
    for base in [chord, chord + 2, chord + 4, 0] {
        for octave in [-7, 0, 7] {
            let d = base + octave;
            let wanted = if is_final { d.rem_euclid(7) == 0 } else { d.rem_euclid(7) != 0 && is_chord_tone(d, chord) };
            if !wanted {
                continue;
            }
            let outside = !(profile.low..=profile.high).contains(&d);
            let candidate = (outside, (d - previous).abs(), d);
            if best.map_or(true, |b| (candidate.0, candidate.1) < (b.0, b.1)) {
                best = Some(candidate);
            }
        }
    }
    tone(best.map_or(0, |b| b.2), 0)
}

fn build(settings: &Settings, scale: Scale) -> (Pattern, Motif) {
    let profile = profile(settings.genre);
    let mut rng = Rng::new(settings.seed as u64);

    let bars = if settings.bars == 8 { 8 } else { 4 };
    let progression = profile.progressions[rng.below(profile.progressions.len())];
    let template = pick_template(&mut rng, profile.templates, settings.density);
    let motif_bars = 1 + rng.below(profile.max_motif_bars);
    let (steps, len) = apply_rests(&mut rng, template.steps, profile, settings.density);
    let steps = &steps[..len];

    let mut accents = [false; MAX_STEPS];
    match profile.accents {
        Accents::OnBeat => {
            for (accent, step) in accents.iter_mut().zip(steps) {
                *accent = step.start.fract() == 0.0;
            }
        }
        Accents::Mask => {
            for (accent, step) in accents.iter_mut().zip(steps) {
                *accent = step.accent;
            }
        }
        Accents::Random { min, max } => {
            let count = (min + rng.below(max - min + 1)).min(len);
            let mut placed = 0;
            while placed < count {
                let index = rng.below(len);
                if !accents[index] {
                    accents[index] = true;
                    placed += 1;
                }
            }
        }
    }

    let mut slides = [false; MAX_STEPS];
    for (slide, step) in slides.iter_mut().zip(steps) {
        *slide = step.slide_allowed && rng.chance(profile.slide_probability);
    }

    let (repeat_low, repeat_high) = profile.repeat_range;
    let repeat = repeat_low + (repeat_high - repeat_low) * settings.repeat.clamp(0.0, 1.0);
    let pooled = !profile.pitch_pool.is_empty();

    let mut cell = [ROOT; 4];
    let cell_len = 3 + rng.below(2);
    for i in 1..cell_len {
        loop {
            let candidate = ARPEGGIO_TONES[rng.below(ARPEGGIO_TONES.len())];
            if !cell[..i].contains(&candidate) {
                cell[i] = candidate;
                break;
            }
        }
    }

    let first = if pooled || template.arpeggio || rng.below(2) == 0 { ROOT } else { FIFTH };
    let mut writer = Writer { rng: &mut rng, profile, repeat, used: Used::new(profile.max_distinct_pitches), leaps: 0 };
    writer.used.add(first);

    let mut motif = Motif { tones: [[ROOT; MAX_STEPS]; 2], bars: motif_bars, len };
    let mut previous = first;
    for motif_bar in 0..motif_bars {
        for (i, step) in steps.iter().enumerate() {
            let index = motif_bar * len + i;
            let next = if index == 0 {
                first
            } else if template.arpeggio {
                cell[index % cell_len]
            } else if pooled {
                writer.next_from_pool(previous)
            } else {
                tone(writer.next_walk(previous.deg, is_strong(step.start), 0), 0)
            };
            motif.tones[motif_bar][i] = next;
            previous = next;
        }
    }

    let range = (profile.low, profile.high);
    let mut ending_writer = Writer { rng: &mut rng, profile, repeat, used: Used::new(MAX_STEPS), leaps: 0 };
    let mut bar_notes = [[EMPTY_NOTE; MAX_BAR_NOTES]; MAX_BARS];
    let mut bar_counts = [0usize; MAX_BARS];

    for bar in 0..bars {
        let chord = progression[bar % 4];
        let source = &motif.tones[bar % motif_bars][..len];
        let base = chord_shift(chord);
        let shift = [base, base - 7, base + 7]
            .into_iter()
            .min_by_key(|s| source.iter().filter(|t| !(range.0..=range.1).contains(&(t.deg + s))).count())
            .unwrap_or(base);

        let notes = &mut bar_notes[bar];
        for (i, step) in steps.iter().enumerate() {
            let mut t = tone(source[i].deg + shift, source[i].semi);
            if !pooled {
                if !template.arpeggio {
                    t.deg = t.deg.clamp(range.0, range.1);
                }
                if is_strong(step.start) {
                    let snap_range = if template.arpeggio { None } else { Some(range) };
                    t.deg = snap(t.deg, chord_at(&progression, bars, bar, step.start), snap_range);
                }
            }
            notes[i] = BarNote { start: step.start, len: step.len, tone: t, accent: accents[i], slide: slides[i] };
        }
        let mut count = len;

        let is_final = bar + 1 == bars;
        let is_call_end = bars == 8 && bar == 3;
        if is_final || is_call_end {
            let last = len - 1;
            if let Ending::Notes(max_changed) = profile.ending {
                let changed = 1 + ending_writer.rng.below(max_changed.min(len.saturating_sub(1)).max(1));
                for i in (len - changed).max(1)..last {
                    let previous = notes[i - 1].tone;
                    notes[i].tone = if pooled {
                        let relative = tone(previous.deg - shift, previous.semi);
                        let next = ending_writer.next_from_pool(relative);
                        tone(next.deg + shift, next.semi)
                    } else {
                        let chord = chord_at(&progression, bars, bar, notes[i].start);
                        tone(ending_writer.next_walk(previous.deg, is_strong(notes[i].start), chord), 0)
                    };
                }
            }

            let previous = if last > 0 { notes[last - 1].tone.deg } else { notes[last].tone.deg };
            let chord = chord_at(&progression, bars, bar, notes[last].start);
            notes[last].tone = ending_tone(is_final, previous, chord, profile);

            if let Ending::Stutter = profile.ending {
                let stutter = notes[last];
                let hits = (((BAR_LEN - stutter.start) / 0.25) as usize).clamp(1, STUTTER_NOTES);
                for j in 0..hits {
                    notes[last + j] = BarNote {
                        start: stutter.start + j as f64 * 0.25,
                        len: 0.25,
                        accent: j == 0 && stutter.accent,
                        slide: false,
                        ..stutter
                    };
                }
                count = last + hits;
            }
        }

        bar_counts[bar] = count;
    }

    if profile.climax && bars >= 2 {
        let climax_bar = bars - 2;
        let count = bar_counts[climax_bar];
        let highest_except = |notes: &[[BarNote; MAX_BAR_NOTES]; MAX_BARS], skip: Option<usize>| {
            (0..bars)
                .flat_map(|bar| (0..bar_counts[bar]).map(move |i| (bar, i)))
                .filter(|&(bar, i)| bar != climax_bar || skip.is_some_and(|s| s != i))
                .map(|(bar, i)| notes[bar][i].tone.deg)
                .max()
        };

        let bar_top = bar_notes[climax_bar][..count].iter().map(|n| n.tone.deg).max().unwrap_or(0);
        if let Some(others) = highest_except(&bar_notes, None) {
            if bar_top + 7 <= others + 2 {
                for note in &mut bar_notes[climax_bar][..count] {
                    note.tone.deg += 7;
                }
            }
        }

        let chosen = (1..count).max_by(|&a, &b| {
            let (x, y) = (&bar_notes[climax_bar][a], &bar_notes[climax_bar][b]);
            x.tone.deg.cmp(&y.tone.deg).then(x.len.partial_cmp(&y.len).unwrap()).then(b.cmp(&a))
        });
        if let Some(chosen) = chosen {
            let highest = highest_except(&bar_notes, Some(chosen)).unwrap_or(0);
            let note = &mut bar_notes[climax_bar][chosen];
            let mut peak = note.tone.deg.max(highest + 1);
            if is_strong(note.start) {
                let chord = chord_at(&progression, bars, climax_bar, note.start);
                while !is_chord_tone(peak, chord) {
                    peak += 1;
                }
            }
            note.tone = tone(peak, 0);
        }
    }

    let (anticipation_chance, amount) = profile.anticipation;
    for bar in 1..bars {
        if !matches!(bar % 4, 1 | 2) || !rng.chance(anticipation_chance) {
            continue;
        }
        let first = bar_notes[bar][0];
        if first.start != 0.0 || first.len >= 1.0 || first.len + amount >= 2.0 {
            continue;
        }
        let limit = BAR_LEN - amount;
        let previous_last = bar_counts[bar - 1] - 1;
        let previous = &mut bar_notes[bar - 1][previous_last];
        if previous.start + previous.len > limit {
            if previous.start >= limit {
                continue;
            }
            previous.len = limit - previous.start;
        }
        bar_notes[bar][0].start = -amount;
        bar_notes[bar][0].len += amount;
    }

    let root = 60 + settings.key as i32;
    let mut pattern = Pattern::new(progression, bars);
    let mut previous: Option<Note> = None;
    for bar in 0..bars {
        for note in &bar_notes[bar][..bar_counts[bar]] {
            let start = bar as f64 * BAR_LEN + note.start;
            let pitch = pitch(note.tone.deg, note.tone.semi, root, scale);
            let slide = note.slide
                && previous.is_some_and(|p| p.start + p.len == start && p.pitch != pitch);
            let new = Note { start, len: note.len, pitch, velocity: if note.accent { 1.0 } else { 0.7 }, slide };
            pattern.push(new);
            previous = Some(new);
        }
    }

    (pattern, motif)
}

pub(super) fn generate(settings: &Settings, scale: Scale) -> Pattern {
    build(settings, scale).0
}

#[cfg(test)]
mod tests {
    use super::*;

    const GENRES: [Genre; 7] = [
        Genre::Euphoric,
        Genre::Rawphoric,
        Genre::Rawstyle,
        Genre::UptempoBouncy,
        Genre::UptempoMinimal,
        Genre::HardTechnoTrance,
        Genre::HardTechnoAcid,
    ];
    const SCALES: [Option<Scale>; 5] =
        [None, Some(Scale::Minor), Some(Scale::HarmonicMinor), Some(Scale::Phrygian), Some(Scale::Major)];
    const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

    fn settings(seed: u32, genre: Genre) -> Settings {
        Settings { seed, key: 5, scale: None, genre, density: 0.5, repeat: 0.5, bars: 4, version: 2 }
    }

    fn all_settings() -> impl Iterator<Item = Settings> {
        (0..40u32).flat_map(|seed| {
            GENRES.into_iter().flat_map(move |genre| {
                [0u8, 5, 11].into_iter().flat_map(move |key| {
                    SCALES.into_iter().flat_map(move |scale| {
                        [4, 8].into_iter().flat_map(move |bars| {
                            [0.0, 0.5, 1.0].into_iter().flat_map(move |density| {
                                [0.0, 0.5, 1.0].into_iter().map(move |repeat| Settings {
                                    seed,
                                    key,
                                    scale,
                                    genre,
                                    density,
                                    repeat,
                                    bars,
                                    version: 2,
                                })
                            })
                        })
                    })
                })
            })
        })
    }

    fn scale_of(settings: &Settings) -> Scale {
        settings.scale.unwrap_or(profile(settings.genre).default_scale)
    }

    fn build_for(settings: &Settings) -> (Pattern, Motif) {
        build(settings, scale_of(settings))
    }

    fn pitch_class(note: &Note, settings: &Settings) -> i32 {
        (note.pitch as i32 - settings.key as i32).rem_euclid(12)
    }

    fn chord_pitch_classes(chord: i32, scale: Scale) -> [i32; 3] {
        [0, 2, 4].map(|step| scale.intervals()[(chord + step).rem_euclid(7) as usize])
    }

    fn bar_of(note: &Note) -> usize {
        (note.start / BAR_LEN) as usize
    }

    fn motif_tones(motif: &Motif) -> impl Iterator<Item = Tone> + '_ {
        (0..motif.bars).flat_map(move |bar| motif.tones[bar][..motif.len].iter().copied())
    }

    #[test]
    fn rests_never_drop_beats_one_and_three() {
        for genre in GENRES {
            let profile = profile(genre);
            for template in profile.templates {
                for seed in 0..300u64 {
                    for density in [0.0, 0.25, 0.5] {
                        let (kept, len) = apply_rests(&mut Rng::new(seed), template.steps, profile, density);
                        for step in template.steps.iter().filter(|step| is_strong(step.start)) {
                            assert!(
                                kept[..len].iter().any(|k| k.start == step.start),
                                "{genre:?} dropped the note on beat {} at density {density}",
                                step.start + 1.0
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn higher_density_gives_same_or_more_notes_on_average() {
        const DENSITIES: [f32; 5] = [0.0, 0.25, 0.5, 0.75, 1.0];
        for genre in GENRES {
            let templates = profile(genre).templates;
            let varied = templates.iter().any(|t| t.steps.len() != templates[0].steps.len());
            let mut averages = [0.0f64; DENSITIES.len()];
            for (average, &density) in averages.iter_mut().zip(&DENSITIES) {
                let mut total = 0usize;
                let mut runs = 0usize;
                for seed in 0..1000u32 {
                    for bars in [4, 8] {
                        let settings = Settings { density, bars, ..settings(seed, genre) };
                        total += generate(&settings, scale_of(&settings)).notes().len();
                        runs += 1;
                    }
                }
                *average = total as f64 / runs as f64;
            }
            let sparse_ratio = averages[0] / averages[2];
            assert!(
                (0.65..=0.75).contains(&sparse_ratio),
                "{genre:?} at 0% density should have 25-35% fewer notes than at 50%: {averages:?}"
            );
            for pair in averages.windows(2) {
                assert!(pair[1] >= pair[0], "{genre:?} gets sparser as density rises: {averages:?}");
            }
            if varied {
                assert!(averages[4] > averages[2], "{genre:?} upper density half does nothing: {averages:?}");
            }
        }
    }

    #[test]
    fn same_seed_gives_same_pattern() {
        for settings in all_settings() {
            assert_eq!(build_for(&settings).0.notes(), build_for(&settings).0.notes());
        }
    }

    #[test]
    fn every_note_is_in_scale_or_a_pool_tension_tone() {
        for settings in all_settings() {
            let scale = scale_of(&settings);
            let (pattern, _) = build_for(&settings);
            let tensions: Vec<i32> = profile(settings.genre)
                .pitch_pool
                .iter()
                .filter(|(t, _)| t.semi != 0)
                .flat_map(|(t, _)| {
                    pattern.progression.map(|chord| {
                        (scale.intervals()[(t.deg + chord_shift(chord)).rem_euclid(7) as usize] + t.semi)
                            .rem_euclid(12)
                    })
                })
                .collect();
            for note in pattern.notes() {
                let pc = pitch_class(note, &settings);
                assert!(
                    scale.intervals().contains(&pc) || tensions.contains(&pc),
                    "{settings:?}: pitch {} is out of scale",
                    note.pitch
                );
            }
        }
    }

    #[test]
    fn every_note_starts_inside_the_pattern() {
        for settings in all_settings() {
            let (pattern, _) = build_for(&settings);
            assert!(!pattern.notes().is_empty());
            assert_eq!(pattern.length(), settings.bars as f64 * BAR_LEN);
            for pair in pattern.notes().windows(2) {
                assert!(pair[0].start < pair[1].start, "{settings:?}: notes out of order");
                assert!(pair[0].start + pair[0].len <= pair[1].start, "{settings:?}: notes overlap");
            }
            for note in pattern.notes() {
                assert!((0.0..pattern.length()).contains(&note.start), "{settings:?}: starts at {}", note.start);
            }
        }
    }

    #[test]
    fn last_note_is_root() {
        for settings in all_settings() {
            let (pattern, _) = build_for(&settings);
            let last = pattern.notes().last().unwrap();
            assert_eq!(pitch_class(last, &settings), 0, "{settings:?}: ends on {}", last.pitch);
        }
    }

    #[test]
    fn eight_bar_phrase_is_call_and_response() {
        for settings in all_settings().filter(|s| s.bars == 8) {
            let (pattern, _) = build_for(&settings);
            let call_end = pattern.notes().iter().filter(|n| bar_of(n) == 3).last().unwrap();
            let pc = pitch_class(call_end, &settings);
            let chord = pattern.chord_at(call_end.start);
            assert!(
                pc != 0 && chord_pitch_classes(chord, scale_of(&settings)).contains(&pc),
                "{settings:?}: bar 4 ends on {} (chord {chord})",
                call_end.pitch
            );
        }
    }

    #[test]
    fn strong_beats_are_chord_tones_in_melodic_genres() {
        for settings in all_settings().filter(|s| profile(s.genre).pitch_pool.is_empty()) {
            let (pattern, _) = build_for(&settings);
            for note in pattern.notes().iter().filter(|n| is_strong(n.start % BAR_LEN)) {
                let chord = pattern.chord_at(note.start);
                assert!(
                    chord_pitch_classes(chord, scale_of(&settings)).contains(&pitch_class(note, &settings)),
                    "{settings:?}: pitch {} at beat {} is not in chord {chord}",
                    note.pitch,
                    note.start
                );
            }
        }
    }

    #[test]
    fn motifs_stay_within_distinct_pitch_limit() {
        for settings in all_settings() {
            let (_, motif) = build_for(&settings);
            let mut distinct: Vec<Tone> = Vec::new();
            for t in motif_tones(&motif) {
                if !distinct.contains(&t) {
                    distinct.push(t);
                }
            }
            let limit = profile(settings.genre).max_distinct_pitches;
            assert!(distinct.len() <= limit, "{settings:?}: {} distinct pitches", distinct.len());
            if matches!(settings.genre, Genre::Rawstyle | Genre::UptempoMinimal) {
                assert!(distinct.len() <= 4);
            }
        }
    }

    #[test]
    fn screech_lanes_repeat_within_target_range() {
        for genre in [Genre::Rawstyle, Genre::UptempoMinimal] {
            let (low, high) = profile(genre).repeat_range;
            for slider in [0.0, 0.5, 1.0] {
                let mut repeats = 0;
                let mut moves = 0;
                for seed in 0..1000 {
                    let (_, motif) = build_for(&Settings { repeat: slider, ..settings(seed, genre) });
                    let tones: Vec<Tone> = motif_tones(&motif).collect();
                    for pair in tones.windows(2) {
                        moves += 1;
                        if pair[0] == pair[1] {
                            repeats += 1;
                        }
                    }
                }
                let ratio = repeats as f32 / moves as f32;
                let expected = low + (high - low) * slider;
                assert!(
                    (ratio - expected).abs() < 0.08 && ratio >= low - 0.05 && ratio <= high + 0.05,
                    "{genre:?} at repeat {slider}: ratio {ratio:.2}, expected about {expected:.2}"
                );
            }
        }
    }

    #[test]
    fn rhythm_templates_are_valid_and_leave_rests() {
        for genre in GENRES {
            for (index, template) in profile(genre).templates.iter().enumerate() {
                let steps = template.steps;
                assert!(!steps.is_empty() && steps.len() <= MAX_STEPS);
                for pair in steps.windows(2) {
                    assert!(pair[0].start + pair[0].len <= pair[1].start, "{genre:?} template {index} overlaps");
                }
                let last = steps.last().unwrap();
                assert!(last.start + last.len <= BAR_LEN, "{genre:?} template {index} spills over the bar");
                if !template.arpeggio {
                    let covered: f64 = steps.iter().map(|s| s.len).sum();
                    assert!(covered < BAR_LEN, "{genre:?} template {index} has no rest");
                }
            }
        }
    }

    #[test]
    fn euphoric_breathes_without_whole_notes() {
        for settings in all_settings().filter(|s| s.genre == Genre::Euphoric) {
            let (pattern, _) = build_for(&settings);
            for bar in 0..settings.bars {
                assert!(
                    pattern.notes().iter().any(|n| bar_of(n) == bar && n.len >= 1.0),
                    "{settings:?}: bar {} has no long note",
                    bar + 1
                );
            }
            for note in pattern.notes() {
                assert!(note.len < 2.0, "{settings:?}: note of {} beats", note.len);
            }
        }
    }

    #[test]
    fn euphoric_climax_is_a_single_peak_in_the_penultimate_bar() {
        for settings in all_settings().filter(|s| s.genre == Genre::Euphoric) {
            let (pattern, _) = build_for(&settings);
            let peak = pattern.notes().iter().map(|n| n.pitch).max().unwrap();
            let peaks: Vec<&Note> = pattern.notes().iter().filter(|n| n.pitch == peak).collect();
            assert_eq!(peaks.len(), 1, "{settings:?}: peak appears {} times", peaks.len());
            assert_eq!(bar_of(peaks[0]), settings.bars - 2, "{settings:?}: peak in wrong bar");
        }
    }

    #[test]
    fn uptempo_bouncy_uses_sixteenths_only_as_pickups() {
        for settings in all_settings().filter(|s| s.genre == Genre::UptempoBouncy) {
            let (pattern, _) = build_for(&settings);
            let notes = pattern.notes();
            for (i, note) in notes.iter().enumerate() {
                let sixteenth = note.len < 0.5 || (note.start * 2.0).fract() != 0.0;
                if !sixteenth {
                    continue;
                }
                let next = notes.get(i + 1);
                assert!(
                    note.len <= 0.25
                        && next.is_some_and(|next| next.start == note.start + note.len && next.start.fract() == 0.0),
                    "{settings:?}: 16th at beat {} is not a pickup",
                    note.start
                );
            }
        }
    }

    #[test]
    fn slides_only_connect_touching_notes() {
        let mut slides = 0;
        for settings in all_settings() {
            let (pattern, _) = build_for(&settings);
            let notes = pattern.notes();
            assert!(!notes[0].slide);
            for pair in notes.windows(2) {
                if pair[1].slide {
                    slides += 1;
                    assert_eq!(pair[0].start + pair[0].len, pair[1].start, "{settings:?}: slide over a gap");
                    assert_ne!(pair[0].pitch, pair[1].pitch, "{settings:?}: slide to the same pitch");
                }
            }
        }
        assert!(slides > 0);
    }

    #[test]
    fn on_beat_accents_follow_the_beat() {
        for settings in all_settings().filter(|s| matches!(profile(s.genre).accents, Accents::OnBeat)) {
            for note in build_for(&settings).0.notes() {
                let anticipation = (note.start / BAR_LEN).ceil() * BAR_LEN < note.start + note.len;
                let expected = if note.start.fract() == 0.0 || anticipation { 1.0 } else { 0.7 };
                assert_eq!(note.velocity, expected, "{settings:?}: beat {}", note.start);
            }
        }
    }

    #[test]
    fn bpm_hints_are_plausible() {
        for genre in GENRES {
            let (low, high) = profile(genre).bpm_hint;
            assert!(120 <= low && low <= high && high <= 240, "{genre:?}");
        }
    }

    #[test]
    #[ignore]
    fn print_samples() {
        for genre in GENRES {
            println!("== {genre:?} (scale {:?}, {:?} bpm)", profile(genre).default_scale, profile(genre).bpm_hint);
            for seed in 0..10 {
                let (pattern, _) = build_for(&settings(seed, genre));
                let mut line = format!("seed {seed:>4}:");
                let mut bar = 0;
                for note in pattern.notes() {
                    if bar_of(note) != bar {
                        bar = bar_of(note);
                        line.push_str(" |");
                    }
                    line.push_str(&format!(
                        " {}{}{}{}@{}/{}",
                        if note.slide { "~" } else { "" },
                        NOTE_NAMES[note.pitch as usize % 12],
                        note.pitch / 12 - 1,
                        if note.velocity >= 1.0 { "!" } else { "" },
                        note.start % BAR_LEN,
                        note.len
                    ));
                }
                println!("{line}");
            }
        }
    }
}
