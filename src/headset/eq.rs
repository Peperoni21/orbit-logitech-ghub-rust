//! Five peak filters, two sampling rates. Only target the active slot (0).
use crate::lang::tr;
use crate::Res;
pub const HZ: [u16; 5] = [80, 240, 750, 2200, 6600];
pub struct Bands {
    pub gains: [i8; 5],
    q: [u8; 5],
}
impl Bands {
    pub fn decode(bytes: &[u8]) -> Res<Self> {
        let error = tr("Неизвестный формат полос EQ", "Unknown EQ band format");
        if bytes.len() != 22 || bytes[1] != 5 {
            return Err(error.into());
        }
        let mut result = Bands {
            gains: [0; 5],
            q: [0; 5],
        };
        for (i, p) in bytes[2..].as_chunks::<4>().0.iter().enumerate() {
            if u16::from_be_bytes([p[0], p[1]]) != HZ[i]
                || p[3] == 0
                || !(-12..=12).contains(&(p[2] as i8))
            {
                return Err(error.into());
            }
            result.q[i] = p[3];
            result.gains[i] = p[2] as i8;
        }
        Ok(result)
    }
    pub fn encode(&self, gains: [i8; 5]) -> Res<Vec<u8>> {
        let mut buf = vec![0, 5];
        for (i, &g) in gains.iter().enumerate() {
            if !(-12..=12).contains(&g) {
                return Err(tr("EQ за пределами ±12 дБ", "EQ outside ±12 dB").into());
            }
            buf.extend(HZ[i].to_be_bytes());
            buf.extend([g as u8, self.q[i]]);
        }
        buf.extend([5, 90, 227, 0, 3, 14, 0, 2, 0, 0, 0]);
        for (kind, sr) in [(1, 48000.), (2, 16000.)] {
            buf.extend([kind, 0, 53, 0, 5, 0]);
            let filters: [[_; 5]; 5] = std::array::from_fn(|i| {
                let a = 10f64.powf(gains[i] as f64 / 40.);
                let (sin, cos) = (std::f64::consts::TAU * HZ[i] as f64 / sr).sin_cos();
                let alpha = sin / (2. * self.q[i] as f64);
                let factor = 1. + alpha / a;
                [
                    1. + alpha * a,
                    -2. * cos,
                    1. - alpha * a,
                    -2. * cos,
                    1. - alpha / a,
                ]
                .map(|n| n / factor)
            });
            let scale = filters.iter().fold(1_f64, |m, v| m.max(v[0].abs())) * 1.19;
            for filter in filters {
                for (i, v) in filter.into_iter().enumerate() {
                    pack(&mut buf, if i < 3 { v / scale } else { v }, 31 - (i % 2));
                }
            }
            pack(&mut buf, scale, 26);
        }
        Ok(buf)
    }
}
fn pack(out: &mut Vec<u8>, n: f64, bits: usize) {
    // Signed fixed-point, high 16-bit word first. Each word is little endian.
    let val = ((n * (1u64 << bits) as f64).round() as i32) & !255;
    out.extend(val.rotate_left(16).to_le_bytes())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn captured_descriptor() {
        let mut r = [
            128, 5, 0, 80, 6, 2, 0, 240, 4, 2, 2, 238, 1, 2, 8, 152, 6, 2, 25, 200, 8, 2,
        ];
        let b = Bands::decode(&r).unwrap();
        assert_eq!(b.gains, [6, 4, 1, 6, 8]);
        let mut bytes = b.encode(b.gains).unwrap();
        assert_eq!(bytes.len(), 253);
        r[0] = 0;
        assert_eq!(bytes[..22], r);
        assert_eq!(bytes[33], 1);
        assert_eq!(bytes[143], 2);
        assert!(b.encode([13; 5]).is_err());
        bytes[5] = 0;
        assert!(Bands::decode(&bytes[..22]).is_err())
    }
}
