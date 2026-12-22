//! Decides when a low battery is worth a popup: once per charge, never while charging.

use super::model::{Connection, HeadsetModel, HeadsetState};
use crate::model::BatteryAlert;

/// How far above the alert level (percentage points) counts as recharged, so a wavering reading can't alert twice.
/// Headphones that report in bigger steps count as recharged one step up.
const RECHARGED_MARGIN: u32 = 5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LowBattery {
    pub model: HeadsetModel,
    pub percent: u8,
}

/// Remembers which headsets have had their alert since they were last charged, and at which battery level.
#[derive(Default)]
pub struct AlertRule {
    alerted: Vec<(HeadsetModel, u32)>,
}

impl AlertRule {
    /// Forgets earlier alerts, for when the alert is turned off.
    pub fn reset(&mut self) {
        self.alerted.clear();
    }

    /// Call with every new headset state. Returns an alert when one is due.
    pub fn update(&mut self, state: &HeadsetState, settings: &BatteryAlert) -> Option<LowBattery> {
        if !settings.enabled {
            return None;
        }
        let (Connection::Connected, Some(model), Some(battery)) =
            (&state.connection, state.model, state.battery.as_ref())
        else {
            return None;
        };
        let (level, max) = (u32::from(battery.level), u32::from(battery.max).max(1));
        // Rounded up to a step the headphones can report: 15% on a five-step battery means its lowest step.
        let mark = (u32::from(settings.level()) * max).div_ceil(100);
        let charging = battery.charging == Some(true);
        if charging || level > mark {
            let recharged = charging || level > mark + RECHARGED_MARGIN * max / 100;
            // A level that's been lowered since is a new one to reach.
            self.alerted.retain(|&(m, at)| m != model || (!recharged && at <= mark));
            return None;
        }
        if self.alerted.iter().any(|&(m, _)| m == model) {
            return None;
        }
        self.alerted.push((model, mark));
        Some(LowBattery { model, percent: (level * 100 / max) as u8 })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::headset::model::Battery;

    fn at(percent: u8) -> BatteryAlert {
        BatteryAlert { enabled: true, percent, chime: false }
    }

    fn state(model: HeadsetModel, level: u8, max: u8, charging: Option<bool>) -> HeadsetState {
        let mut s = HeadsetState::with_connection(Connection::Connected);
        s.model = Some(model);
        s.battery = Some(Battery { level, max, charging });
        s
    }

    fn xm6(level: u8) -> HeadsetState {
        state(HeadsetModel::Wh1000xm6, level, 100, Some(false))
    }

    /// Which of these readings, in order, raise an alert.
    fn alerts(settings: &BatteryAlert, states: &[HeadsetState]) -> Vec<Option<u8>> {
        let mut rule = AlertRule::default();
        states.iter().map(|s| rule.update(s, settings).map(|a| a.percent)).collect()
    }

    #[test]
    fn alerts_once_on_reaching_the_level() {
        assert_eq!(alerts(&at(20), &[xm6(21), xm6(20), xm6(20), xm6(19), xm6(5)]), [None, Some(20), None, None, None]);
    }

    #[test]
    fn alerts_when_already_low_on_connecting() {
        let connecting = HeadsetState::with_connection(Connection::Connecting);
        assert_eq!(alerts(&at(20), &[connecting.clone(), xm6(12), connecting, xm6(12)]), [None, Some(12), None, None]);
    }

    #[test]
    fn alerts_again_only_after_a_recharge() {
        assert_eq!(
            alerts(&at(20), &[xm6(20), xm6(25), xm6(20)]),
            [Some(20), None, None],
            "a small wobble isn't a recharge"
        );
        assert_eq!(alerts(&at(20), &[xm6(20), xm6(26), xm6(20)]), [Some(20), None, Some(20)]);
        let charging = state(HeadsetModel::Wh1000xm6, 10, 100, Some(true));
        assert_eq!(alerts(&at(20), &[charging.clone(), xm6(10), charging, xm6(11)]), [None, Some(10), None, Some(11)]);
    }

    #[test]
    fn five_step_batteries_round_the_level_up() {
        let space_one = |level| state(HeadsetModel::SpaceOne, level, 5, None);
        assert_eq!(alerts(&at(15), &[space_one(2), space_one(1), space_one(1)]), [None, Some(20), None]);
        assert_eq!(
            alerts(&at(25), &[space_one(3), space_one(2), space_one(1), space_one(5), space_one(2)]),
            [None, Some(40), None, None, Some(40)]
        );
    }

    #[test]
    fn each_headset_has_its_own_alert() {
        let space_one = state(HeadsetModel::SpaceOne, 1, 5, None);
        assert_eq!(
            alerts(&at(20), &[xm6(20), space_one.clone(), xm6(20), space_one]),
            [Some(20), Some(20), None, None]
        );
    }

    #[test]
    fn off_stays_quiet_and_a_reset_starts_fresh() {
        let mut rule = AlertRule::default();
        assert!(rule.update(&xm6(10), &BatteryAlert { enabled: false, ..at(20) }).is_none());
        assert!(rule.update(&xm6(10), &at(20)).is_some());
        rule.reset();
        assert!(rule.update(&xm6(10), &at(20)).is_some());
    }

    #[test]
    fn a_lowered_level_alerts_when_it_is_reached() {
        let mut rule = AlertRule::default();
        assert!(rule.update(&xm6(25), &at(25)).is_some());
        assert!(rule.update(&xm6(24), &at(20)).is_none());
        assert!(rule.update(&xm6(20), &at(20)).is_some());
        assert!(rule.update(&xm6(9), &at(10)).is_none(), "already told, and lower still");
        assert!(rule.update(&xm6(8), &at(50)).is_none(), "raising it isn't news either");
    }

    #[test]
    fn unknown_battery_is_ignored() {
        let mut s = xm6(10);
        s.battery = None;
        assert_eq!(alerts(&at(20), &[s]), [None]);
    }
}
