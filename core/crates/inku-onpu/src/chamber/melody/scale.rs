//! What the melody needs to know of a scale: its steps, its resting tones and
//! the chords it holds without a clash.
use crate::Tuning;

/// The second resting tone and the tone that leads home, copied from
/// `onpu-scales-v1.json` (a test compares the two tables).
#[rustfmt::skip]
pub const RESTING: &[(&str, u8, u8)] = &[
    ("jp_miyakobushi", 3, 1),
    ("jp_ritsu", 3, 1),
    ("jp_yo", 3, 4),
    ("jp_ryukyu", 3, 4),
    ("id_pelog", 3, 6),
    ("id_slendro", 3, 4),
    ("in_bhairav", 4, 6),
    ("in_yaman", 4, 6),
    ("in_todi", 4, 6),
    ("me_hijaz", 3, 6),
    ("me_rast", 4, 6),
    ("me_bayati", 3, 6),
    ("af_nyamaropa", 4, 6),
    ("af_west_pent", 3, 1),
    ("we_dorian", 4, 6),
    ("we_lydian", 4, 6),
    ("we_phrygian", 4, 1),
    ("we_harmonic_minor", 4, 6),
    ("we_ionian", 4, 6),
    ("we_aeolian", 4, 6),
    ("we_mixolydian", 4, 6),
    ("we_locrian", 3, 1),
    ("we_whole_tone", 3, 5),
    ("we_octatonic", 4, 7),
    ("we_just_major", 4, 6),
    ("jp_minyo", 3, 2),
    ("jp_hirajoshi", 3, 4),
    ("jp_gagaku_ryo", 4, 6),
    ("jp_gagaku_ritsu", 4, 6),
    ("cn_gong", 3, 4),
    ("cn_shang", 3, 4),
    ("cn_jue", 3, 4),
    ("cn_zhi", 3, 4),
    ("cn_yu", 3, 4),
    ("kr_pyeongjo", 3, 4),
    ("kr_gyemyeonjo", 3, 2),
    ("th_7tet", 4, 6),
    ("bali_selisir", 3, 4),
    ("id_pelog_nem", 3, 4),
    ("id_pelog_barang", 2, 4),
    ("in_asavari", 4, 6),
    ("in_bhairavi", 4, 6),
    ("in_khamaj", 4, 6),
    ("in_marwa", 4, 6),
    ("in_purvi", 4, 6),
    ("carnatic_shankarabharanam", 4, 6),
    ("carnatic_kharaharapriya", 4, 6),
    ("carnatic_kiravani", 4, 6),
    ("carnatic_charukesi", 4, 6),
    ("carnatic_hamsadhwani", 3, 4),
    ("me_saba", 2, 6),
    ("me_nahawand", 4, 6),
    ("me_kurd", 3, 6),
    ("me_sikah", 2, 6),
    ("tr_rast", 4, 6),
    ("tr_ussak", 3, 6),
    ("tr_hicaz", 4, 6),
    ("ir_shur", 3, 6),
    ("ir_homayoun", 3, 6),
    ("ir_chahargah", 3, 6),
    ("et_tezeta_major", 3, 4),
    ("et_tezeta_minor", 3, 4),
    ("et_bati_major", 3, 4),
    ("et_bati_minor", 3, 4),
    ("et_ambassel", 3, 4),
    ("et_anchihoye", 3, 4),
    ("af_chopi_timbila", 4, 6),
];

/// 100 is one cent; an octave is 120000.
pub const OCTAVE: i32 = 120_000;

#[derive(Clone, Debug)]
pub struct Scale {
    pub steps: Vec<i32>,
    pub fifth: i32,
    pub leading: i32,
    /// The tonic above 1 Hz.
    pub tonic: i32,
    /// The whole key moved by this much (a middle part in a near key).
    pub shift: i32,
    /// The degree a part comes to rest on.
    pub home: i32,
    /// For each degree, the bits of those it clashes with.
    against: Vec<u16>,
    /// The places of six octaves of degrees, counted from three below.
    places: Vec<i32>,
}

/// A chord: its tones as bits of the scale, and the tone in the bass.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub tones: u16,
    pub bass: i32,
    pub cost: i32,
}

/// The smaller way round between two pitches, 0 to 600 cents.
fn fold(cents: i32) -> i32 {
    let c = cents.rem_euclid(OCTAVE);
    c.min(OCTAVE - c)
}

/// A minor second, a major seventh, a minor ninth or a tritone, with 40
/// cents to spare on either side.
pub fn clashes(cents: i32) -> bool {
    let c = fold(cents);
    (3000..14000).contains(&c) || c > 56000
}

fn is_fifth(cents: i32) -> bool {
    (44000..=56000).contains(&fold(cents))
}

