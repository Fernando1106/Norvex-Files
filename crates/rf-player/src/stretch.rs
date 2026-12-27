//! Sound at another speed with its own pitch (a voice at 1.5× is quicker, not higher): WSOLA. The output is built from short
//! pieces of the input, each taken near where the speed says it should be and moved by up to [`SEARCH`] so that its wave goes on
//! from the piece before it; the two are blended over the seam.

/// The length of a piece and the farthest it is moved to fit, in seconds.
const PIECE: f64 = 0.020;
const SEARCH: f64 = 0.008;

pub struct Stretch {
    channels: usize,
    /// In frames.
    piece: usize,
    search: usize,
    speed: f64,
    /// Interleaved input not used up yet.
    input: Vec<f32>,
    /// Where the next piece should be taken from, in frames of `input`.
    at: f64,
    /// What followed the last piece in the input: the next one is blended over it.
    tail: Vec<f32>,
}

impl Stretch {
    pub fn new(rate: u32, channels: usize, speed: f64) -> Stretch {
        let frames = |s: f64| ((f64::from(rate) * s) as usize).max(1);
        Stretch { channels: channels.max(1), piece: frames(PIECE), search: frames(SEARCH), speed, input: Vec::new(), at: 0.0, tail: Vec::new() }
    }

    /// Takes `samples` (interleaved) and gives what can be played of them so far.
    pub fn push(&mut self, samples: &[f32]) -> Vec<f32> {
        self.input.extend_from_slice(samples);
        let (ch, n) = (self.channels, self.piece);
        let mut out = Vec::new();
        while (self.at as usize + self.search + 2 * n) * ch <= self.input.len() {
            let start = self.best_start();
            let from = &self.input[start * ch..(start + n) * ch];
            if self.tail.is_empty() {
                out.extend_from_slice(from);
            } else {
                for (i, (old, new)) in self.tail.chunks_exact(ch).zip(from.chunks_exact(ch)).enumerate() {
                    let k = (i as f32 + 0.5) / n as f32;
                    out.extend(old.iter().zip(new).map(|(o, w)| o * (1.0 - k) + w * k));
                }
            }
            self.tail = self.input[(start + n) * ch..(start + 2 * n) * ch].to_vec();
            self.at += n as f64 * self.speed;
            // what lies before the next search is done with
            let done = (self.at as usize).saturating_sub(self.search).min(self.input.len() / ch);
            self.input.drain(..done * ch);
            self.at -= done as f64;
        }
        out
    }

    /// The start near `at` whose wave is most like the tail (the largest normalised correlation, on every fourth frame of the
    /// first channel pair: enough to find the seam, and cheap).
    fn best_start(&self) -> usize {
        let at = self.at as usize;
        if self.tail.is_empty() {
            return at;
        }
        let ch = self.channels;
        let mono = |s: &[f32], f: usize| if ch > 1 { s[f * ch] + s[f * ch + 1] } else { s[f] };
        let mut best = (f32::MIN, at);
        for start in (at.saturating_sub(self.search)..=at + self.search).step_by(2) {
            let (mut dot, mut energy) = (0.0f32, 1e-9f32);
            for f in (0..self.piece).step_by(4) {
                let w = mono(&self.input, start + f);
                dot += mono(&self.tail, f) * w;
                energy += w * w;
            }
            let like = dot / energy.sqrt();
            if like > best.0 {
                best = (like, start);
            }
        }
        best.1
    }
}

#[cfg(test)]
mod tests {
    use super::Stretch;

    const RATE: u32 = 48000;

    fn tone(hz: f64, seconds: f64) -> Vec<f32> {
        (0..(seconds * f64::from(RATE)) as usize)
            .flat_map(|i| {
                let v = (i as f64 / f64::from(RATE) * hz * std::f64::consts::TAU).sin() as f32 * 0.5;
                [v, v]
            })
            .collect()
    }

    /// Fed in the player's own chunks.
    fn run(input: &[f32], speed: f64) -> Vec<f32> {
        let mut s = Stretch::new(RATE, 2, speed);
        input.chunks(2048).flat_map(|c| s.push(c)).collect()
    }

    fn hz(sound: &[f32]) -> f64 {
        let left: Vec<f32> = sound.iter().step_by(2).copied().collect();
        let ups = left.windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
        ups as f64 / (left.len() as f64 / f64::from(RATE))
    }

    #[test]
    fn the_length_follows_the_speed_and_the_pitch_stays() {
        let input = tone(440.0, 4.0);
        for speed in [0.5, 0.75, 1.25, 1.5, 2.0] {
            let out = run(&input, speed);
            let seconds = out.len() as f64 / 2.0 / f64::from(RATE);
            assert!((seconds - 4.0 / speed).abs() < 0.15, "{speed}: {seconds} s");
            assert!((hz(&out) - 440.0).abs() < 6.0, "{speed}: {} Hz", hz(&out));
        }
    }

    #[test]
    fn the_seams_do_not_click() {
        let input = tone(440.0, 2.0);
        let step = |s: &[f32]| s.iter().step_by(2).copied().collect::<Vec<_>>().windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
        let own = step(&input);
        for speed in [0.5, 1.5, 2.0] {
            let jump = step(&run(&input, speed));
            assert!(jump < own * 1.5, "{speed}: a jump of {jump}, the tone's own is {own}");
        }
    }

    #[test]
    fn silence_and_one_channel_work() {
        let mut s = Stretch::new(RATE, 1, 1.5);
        let out = s.push(&vec![0.0; 48000]);
        assert!(out.len() > 29000 && out.iter().all(|v| *v == 0.0), "{}", out.len());
    }
}
