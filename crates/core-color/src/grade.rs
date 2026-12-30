// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0


use serde::{Deserialize, Serialize};

pub type Ramp = [[u16; 256]; 3];

const MARGIN: f64 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Grade {
    pub brightness: i32,
    pub contrast: i32,
    pub gamma: i32,
    pub gamma_red: i32,
    pub gamma_green: i32,
    pub gamma_blue: i32,
    pub temperature: i32,
    pub tint: i32,
    pub shadows: i32,
    pub midtones: i32,
    pub highlights: i32,
    pub black_level: i32,
    pub vibrance: Option<i32>,
    pub hue: Option<i32>,
}

impl Default for Grade {
    fn default() -> Self {
        Self {
            brightness: 100,
            contrast: 100,
            gamma: 100,
            gamma_red: 100,
            gamma_green: 100,
            gamma_blue: 100,
            temperature: 0,
            tint: 0,
            shadows: 0,
            midtones: 0,
            highlights: 0,
            black_level: 0,
            vibrance: None,
            hue: None,
        }
    }
}

impl Grade {
    pub fn clamped(self) -> Self {
        let percent = |value: i32| value.clamp(50, 150);
        let gamma = |value: i32| value.clamp(50, 200);
        let side = |value: i32| value.clamp(-100, 100);
        Self {
            brightness: percent(self.brightness),
            contrast: percent(self.contrast),
            gamma: gamma(self.gamma),
            gamma_red: gamma(self.gamma_red),
            gamma_green: gamma(self.gamma_green),
            gamma_blue: gamma(self.gamma_blue),
            temperature: side(self.temperature),
            tint: side(self.tint),
            shadows: side(self.shadows),
            midtones: side(self.midtones),
            highlights: side(self.highlights),
            black_level: side(self.black_level),
            vibrance: self.vibrance.map(|value| value.clamp(0, 100)),
            hue: self.hue.map(|value| value.clamp(-180, 180)),
        }
    }

    fn gains(&self) -> [f64; 3] {
        let warm = f64::from(self.temperature.max(0)) / 100.0;
        let cool = f64::from((-self.temperature).max(0)) / 100.0;
        let magenta = f64::from(self.tint.max(0)) / 100.0;
        let green = f64::from((-self.tint).max(0)) / 100.0;
        [
            (1.0 - 0.25 * cool) * (1.0 - 0.15 * green),
            (1.0 - 0.08 * warm) * (1.0 - 0.06 * cool) * (1.0 - 0.2 * magenta),
            (1.0 - 0.3 * warm) * (1.0 - 0.15 * green),
        ]
    }
}

fn curve(grade: &Grade, gamma: i32, gain: f64, x: f64) -> f64 {
    let unit = |value: f64| value.clamp(0.0, 1.0);
    let gamma = (f64::from(grade.gamma) / 100.0 * f64::from(gamma) / 100.0).clamp(0.25, 4.0);
    let mut v = x.powf(1.0 / gamma);
    let shadows = f64::from(grade.shadows) / 100.0 * 0.2;
    v = unit(v + shadows * (1.0 - v) * (1.0 - v));
    let midtones = f64::from(grade.midtones) / 100.0 * 0.15;
    v = unit(v + midtones * 4.0 * v * (1.0 - v));
    let highlights = f64::from(grade.highlights) / 100.0 * 0.2;
    v = unit(v + highlights * v * v);
    v = 0.5 + (v - 0.5) * f64::from(grade.contrast) / 100.0;
    v = unit(v + f64::from(grade.brightness - 100) / 200.0);
    let black = f64::from(grade.black_level) / 100.0 * 0.15;
    v = if black >= 0.0 {
        black + v * (1.0 - black)
    } else {
        unit((v + black) / (1.0 + black))
    };
    (v * gain).clamp((x - MARGIN).max(0.0), (x + MARGIN).min(1.0))
}

pub fn ramp(grade: &Grade) -> Ramp {
    let grade = grade.clamped();
    let gamma = [grade.gamma_red, grade.gamma_green, grade.gamma_blue];
    let gains = grade.gains();
    std::array::from_fn(|channel| {
        std::array::from_fn(|level| {
            let x = level as f64 / 255.0;
            (curve(&grade, gamma[channel], gains[channel], x) * 65535.0).round() as u16
        })
    })
}

pub fn compose(original: &Ramp, over: &Ramp) -> Ramp {
    std::array::from_fn(|channel| {
        std::array::from_fn(|level| {
            let at = f64::from(over[channel][level]) / 257.0;
            let low = (at.floor() as usize).min(255);
            let high = (low + 1).min(255);
            let part = at - low as f64;
            let (from, to) = (
                f64::from(original[channel][low]),
                f64::from(original[channel][high]),
            );
            (from + (to - from) * part).round() as u16
        })
    })
}

