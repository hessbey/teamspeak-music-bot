//! Video shares the history and identity resolver with music, but has its own counters.
use super::*;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Viewer {
	pub name: String,
	pub uid: String,
	pub secs: u64,
}

#[derive(Debug, Serialize, Default)]
pub struct VideoMember {
	id: String,
	name: String,
	watched: u64,
	watched_secs: u64,
	started: u64,
	started_secs: u64,
	platform_secs: BTreeMap<String, u64>,
}

#[derive(Debug, Serialize, Default)]
pub struct VideoStats {
	skipped_ms: u64,
	skipped_segments: u64,
	all_streams: u64,
	streams: u64,
	stream_secs: u64,
	watched_secs: u64,
	viewers: usize,
	platforms: BTreeMap<String, u64>,
	users: Vec<VideoMember>,
	users_truncated: bool,
}

pub(super) fn compute(entries: &[Entry], r: &Resolver, since: u64) -> VideoStats {
	let mut stats = VideoStats::default();
	let mut members = HashMap::<usize, VideoMember>::new();
	for e in entries.iter().filter(|e| e.video.is_some()) {
		stats.all_streams += 1;
		if e.t < since {
			continue;
		}
		stats.streams += 1;
		stats.skipped_ms += e.skipped_ms;
		stats.skipped_segments += e.skipped_segments;
		stats.stream_secs += e.secs;
		*stats.platforms.entry(e.src.clone()).or_default() += 1;
		if let Some(id) = r.of(&e.by, e.by_uid.as_deref()) {
			let user = members.entry(id).or_default();
			user.started += 1;
			user.started_secs += e.secs;
		}
		for (id, secs) in heard_by(e, r) {
			let user = members.entry(id).or_default();
			user.watched += 1;
			user.watched_secs += secs;
			*user.platform_secs.entry(e.src.clone()).or_default() += secs;
			stats.watched_secs += secs;
		}
	}
	for (id, mut user) in members {
		user.id = r.dir.id_of(&r.keys[id]);
		user.name = r.name(id);
		stats.viewers += usize::from(user.watched > 0);
		stats.users.push(user);
	}
	stats.users.sort_by(|a, b| {
		b.watched_secs.cmp(&a.watched_secs).then(b.started.cmp(&a.started)).then(a.name.cmp(&b.name)).then(a.id.cmp(&b.id))
	});
	stats.users_truncated = stats.users.len() > MAX_USERS;
	stats.users.truncate(MAX_USERS);
	stats
}

#[cfg(test)]
mod tests {
	use super::*;

	fn live(t: u64, name: &str, platform: &str) -> Entry {
		Entry {
			skipped_ms: 4000,
			skipped_segments: 1,
			t,
			title: platform.into(),
			src: platform.into(),
			by: DASHBOARD_REQUESTER.into(),
			by_uid: None,
			secs: 60,
			dur: None,
			end: "fini".into(),
			link: None,
			heard: Default::default(),
			heard_uid: Default::default(),
			listeners: None,
			skipped_by: None,
			skipped_uid: None,
			video: Some(vec![Viewer { uid: "private_uid".into(), name: name.into(), secs: 40 }]),
		}
	}

	#[test]
	fn separates_video_and_music_and_resolves_members_across_renames() {
		let mut twitch = live(90000, "Arthur", "Twitch");
		twitch.by = "Léodagan".into();
		twitch.by_uid = Some("private_admin".into());
		let song: Entry =
			serde_json::from_str(r#"{"t":90500,"title":"A","src":"youtube","by":"Alice","secs":50,"end":"fini"}"#).unwrap();
		let entries = [live(1, "A", "Twitch"), twitch, song, live(91000, "Art", "YouTube")];
		let view = super::super::compute(&entries, &Directory::default(), 92000, 1);
		assert_eq!((view.all_time.plays, view.period.plays, view.first_play), (1, 1, Some(90500)));
		assert_eq!((view.users.len(), view.recent.len(), view.top_tracks.len(), view.events.len()), (1, 1, 1, 1));
		let v = view.video;
		assert_eq!((v.skipped_ms, v.skipped_segments), (8000, 2));
		assert_eq!((v.all_streams, v.streams, v.viewers, v.stream_secs, v.watched_secs), (3, 2, 1, 120, 80));
		assert_eq!(v.users.len(), 2);
		let user = &v.users[0];
		assert_eq!((user.name.as_str(), user.watched, user.watched_secs, user.started), ("Art", 2, 80, 0));
		assert_eq!((user.platform_secs["Twitch"], user.platform_secs["YouTube"]), (40, 40));
		assert_eq!((v.users[1].started, v.users[1].started_secs, v.users[1].watched), (1, 60, 0));
		assert!(!serde_json::to_string(&v).unwrap().contains("private_"));
	}
}
