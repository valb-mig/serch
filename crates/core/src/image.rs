const DEPTH: usize = 4;
const SAMPLES: usize = 48;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

impl Color {
    pub fn dark(self) -> bool {
        self.light() < 0.3
    }

    fn light(self) -> f32 {
        let part = |value: u8, weight: f32| (f32::from(value) / 255.0).powf(2.2) * weight;
        part(self.red, 0.2126) + part(self.green, 0.7152) + part(self.blue, 0.0722)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shade {
    Pale,
    Deep,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub pixels: Vec<u8>,
    pub width: usize,
    pub height: usize,
}

impl Image {
    pub fn shrink(&self, limit: usize) -> Self {
        let by = self.width.div_ceil(limit.max(1)).max(1);
        let (width, height) = (self.width / by, self.height / by);
        let mut pixels = Vec::with_capacity(width * height * DEPTH);
        for y in 0..height {
            for x in 0..width {
                let mut sum = [0usize; DEPTH];
                for row in y * by..(y + 1) * by {
                    let start = (row * self.width + x * by) * DEPTH;
                    for pixel in self.pixels[start..start + by * DEPTH]
                        .as_chunks::<DEPTH>()
                        .0
                    {
                        for (total, value) in sum.iter_mut().zip(pixel) {
                            *total += usize::from(*value);
                        }
                    }
                }
                pixels.extend(sum.map(|total| u8::try_from(total / (by * by)).unwrap_or(u8::MAX)));
            }
        }
        Self {
            pixels,
            width,
            height,
        }
    }

    pub fn shade(&self) -> Option<Shade> {
        let colors = solid(&self.pixels, 1);
        let all = |wanted: fn(f32) -> bool| colors.iter().all(|color| wanted(color.light()));
        match colors.is_empty() {
            true => None,
            false if all(|light| light > 0.7) => Some(Shade::Pale),
            false if all(|light| light < 0.05) => Some(Shade::Deep),
            false => None,
        }
    }

    pub fn top(&self) -> Option<Color> {
        let row = self.pixels.get(..self.width * DEPTH)?;
        let step = (self.width / SAMPLES).max(1);
        let colors = solid(row, step);
        let votes = |color: &Color| colors.iter().filter(|other| *other == color).count();
        colors.iter().max_by_key(|color| votes(color)).copied()
    }
}

fn solid(pixels: &[u8], step: usize) -> Vec<Color> {
    pixels
        .as_chunks::<DEPTH>()
        .0
        .iter()
        .step_by(step)
        .filter(|pixel| pixel[3] == u8::MAX)
        .map(|pixel| Color {
            red: pixel[2],
            green: pixel[1],
            blue: pixel[0],
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Color, Image, Shade};

    const BLACK: [u8; 4] = [0, 0, 0, 255];
    const WHITE: [u8; 4] = [255, 255, 255, 255];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    fn image(width: usize, pixels: &[[u8; 4]]) -> Image {
        Image {
            pixels: pixels.concat(),
            width,
            height: pixels.len() / width,
        }
    }

    #[test]
    fn averaged() {
        let small = image(2, &[BLACK, WHITE, WHITE, BLACK]).shrink(1);
        assert_eq!((small.width, small.height), (1, 1));
        assert_eq!(small.pixels, [127, 127, 127, 255]);
    }

    #[test]
    fn untouched() {
        let small = image(2, &[BLACK, WHITE]);
        assert_eq!(small.shrink(760), small);
    }

    #[test]
    fn uneven() {
        let small = image(3, &[WHITE; 9]).shrink(2);
        assert_eq!((small.width, small.height), (1, 1));
    }

    #[test]
    fn most_common_on_top() {
        let top = image(3, &[WHITE, BLACK, BLACK, WHITE, WHITE, WHITE]).top();
        assert_eq!(top.map(Color::dark), Some(true));
        assert_eq!(image(1, &[CLEAR]).top(), None);
    }

    #[test]
    fn shades() {
        assert_eq!(image(2, &[WHITE, CLEAR]).shade(), Some(Shade::Pale));
        assert_eq!(image(2, &[BLACK, CLEAR]).shade(), Some(Shade::Deep));
        assert_eq!(image(2, &[BLACK, WHITE]).shade(), None);
        assert_eq!(image(1, &[CLEAR]).shade(), None);
    }

    #[test]
    fn tones() {
        let color = |red, green, blue| Color { red, green, blue };
        assert!(color(1, 4, 9).dark());
        assert!(color(0x24, 0x50, 0xC4).dark());
        assert!(!color(0xF2, 0xF2, 0xF0).dark());
        assert!(!color(255, 220, 0).dark());
    }
}
