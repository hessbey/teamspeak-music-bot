//! Source frame rate and output limits. Keep fractional rates all the way to
//! FFmpeg so NTSC content does not accumulate an audio/video timing error.
use super::VideoConfig;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Fps(u32, u32);

impl Default for Fps {
	fn default() -> Self {
		Self(30, 1)
	}
}

impl fmt::Display for Fps {
	fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
		write!(f, "{}/{}", self.0, self.1)
	}
}

impl Fps {
	pub fn parse(value: &str) -> Option<Self> {
		let fps = if let Some((n, d)) = value.split_once('/') {
			let ratio = Self(n.parse().ok()?, d.parse().ok()?);
			if ratio.1 == 0 {
				return None;
			}
			if ratio.0 <= 1_000_000 && ratio.1 <= 1_000_000 && (1.0..=1000.0).contains(&ratio.value()) {
				return Some(ratio);
			}
			return None;
		} else {
			value.parse::<f64>().ok()?
		};
		if !(1.0..=1000.0).contains(&fps) {
			return None;
		}
		for n in [24000, 30000, 48000, 60000, 120000] {
			let rate = Self(n, 1001);
			if (fps - rate.value()).abs() < 0.005 {
				return Some(rate);
			}
		}
		let milli = (fps * 1000.0).round() as u32;
		Some(if milli.is_multiple_of(1000) { Self(milli / 1000, 1) } else { Self(milli, 1000) })
	}
	pub fn value(self) -> f64 {
		f64::from(self.0) / f64::from(self.1)
	}
	pub fn capped(self, limit: u16) -> Self {
		let max = if limit == 0 { 60 } else { limit };
		if self.value() > f64::from(max) {
			Self(max.into(), 1)
		} else {
			self
		}
	}
	pub fn key_interval(self) -> u32 {
		self.value().round() as u32
	}
	pub fn ticks(self) -> u32 {
		(90000.0 / self.value()).round() as u32
	}
	pub fn bitrate(self, height: u16, cfg: &VideoConfig) -> u32 {
		if cfg.bitrate_kbps != 0 {
			return cfg.bitrate_kbps;
		}
		match (height, self.value() > 30.0) {
			(721.., true) => 8000,
			(721.., false) => 5000,
			(481.., true) => 4000,
			(481.., false) => 2500,
			(_, true) => 2000,
			(_, false) => 1200,
		}
	}
	// H.264 Annex A caps both the frame size and the macroblocks per second.
	pub fn level(self, (w, h): (u16, u16)) -> u32 {
		let blocks = u32::from(w.div_ceil(16)) * u32::from(h.div_ceil(16));
		let per_second = f64::from(blocks) * self.value();
		if blocks <= 3600 && per_second <= 108000.0 {
			31
		} else if blocks <= 5120 && per_second <= 216000.0 {
			32
		} else if blocks <= 8192 && per_second <= 245760.0 {
			40
		} else {
			42
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn auto_keeps_native_rates_and_manual_values_are_caps() {
		for rate in ["24", "25", "30", "48", "50", "60", "24000/1001", "30000/1001", "60000/1001"] {
			let fps = Fps::parse(rate).unwrap();
			assert_eq!(fps.capped(0), fps);
		}
		assert_eq!(Fps::parse("29.97"), Some(Fps(30000, 1001)));
		assert_eq!(Fps::parse("59.94"), Some(Fps(60000, 1001)));
		assert_eq!(Fps::parse("23.976"), Some(Fps(24000, 1001)));
		assert_eq!(Fps(120, 1).capped(0), Fps(60, 1));
		assert_eq!(Fps(60, 1).capped(25), Fps(25, 1));
		assert_eq!(Fps(24, 1).capped(30), Fps(24, 1));
		for bad in ["NA", "NaN", "inf", "0", "0/0", "-25", "25/0", "1000000"] {
			assert!(Fps::parse(bad).is_none());
		}
	}
	#[test]
	fn high_rate_needs_more_bandwidth_and_higher_avc_level() {
		let cfg = VideoConfig::default();
		let fast = Fps(60000, 1001);
		assert_eq!(fast.level((1920, 1080)), 42);
		assert_eq!(fast.level((1280, 720)), 32);
		assert_eq!(fast.bitrate(1080, &cfg), 8000);
		assert_eq!(fast.bitrate(720, &cfg), 4000);
		assert_eq!(Fps(30, 1).level((1920, 1080)), 40);
		assert_eq!(Fps(30, 1).level((1280, 720)), 31);
		assert_eq!(Fps(30, 1).bitrate(1080, &cfg), 5000);
		assert_eq!(fast.bitrate(1080, &VideoConfig { bitrate_kbps: 3800, ..cfg }), 3800);
	}
}
