use super::{SlgResultSoa, SlgVictoryWrite};

const OTHER_ROW: usize = 6;

pub(super) fn score_row(code: u16) -> Option<usize> {
    if code & 0xf000 != 0x1000 {
        return None;
    }
    let row = usize::from(code & 0xf);
    Some(if code & 0xf00 != 0 || row > 5 || code & 0xf0 > 0x40 {
        OTHER_ROW
    } else {
        row
    })
}

pub(super) fn score_row_for_un(un_type: &str) -> Option<usize> {
    let name = un_type.trim();
    let digits = name.strip_prefix("UN").or_else(|| name.strip_prefix("un"))?;
    if digits.len() != 4 {
        return None;
    }
    score_row(u16::from_str_radix(digits, 16).ok()?)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct UnitScoreCounters {
    pub kills: u32,
    pub damage_dealt: u32,
    pub damage_taken: u32,
    pub kill_bonus: u32,
}

#[derive(Clone, Copy)]
pub(super) struct DamageGate {
    pub ctx_8852: u32,
    pub unit_1440: u32,
    pub unit_1180: u32,
}

impl DamageGate {
    pub const OPEN: Self = Self {
        ctx_8852: 0,
        unit_1440: 0x20,
        unit_1180: 0,
    };
}

pub(super) enum DamageSide {
    Dealt,
    Taken,
}

impl UnitScoreCounters {
    pub fn record_damage(&mut self, side: DamageSide, damage: i64, hp_before: i64, gate: DamageGate) {
        if gate.ctx_8852 != 0 || gate.unit_1440 & 0x20 == 0 || gate.unit_1180 != 0 {
            return;
        }
        let actual = damage.min(hp_before).max(0) as u32;
        let counter = match side {
            DamageSide::Dealt => &mut self.damage_dealt,
            DamageSide::Taken => &mut self.damage_taken,
        };
        *counter = counter.wrapping_add(actual);
    }

    pub fn record_kill(&mut self, victim_bonus: i32) {
        self.kills = self.kills.wrapping_add(1);
        self.kill_bonus = self.kill_bonus.wrapping_add(victim_bonus as u32);
    }

    fn evaluation(&self, ctx_13300: Option<f32>) -> Option<u32> {
        let net = f64::from(self.damage_dealt) - f64::from(self.damage_taken as i32);
        ctx_13300.map(|coeff| (net * f64::from(coeff)).max(0.0) as i64 as u32)
    }
}

pub(super) fn count_creation(soa: &mut SlgResultSoa, un_type: &str) {
    let row = score_row_for_un(un_type).unwrap_or(OTHER_ROW);
    soa.arr_a[row] = soa.arr_a[row].wrapping_add(1);
}

pub(super) fn accumulate(
    soa: &mut SlgResultSoa,
    un_type: &str,
    counters: &UnitScoreCounters,
    ctx_13300: Option<f32>,
) {
    let Some(row) = score_row_for_un(un_type) else {
        return;
    };
    let evaluation = counters.evaluation(ctx_13300).unwrap_or(0);
    let extra = counters
        .kill_bonus
        .wrapping_add(1000u32.wrapping_mul(counters.kills));
    soa.arr_c[row] = soa.arr_c[row].wrapping_add(counters.kills);
    soa.arr_d[row] = soa.arr_d[row].wrapping_add(evaluation);
    soa.arr_e[row] = soa.arr_e[row].wrapping_add(extra);
    soa.arr_f[row] = soa.arr_f[row].wrapping_add(evaluation).wrapping_add(extra);
}

pub(super) fn victory_write(soa: SlgResultSoa) -> SlgVictoryWrite {
    let a_i = std::array::from_fn(|record| soa.arr_f[record + 1]);
    let b_i = std::array::from_fn(|record| soa.arr_c[record + 1]);
    SlgVictoryWrite {
        soa,
        a_i,
        b_i,
        score_total: a_i.into_iter().fold(0, u32::wrapping_add),
        kill_total: b_i.into_iter().fold(0, u32::wrapping_add),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_distinguish_other_from_excluded_types() {
        for (code, expected) in [
            (0x1000, Some(0)),
            (0x1045, Some(5)),
            (0x1006, Some(6)),
            (0x1051, Some(6)),
            (0x1101, Some(6)),
            (0x1530, Some(6)),
            (0x2107, None),
            (0x0000, None),
        ] {
            assert_eq!(score_row(code), expected);
            assert_eq!(score_row_for_un(&format!("UN{code:04X}")), expected);
        }
        assert_eq!(score_row_for_un(" un1023 "), Some(3));
        for invalid in ["??", "UN10zz", "UN11001", "1001"] {
            assert_eq!(score_row_for_un(invalid), None);
        }
    }

    #[test]
    fn damage_clamps_to_hp_and_gates_each_side_independently() {
        let mut counters = UnitScoreCounters::default();
        let open = DamageGate::OPEN;
        counters.record_damage(DamageSide::Dealt, 100, 30, open);
        counters.record_damage(DamageSide::Taken, 7, 30, DamageGate { unit_1440: 0x21, ..open });
        counters.record_damage(DamageSide::Taken, 100, 0, open);
        counters.record_damage(DamageSide::Dealt, -5, 10, open);
        for gate in [
            DamageGate { ctx_8852: 1, ..open },
            DamageGate { unit_1440: 0x10, ..open },
            DamageGate { unit_1180: 1, ..open },
        ] {
            counters.record_damage(DamageSide::Taken, 10, 30, gate);
            counters.record_damage(DamageSide::Dealt, 10, 30, gate);
        }
        assert_eq!((counters.damage_dealt, counters.damage_taken), (30, 7));
    }

    #[test]
    fn per_unit_evaluation_and_extra_use_deltas_even_on_the_same_row() {
        let mut soa = SlgResultSoa::default();
        let mut first = UnitScoreCounters {
            damage_dealt: 18,
            damage_taken: 3,
            ..Default::default()
        };
        first.record_kill(300);
        first.record_kill(500);
        let mut second = UnitScoreCounters {
            damage_taken: 40,
            ..Default::default()
        };
        second.record_kill(0);
        accumulate(&mut soa, "UN1001", &first, Some(0.5));
        accumulate(&mut soa, "UN1041", &second, Some(0.5));
        assert_eq!(
            (soa.arr_c[1], soa.arr_d[1], soa.arr_e[1], soa.arr_f[1]),
            (3, 7, 3800, 3807)
        );
        assert_eq!(first.evaluation(None), None);
        accumulate(&mut soa, "UN1530", &first, None);
        assert_eq!(
            (soa.arr_c[6], soa.arr_d[6], soa.arr_e[6], soa.arr_f[6]),
            (2, 0, 2800, 2800)
        );
    }

    #[test]
    fn creations_include_non_scoring_units_and_records_only_use_rows_one_to_five() {
        let mut soa = SlgResultSoa::default();
        let counters = UnitScoreCounters {
            kills: 1,
            ..Default::default()
        };
        for name in ["UN1000", "UN1001", "UN1005", "UN1530", "UN2101"] {
            count_creation(&mut soa, name);
            accumulate(&mut soa, name, &counters, Some(0.5));
        }
        let write = victory_write(soa);
        assert_eq!(write.soa.arr_a, [1, 1, 0, 0, 0, 1, 2, 0]);
        assert_eq!(write.soa.arr_b, [0; 8]);
        assert_eq!(write.soa.arr_c, [1, 1, 0, 0, 0, 1, 1, 0]);
        assert_eq!(write.a_i, [1000, 0, 0, 0, 1000]);
        assert_eq!(write.b_i, [1, 0, 0, 0, 1]);
        assert_eq!((write.score_total, write.kill_total), (2000, 2));
    }
}