impl Scale {
    pub fn new(tuning: &Tuning) -> Option<Self> {
        let steps = tuning.degrees_cents_x100.clone();
        if !(3..=12).contains(&steps.len()) || steps[0] != 0 {
            return None;
        }
        let near = (1..steps.len()).min_by_key(|&i| (steps[i] - 70000).abs())? as i32;
        let (fifth, leading) = RESTING
            .iter()
            .find(|row| row.0 == tuning.scale_id)
            .map_or((near, steps.len() as i32 - 1), |row| {
                (i32::from(row.1), i32::from(row.2))
            });
        let hz = f64::from(tuning.tonic_millihz) / 1000.0;
        let against = (steps.iter().enumerate())
            .map(|(i, &a)| {
                (steps.iter().enumerate())
                    .filter(|&(j, &b)| i != j && clashes(b - a))
                    .fold(0, |m, (j, _)| m | 1 << j)
            })
            .collect();
        let n = steps.len() as i32;
        let place = |d: i32| steps[d.rem_euclid(n) as usize] + OCTAVE * d.div_euclid(n);
        let places = (-3 * n..3 * n).map(place).collect();
        Some(Self {
            against,
            places,
            steps,
            fifth,
            leading,
            tonic: cents_of(hz),
            shift: 0,
            home: 0,
        })
    }
    pub fn size(&self) -> i32 {
        self.steps.len() as i32
    }
    pub fn pc(&self, degree: i32) -> i32 {
        degree.rem_euclid(self.size())
    }
    /// A degree's place above the tonic of the whole piece.
    pub fn at(&self, degree: i32) -> i32 {
        let n = self.size();
        if let Some(place) = self.places.get((degree + 3 * n) as usize) {
            return place + self.shift;
        }
        self.steps[degree.rem_euclid(n) as usize] + OCTAVE * degree.div_euclid(n) + self.shift
    }
    /// A degree's place above 1 Hz.
    pub fn height(&self, degree: i32) -> i32 {
        self.at(degree) + self.tonic
    }
    pub fn gap(&self, a: i32, b: i32) -> i32 {
        self.at(b) - self.at(a)
    }
    /// The degree nearest a height.
    pub fn near(&self, height: i32) -> i32 {
        let guess = (height - self.tonic - self.shift).div_euclid(OCTAVE) * self.size();
        (guess - 1..=guess + self.size() + 1)
            .min_by_key(|&d| (self.height(d) - height).abs())
            .unwrap_or(guess)
    }
    /// The nearest degree of this pitch class.
    pub fn place(&self, pc: i32, height: i32) -> i32 {
        let octave = (height - self.height(pc) + OCTAVE / 2).div_euclid(OCTAVE);
        pc + octave * self.size()
    }
    pub fn clash(&self, a: i32, b: i32) -> bool {
        self.against[self.pc(a) as usize] >> self.pc(b) & 1 == 1
    }
    /// Does a tone clash with any tone of the chord?
    pub fn rubs(&self, chord: &Chord, degree: i32) -> bool {
        self.against[self.pc(degree) as usize] & chord.tones != 0
    }
    /// Fifths that beat when they are held (pelog, slendro, equal sevenths).
    pub fn rough(&self) -> bool {
        self.steps
            .iter()
            .all(|&s| (fold(s) - 50000).abs() > 1200 || s == 0)
    }

    /// Every chord the scale holds without a clash. A scale with a semitone
    /// among five tones has two or three such triads, all with one tone in
    /// common; open fifths, and thirds after them, let that tone rest.
    pub fn chords(&self) -> Vec<Chord> {
        let n = self.size();
        let tones = |mask: u16| (0..n).filter(move |&d| mask >> d & 1 == 1);
        let clear = |mask: u16| {
            tones(mask).all(|a| tones(mask).all(|b| a >= b || !clashes(self.gap(a, b))))
        };
        let open =
            |mask: u16| tones(mask).any(|a| tones(mask).any(|b| a < b && is_fifth(self.gap(a, b))));
        let all = 1_u16..1 << n;
        let mut sets: Vec<u16> = all
            .clone()
            .filter(|&m| (3..=4).contains(&m.count_ones()) && clear(m) && open(m))
            .collect();
        if sets.iter().filter(|m| m.count_ones() == 3).count() <= 3 {
            let pairs = |open_only: bool| {
                let clear = &clear;
                let open = &open;
                let tones = &tones;
                all.clone().filter(move |&m| {
                    m.count_ones() == 2
                        && clear(m)
                        && (open(m) == open_only)
                        && tones(m)
                            .all(|a| tones(m).all(|b| a == b || fold(self.gap(a, b)) >= 25000))
                })
            };
            let fifths: Vec<u16> = pairs(true).collect();
            let thirds: Vec<u16> = pairs(false).collect();
            sets.extend(fifths);
            if sets.len() < 8 {
                sets.extend(thirds);
            }
        }
        let mut chords = Vec::new();
        for mask in sets {
            let mut cost = if mask.count_ones() == 4 { 1 } else { 0 };
            let list: Vec<i32> = tones(mask).collect();
            let mut third = false;
            for (i, &a) in list.iter().enumerate() {
                for &b in &list[i + 1..] {
                    let c = fold(self.gap(a, b));
                    cost += match c {
                        ..18000 => 7,
                        18000..25000 => 5,
                        53500.. => 5,
                        _ => 0,
                    };
                    third |= (25000..44000).contains(&c);
                }
            }
            if !third {
                cost += 5;
            }
            if list.len() == 2 {
                cost += 1;
            }
            for &bass in &list {
                let up = |lo: i32, hi: i32| {
                    list.iter()
                        .any(|&t| (lo..hi).contains(&self.gap(bass, t).rem_euclid(OCTAVE)))
                };
                let seat = if up(64000, 76000) {
                    0
                } else if up(44000, 56000) {
                    7
                } else {
                    3
                };
                chords.push(Chord {
                    tones: mask,
                    bass,
                    cost: cost + seat,
                });
            }
        }
        chords
    }
}

impl Chord {
    pub fn has(&self, pc: i32) -> bool {
        self.tones >> pc & 1 == 1
    }
    pub fn list(&self) -> impl Iterator<Item = i32> + use<> {
        let tones = self.tones;
        (0..16).filter(move |&d| tones >> d & 1 == 1)
    }
}

/// Hertz as cents above 1 Hz, rounded once so all later work is in integers.
pub fn cents_of(hz: f64) -> i32 {
    libm::round(libm::log2(hz) * f64::from(OCTAVE)) as i32
}
