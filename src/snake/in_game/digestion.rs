use super::{food::Food, Snake};

/// The swallowed food moves along the actual curved body from head to tail.
/// Distance is measured backwards along the snake's arc, not in world XYZ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DigestingFruit {
    pub distance_from_head: f32,
    pub growth: f32,
    pub radius: f32,
}

const DIGESTION_SPEED: f32 = 1.65;
const BULGE_HALF_LENGTH: f32 = 0.20;

impl Snake {
    pub(super) fn length(&self) -> f32 {
        self.elements.iter().map(|e| e.length).sum()
    }

    pub(super) fn swallow(&mut self, fruit: Food) {
        self.digesting.push(DigestingFruit {
            distance_from_head: 0.0,
            growth: fruit.growth,
            radius: fruit.radius,
        });
    }

    pub(super) fn advance_digestion(&mut self, dt: f32) {
        let length = self.length();
        let mut growth = 0.0;
        let mut digested = 0;
        // The soft peristaltic bulge travels at a fixed speed relative
        // to the body, even while the player turns or boosts.
        self.digesting.retain_mut(|fruit| {
            fruit.distance_from_head += DIGESTION_SPEED * dt;
            if fruit.distance_from_head >= length {
                growth += fruit.growth;
                digested += 1;
                false
            } else {
                true
            }
        });
        self.change_length += growth;
        self.width = (self.width + 0.00025 * digested as f32).min(0.15);
    }
}

/// Rounded local bulges fade into the head and tail caps and remain
/// independent if several fruits are being digested at once.
pub(super) fn body_radius(base: f32, from_head: f32, length: f32, fruit: &[DigestingFruit]) -> f32 {
    let edge = (from_head.min(length - from_head) / (BULGE_HALF_LENGTH * 0.65)).clamp(0.0, 1.0);
    let envelope = edge * edge * (3.0 - 2.0 * edge);
    let swelling: f32 = fruit
        .iter()
        .map(|f| {
            let t = ((from_head - f.distance_from_head).abs() / BULGE_HALF_LENGTH).clamp(0.0, 1.0);
            let bump = (1.0 - t * t).powi(2);
            bump * (f.radius / 0.09).clamp(0.65, 1.30) * 0.8
        })
        .sum();
    base * (1.0 + envelope * swelling.min(1.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bulge_is_local_and_moves_toward_tail() {
        let mut fruit = DigestingFruit {
            distance_from_head: 0.3,
            growth: 0.65,
            radius: 0.09,
        };
        let r = 0.05;
        assert!(body_radius(r, 0.3, 1.0, &[fruit]) > r * 1.5);
        assert_eq!(body_radius(r, 0.8, 1.0, &[fruit]), r);
        assert_eq!(body_radius(r, 0.0, 1.0, &[fruit]), r);
        fruit.distance_from_head = 0.7;
        assert_eq!(body_radius(r, 0.3, 1.0, &[fruit]), r);
        assert!(body_radius(r, 0.7, 1.0, &[fruit]) > r * 1.5);
        assert_eq!(body_radius(r, 1.0, 1.0, &[fruit]), r);
    }
}