#[cfg(test)]
pub(crate) fn identity() -> Ramp {
    std::array::from_fn(|_| std::array::from_fn(|level| level as u16 * 257))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn any_grades() -> Vec<Grade> {
        let mut seed = 7_u64;
        let mut next = move |low: i32, high: i32| {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            match (seed >> 60) % 4 {
                0 => low,
                1 => high,
                _ => low + ((seed >> 33) % (high - low + 1) as u64) as i32,
            }
        };
        (0..2000)
            .map(|_| Grade {
                brightness: next(50, 150),
                contrast: next(50, 150),
                gamma: next(50, 200),
                gamma_red: next(50, 200),
                gamma_green: next(50, 200),
                gamma_blue: next(50, 200),
                temperature: next(-100, 100),
                tint: next(-100, 100),
                shadows: next(-100, 100),
                midtones: next(-100, 100),
                highlights: next(-100, 100),
                black_level: next(-100, 100),
                vibrance: None,
                hue: None,
            })
            .collect()
    }

    #[test]
    fn neutral_is_the_straight_line() {
        assert_eq!(ramp(&Grade::default()), identity());
    }

    #[test]
    fn neutral_leaves_the_original_as_it_was() {
        let mut calibrated = identity();
        for (level, value) in calibrated[2].iter_mut().enumerate() {
            *value = (level as f64 / 255.0).powf(1.1).mul_add(60_000.0, 0.0) as u16;
        }
        assert_eq!(compose(&calibrated, &ramp(&Grade::default())), calibrated);
        assert_eq!(compose(&identity(), &identity()), identity());
    }

    #[test]
    fn no_grade_turns_the_order_of_levels_round_or_hides_the_picture() {
        for grade in any_grades() {
            for channel in ramp(&grade) {
                assert!(channel.windows(2).all(|two| two[0] <= two[1]), "{grade:?}");
                assert!(channel[255] >= 45_870, "white too dark: {grade:?}");
                assert!(channel[0] <= 19_661, "black too bright: {grade:?}");
            }
        }
    }

    #[test]
    fn numbers_out_of_range_are_brought_back() {
        let wild = Grade {
            brightness: -5000,
            gamma: 0,
            vibrance: Some(900),
            hue: Some(-900),
            ..Grade::default()
        };
        let grade = wild.clamped();
        assert_eq!((grade.brightness, grade.gamma), (50, 50));
        assert_eq!((grade.vibrance, grade.hue), (Some(100), Some(-180)));
    }

    #[test]
    fn each_slider_goes_the_way_its_name_says() {
        let at = |grade: Grade, channel: usize, level: usize| ramp(&grade)[channel][level];
        let base = Grade::default();
        let middle = at(base, 0, 128);
        for brighter in [
            Grade {
                brightness: 120,
                ..base
            },
            Grade { gamma: 130, ..base },
            Grade {
                gamma_red: 130,
                ..base
            },
            Grade {
                midtones: 50,
                ..base
            },
            Grade {
                shadows: 50,
                ..base
            },
            Grade {
                highlights: 50,
                ..base
            },
            Grade {
                black_level: 50,
                ..base
            },
        ] {
            assert!(at(brighter, 0, 128) > middle, "{brighter:?}");
        }
        assert!(
            at(
                Grade {
                    contrast: 120,
                    ..base
                },
                0,
                64
            ) < at(base, 0, 64)
        );
        let warm = Grade {
            temperature: 60,
            ..base
        };
        assert!(at(warm, 2, 255) < at(warm, 1, 255) && at(warm, 1, 255) < at(warm, 0, 255));
        let cool = Grade {
            temperature: -60,
            ..base
        };
        assert!(at(cool, 0, 255) < at(cool, 2, 255));
        let green = Grade { tint: -60, ..base };
        assert!(at(green, 0, 255) < at(green, 1, 255));
    }

    #[test]
    fn matches_the_preview_of_the_page() {
        #[derive(Deserialize)]
        struct Case {
            grade: Grade,
            out: [[u16; 5]; 3],
        }
        let text = include_str!("../../../frontend/src/components/displaycolor/grade-cases.json");
        let cases: Vec<Case> = serde_json::from_str(text).unwrap();
        for case in cases {
            let made = ramp(&case.grade);
            for channel in 0..3 {
                let got = [0, 32, 128, 224, 255].map(|level| made[channel][level]);
                for (got, expected) in got.iter().zip(case.out[channel]) {
                    assert!(
                        got.abs_diff(expected) <= 1,
                        "{:?}: {got} {expected}",
                        case.grade
                    );
                }
            }
        }
    }

    #[test]
    #[ignore = "writes a file of the frontend; run after changing the maths"]
    fn write_the_cases_for_the_page() {
        let base = Grade::default();
        let grades = [
            base,
            Grade {
                brightness: 120,
                contrast: 90,
                gamma: 130,
                ..base
            },
            Grade {
                temperature: 100,
                tint: -40,
                ..base
            },
            Grade {
                temperature: -70,
                tint: 60,
                black_level: -60,
                ..base
            },
            Grade {
                shadows: 80,
                midtones: -50,
                highlights: 40,
                ..base
            },
            Grade {
                gamma_red: 50,
                gamma_green: 200,
                gamma_blue: 90,
                black_level: 100,
                ..base
            },
        ];
        let lines: Vec<String> = grades
            .iter()
            .map(|grade| {
                let out = ramp(grade).map(|c| [0, 32, 128, 224, 255].map(|level| c[level]));
                format!(
                    "  {{ \"grade\": {}, \"out\": {} }}",
                    serde_json::to_string(grade).unwrap(),
                    serde_json::to_string(&out).unwrap()
                )
            })
            .collect();
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../frontend/src/components/displaycolor/grade-cases.json"
        );
        std::fs::write(path, format!("[\n{}\n]\n", lines.join(",\n"))).unwrap();
    }
}
