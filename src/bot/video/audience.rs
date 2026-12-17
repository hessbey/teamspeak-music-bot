//! Estimate viewing time from outgoing video frames. A connection alone earns no time.
use super::*;
use crate::stats::{Entry, Viewer};

#[derive(Default)]
struct Clock {
	last: Option<Instant>,
	elapsed: Duration,
}

impl Clock {
	fn frame(&mut self, at: Instant) {
		if let Some(prev) = self.last.replace(at) {
			let gap = at.saturating_duration_since(prev);
			// Allow low frame rates and ordinary jitter, exclude long stalls.
			if gap <= Duration::from_millis(1500) {
				self.elapsed += gap;
			}
		}
	}
}

pub(super) struct Audience {
	by: Who,
	start: Option<u64>,
	total: Clock,
	watch: HashMap<String, (String, Clock)>,
}

impl Audience {
	pub fn new(by: Who) -> Self {
		Self { by, start: None, total: Clock::default(), watch: HashMap::new() }
	}

	pub fn sent(&mut self, at: Instant, uid: &str, name: &str) {
		self.start.get_or_insert_with(crate::library::now);
		self.total.frame(at);
		if let Some((nickname, clock)) = self.watch.get_mut(uid) {
			if nickname != name {
				name.clone_into(nickname);
			}
			clock.frame(at);
		} else {
			self.watch.insert(uid.into(), (name.into(), Clock { last: Some(at), ..Default::default() }));
		}
	}

	pub fn record(&self, platform: &str) -> Option<Entry> {
		let t = self.start?;
		let viewers: Vec<_> = self
			.watch
			.iter()
			.filter_map(|(uid, (name, c))| {
				let secs = c.elapsed.as_secs();
				(secs > 0).then(|| Viewer { uid: uid.clone(), name: name.clone(), secs })
			})
			.collect();
		if viewers.is_empty() {
			return None;
		}
		Some(Entry {
			skipped_ms: 0,
			skipped_segments: 0,
			t,
			title: platform.into(),
			src: platform.into(),
			link: None,
			by: self.by.name.clone(),
			by_uid: self.by.uid.clone(),
			secs: self.total.elapsed.as_secs(),
			video: Some(viewers),
			listeners: None,
			dur: None,
			end: "fini".into(),
			heard: Default::default(),
			heard_uid: Default::default(),
			skipped_by: None,
			skipped_uid: None,
		})
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn only_active_frames_count_and_rejoins_do_not_add_a_second_view() {
		let mut a = Audience::new(Who::new("Host", Some("host-id".into())));
		let start = Instant::now();
		assert!(a.record("Twitch").is_none());
		for second in [0, 1, 2, 60, 61] {
			let now = start + Duration::from_secs(second);
			a.sent(now, "id", "Arthur");
			a.sent(now, "id", "Arthur");
			if second >= 60 {
				a.sent(now, "other", "Arthur");
			}
		}
		let e = a.record("Twitch").unwrap();
		assert_eq!(e.secs, 3);
		assert_eq!(e.by_uid.as_deref(), Some("host-id"));
		let viewers = e.video.unwrap();
		assert_eq!(viewers.len(), 2);
		assert_eq!(viewers.iter().map(|v| v.secs).sum::<u64>(), 4);
	}
}
