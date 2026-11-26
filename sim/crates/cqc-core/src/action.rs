//! The single action interface shared by brains, the scripted baseline bot, test controllers
//! and the human controller (ACT-04), plus interpretation of raw network outputs (ACT-01..03).

use crate::params::Params;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Action {
    /// [-1, 1]: positive forward (fraction of walk/sprint speed), negative backpedal.
    pub forward: f32,
    /// [-1, 1]: negative strafe left, positive strafe right.
    pub strafe: f32,
    /// [-1, 1]: fraction of the max turn rate; negative is counterclockwise.
    pub turn: f32,
    pub sprint: bool,
    pub shoot: bool,
    pub reload: bool,
    /// 0 = none, 1..=3 = voice command.
    pub command: u8,
}

impl Action {
    pub const IDLE: Action = Action {
        forward: 0.0,
        strafe: 0.0,
        turn: 0.0,
        sprint: false,
        shoot: false,
        reload: false,
        command: 0,
    };

    /// Interpret the 9 base network outputs (already passed through tanh), SPEC Table 21 / 10.1.
    pub fn from_outputs(o: &[f32], p: &Params) -> Action {
        let dz = |x: f32, z: f32| if x.abs() < z { 0.0 } else { x.clamp(-1.0, 1.0) };
        let forward = dz(o[0], p.move_dead_zone);
        let strafe = dz(o[1], p.strafe_dead_zone);
        let turn = o[2].clamp(-1.0, 1.0);
        let sprint = o[3] > p.sprint_threshold && o[0] > p.sprint_min_forward;
        let shoot = o[4] > p.shoot_threshold;
        let reload = o[5] > p.reload_threshold;
        // Largest of the three command outputs; ties go to the lowest command number.
        let mut k = 0;
        let mut m = o[6];
        for i in 1..3 {
            if o[6 + i] > m {
                m = o[6 + i];
                k = i;
            }
        }
        let command = if m > p.comm_threshold {
            (k + 1) as u8
        } else {
            0
        };
        Action {
            forward,
            strafe,
            turn,
            sprint,
            shoot,
            reload,
            command,
        }
    }

    /// Encode an action as raw outputs (for the replay debug channel of scripted controllers).
    pub fn to_outputs(&self, out: &mut [f32]) {
        let b = |v: bool| if v { 1.0 } else { -1.0 };
        out[0] = self.forward;
        out[1] = self.strafe;
        out[2] = self.turn;
        out[3] = b(self.sprint);
        out[4] = b(self.shoot);
        out[5] = b(self.reload);
        for i in 0..3 {
            out[6 + i] = b(self.command == (i + 1) as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn p() -> Params {
        Params::new(&Config::default())
    }

    #[test]
    fn dead_zones_and_thresholds() {
        let p = p();
        let a = Action::from_outputs(&[0.05, -0.09, 0.5, 1.0, 0.1, -0.1, 0.0, 0.0, 0.0], &p);
        assert_eq!(a.forward, 0.0);
        assert_eq!(a.strafe, 0.0);
        assert_eq!(a.turn, 0.5);
        assert!(!a.sprint, "sprint needs move_forward > 0.1");
        assert!(a.shoot);
        assert!(!a.reload);
        assert_eq!(a.command, 0);
        let a = Action::from_outputs(&[0.5, 0.3, 0.0, 0.2, -0.1, 0.4, 0.6, 0.9, 0.7], &p);
        assert_eq!(a.forward, 0.5);
        assert!(a.sprint);
        assert!(!a.shoot);
        assert!(a.reload);
        assert_eq!(a.command, 2);
    }

    #[test]
    fn command_threshold() {
        let p = p();
        let a = Action::from_outputs(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.49, 0.5, 0.2], &p);
        assert_eq!(a.command, 0, "must exceed the threshold");
        let a = Action::from_outputs(&[0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.51, 0.2, 0.2], &p);
        assert_eq!(a.command, 1);
    }

    #[test]
    fn outputs_round_trip() {
        let p = p();
        let a = Action {
            forward: 0.7,
            strafe: -0.4,
            turn: 0.2,
            sprint: true,
            shoot: false,
            reload: true,
            command: 3,
        };
        let mut o = [0.0; 9];
        a.to_outputs(&mut o);
        assert_eq!(Action::from_outputs(&o, &p), a);
    }
}
