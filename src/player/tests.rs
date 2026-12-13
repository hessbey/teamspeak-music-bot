use super::*;

fn playing(p: &mut Player, by: &str) {
	let (_tx, rx) = mpsc::channel(1);
	p.current = Some(Track {
		id: 1,
		info: TrackInfo {
			title: "Titre".into(),
			source: Source::Url("https://youtu.be/x".into()),
			duration: Some(200),
			link: None,
			meta: None,
		},
		requested_by: by.into(),
		requested_uid: None,
		notify: None,
		playlist: None,
	});
	p.stream = Some(Stream::new(1, 1, rx, tokio::spawn(async {})));
}

/// Player speaking French (the texts asserted below); see `english_texts` for English.
fn new_player() -> Player {
	let (tx, _rx) = mpsc::unbounded_channel();
	let mut p = Player::new(AudioConfig::default(), ToolsConfig::default(), tx).unwrap();
	p.set_lang(Lang::Fr);
	p
}

fn info(title: &str, duration: Option<u64>) -> TrackInfo {
	TrackInfo {
		title: title.into(),
		source: Source::Url(format!("https://youtu.be/{}", title)),
		duration,
		link: None,
		meta: None,
	}
}

fn queued(p: &mut Player, title: &str) -> u64 {
	queued_from(p, title, None)
}

/// Queued track coming from saved playlist `playlist`.
fn queued_from(p: &mut Player, title: &str, playlist: Option<&str>) -> u64 {
	let id = p.new_id();
	let playlist = playlist.map(str::to_string);
	p.queue.push_back(Track {
		id,
		info: info(title, Some(180)),
		requested_by: "Arthur".into(),
		requested_uid: None,
		notify: None,
		playlist,
	});
	id
}

/// Current track `title` coming from saved playlist `playlist`, 10 s already played.
fn playing_from(p: &mut Player, title: &str, playlist: &str) {
	playing(p, "Arthur");
	let t = p.current.as_mut().unwrap();
	t.info = info(title, Some(180));
	t.playlist = Some(playlist.into());
	p.stream.as_mut().unwrap().frames_played = 500;
}

fn queue_ids(p: &Player) -> Vec<u64> {
	p.queue.iter().map(|t| t.id).collect()
}

/// Excerpt already fully decoded (`frames` frames), decoder finished.
fn excerpt(p: &mut Player, slot: u64, frames: usize) -> u64 {
	let (tx, rx) = mpsc::channel(frames.max(1));
	for _ in 0..frames {
		tx.try_send(vec![10_000i16; FRAME_LEN].into_boxed_slice()).unwrap();
	}
	drop(tx);
	let id = p.new_id();
	p.excerpt_streams.insert(id);
	p.excerpts.push(Excerpt { slot, stream: Stream::new(id, 0, rx, tokio::spawn(async {})), ready: true });
	id
}

fn closed_rx() -> mpsc::Receiver<Frame> {
	mpsc::channel(1).1
}

fn now_playing(p: &Player) -> Vec<&str> {
	p.announcements
		.iter()
		.filter_map(|a| match a {
			Announcement::NowPlaying(m) => Some(m.as_str()),
			Announcement::Error { .. } => None,
		})
		.collect()
}

fn arg_after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
	args.iter().position(|a| a == flag).and_then(|i| args.get(i + 1)).map(String::as_str)
}

fn index_of(args: &[String], flag: &str) -> usize {
	args.iter().position(|a| a == flag).unwrap()
}

#[test]
fn ffmpeg_without_cut() {
	let tail = "-f s16le -acodec pcm_s16le -ar 48000 -ac 2 pipe:1";
	assert_eq!(ffmpeg_args(false, None).join(" "), format!("-hide_banner -loglevel error -i pipe:0 -vn -sn -dn {}", tail));
	assert_eq!(
		ffmpeg_args(true, None).join(" "),
		format!("-hide_banner -loglevel error -i pipe:0 -vn -sn -dn -af {} {}", LOUDNORM, tail)
	);
}

#[test]
fn ffmpeg_excerpt() {
	let cut = Cut::Excerpt { start: 42, secs: 36 };
	let a = ffmpeg_args(true, Some(&cut));
	assert_eq!(arg_after(&a, "-i"), Some("pipe:0"));
	assert_eq!(
		arg_after(&a, "-af"),
		Some(
			"asetpts=PTS-STARTPTS,atrim=start=42:duration=36,asetpts=PTS-STARTPTS,\
			 loudnorm=I=-16:TP=-1.5:LRA=11,afade=t=in:st=0:d=0.5"
		)
	);
	// Duration as an output option, before the format.
	assert_eq!(arg_after(&a, "-t"), Some("36"));
	assert!(index_of(&a, "-t") < index_of(&a, "-f"));
	assert!(index_of(&a, "-t") > index_of(&a, "-i"));
	assert!(!a.iter().any(|x| x == "-ss"));
	// Without normalisation: fade-in right after the cut.
	let a = ffmpeg_args(false, Some(&cut));
	assert_eq!(
		arg_after(&a, "-af"),
		Some("asetpts=PTS-STARTPTS,atrim=start=42:duration=36,asetpts=PTS-STARTPTS,afade=t=in:st=0:d=0.5")
	);
}

#[test]
fn ffmpeg_resume_and_seek() {
	let a = ffmpeg_args(false, Some(&Cut::Resume { start: 95 }));
	assert_eq!(arg_after(&a, "-af"), Some("asetpts=PTS-STARTPTS,atrim=start=95,asetpts=PTS-STARTPTS"));
	assert!(!a.iter().any(|x| x == "-t" || x.contains("afade") || x.contains("duration")));
	assert_eq!(arg_after(&a, "-i"), Some("pipe:0"));
	let a = ffmpeg_args(true, Some(&Cut::Resume { start: 95 }));
	assert_eq!(
		arg_after(&a, "-af"),
		Some("asetpts=PTS-STARTPTS,atrim=start=95,asetpts=PTS-STARTPTS,loudnorm=I=-16:TP=-1.5:LRA=11")
	);

	let cut = Cut::Seek { start: 754, direct_url: "https://rr1.example/audio?x=1".into() };
	let a = ffmpeg_args(true, Some(&cut));
	assert_eq!(arg_after(&a, "-ss"), Some("754"));
	assert!(index_of(&a, "-ss") < index_of(&a, "-i"));
	assert!(index_of(&a, "-reconnect") < index_of(&a, "-i"));
	assert_eq!(arg_after(&a, "-i"), Some("https://rr1.example/audio?x=1"));
	assert!(!a.iter().any(|x| x == "pipe:0" || x.contains("atrim")));
	assert_eq!(arg_after(&a, "-af"), Some(LOUDNORM));
	assert_eq!(a.last().map(String::as_str), Some("pipe:1"));
}

#[test]
fn resume_choices() {
	assert_eq!(resume_start(false, 125), 125);
	assert_eq!(resume_start(false, 3), 3);
	assert_eq!(resume_start(false, 2), 0);
	assert_eq!(resume_start(true, 500), 0);
	let search = Source::Search { query: "a - b".into(), duration: Some(200), isrc: None };
	assert_eq!(resume_target(Some("https://youtu.be/lu"), &search).as_deref(), Some("https://youtu.be/lu"));
	assert_eq!(resume_target(None, &search), None);
	let url = Source::Url("https://soundcloud.com/a/b".into());
	assert_eq!(resume_target(None, &url).as_deref(), Some("https://soundcloud.com/a/b"));
	assert!(wants_seek(121, "https://www.youtube.com/watch?v=x"));
	assert!(!wants_seek(120, "https://www.youtube.com/watch?v=x"));
	assert!(!wants_seek(600, "https://soundcloud.com/a/b"));
}

#[tokio::test]
async fn blind_stashes_and_resumes() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	queued(&mut p, "Deux");
	queued(&mut p, "Trois");
	p.loop_mode = LoopMode::Queue;
	p.paused = true;
	p.note_listeners(vec!["Arthur".into(), "Merlin".into()]);
	// 125 s listened before the game.
	p.stream.as_mut().unwrap().frames_played = 125 * 50;
	p.note_listeners(vec!["Arthur".into(), "Merlin".into()]);

	p.begin_blind();
	assert!(p.is_blind() && p.is_active());
	assert!(p.finished.is_empty(), "setting aside records nothing");
	assert!(p.current.is_none() && p.stream.is_none() && p.queue.is_empty());
	assert!(!p.paused && p.loop_mode == LoopMode::Off);
	let stash = p.stash().unwrap();
	assert_eq!((stash.resume_at, stash.queue.len(), stash.paused), (125, 2, true));
	assert_eq!(stash.loop_mode, LoopMode::Queue);
	assert_eq!(p.len(), 3);
	assert!(!p.is_idle());
	// Listener measurements during the game credit nothing.
	p.note_listeners(vec!["Perceval".into()]);

	p.end_blind();
	assert!(!p.is_blind() && p.stash().is_none());
	assert_eq!(p.queue.iter().map(|t| t.info.title.as_str()).collect::<Vec<_>>(), ["Deux", "Trois"]);
	assert!(p.paused);
	assert_eq!(p.loop_mode, LoopMode::Queue);
	assert_eq!(p.current.as_ref().map(|t| t.id), Some(1));
	let s = p.stream.as_ref().unwrap();
	assert_eq!((s.frames_played, s.start_frames), (125 * 50, 125 * 50));
	assert_eq!(p.position(), 125);
	let np = now_playing(&p);
	assert_eq!(np.len(), 1);
	assert!(np[0].starts_with("[b]▶ Reprise :[/b] Titre") && np[0].ends_with("(à 2:05)"), "{}", np[0]);

	// 10 more seconds after resuming: a single entry, with the right total.
	p.paused = false;
	p.stream.as_mut().unwrap().frames_played += 500;
	p.note_listeners(vec!["Arthur".into()]);
	assert!(p.skip("Merlin").is_some());
	assert_eq!(p.finished.len(), 1);
	let e = &p.finished[0];
	assert_eq!((e.secs, e.end.as_str(), e.by.as_str()), (135, "passe", "Arthur"));
	assert_eq!(e.heard.get("Arthur"), Some(&135));
	assert_eq!(e.heard.get("Merlin"), Some(&125));
	assert_eq!(e.heard.get("Perceval"), None);
}

#[tokio::test]
async fn blind_resume_live_and_early() {
	// Live stream: restarted at the present, no cut, time already listened kept.
	let mut p = new_player();
	playing(&mut p, "Arthur");
	p.current.as_mut().unwrap().info.duration = None;
	p.stream.as_mut().unwrap().frames_played = 3000;
	p.begin_blind();
	assert!(p.stash().unwrap().live);
	p.end_blind();
	let s = p.stream.as_ref().unwrap();
	assert_eq!((s.frames_played, s.start_frames), (3000, 3000));
	assert!(!now_playing(&p)[0].contains("(à "));

	// Interrupted after 2 s: restarted from the beginning.
	let mut p = new_player();
	playing(&mut p, "Arthur");
	p.stream.as_mut().unwrap().frames_played = 100;
	p.note_listeners(vec!["Arthur".into()]);
	p.begin_blind();
	p.end_blind();
	let s = p.stream.as_ref().unwrap();
	assert_eq!((s.frames_played, s.start_frames, p.heard_frames), (0, 0, 0));
	assert!(p.heard.is_empty());
	assert!(!now_playing(&p)[0].contains("(à "));
}

#[tokio::test]
async fn blind_reuses_resolved_url() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	p.current.as_mut().unwrap().info.source = Source::Search { query: "a - b".into(), duration: Some(200), isrc: None };
	p.on_notice(Notice::Resolved { stream_id: 1, url: "https://www.youtube.com/watch?v=lu".into() });
	p.stream.as_mut().unwrap().frames_played = 40 * 50;
	p.begin_blind();
	assert_eq!(p.stash().unwrap().resolved_url.as_deref(), Some("https://www.youtube.com/watch?v=lu"));
	p.end_blind();
	assert_eq!(p.stream.as_ref().unwrap().resolved_url.as_deref(), Some("https://www.youtube.com/watch?v=lu"));
	// The track's original source is not changed (statistics, display).
	assert!(matches!(p.current.as_ref().unwrap().info.source, Source::Search { .. }));
}

#[tokio::test]
async fn failures_only_count_within_one_queue() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	p.failures = MAX_FAILURES - 2;
	p.end_current(EndReason::Failed);
	assert!(p.is_idle());
	assert_eq!(p.failures, 0);

	// One failure in a fresh queue must leave the following track playing.
	playing(&mut p, "Arthur");
	let next = queued(&mut p, "Next");
	p.end_current(EndReason::Failed);
	assert_eq!(p.current.as_ref().unwrap().id, next);
	assert_eq!(p.failures, 1);
	p.stop();
	assert_eq!(p.failures, 0);
}

#[tokio::test]
async fn failure_limit_still_stops_a_running_queue() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	queued(&mut p, "Next");
	p.failures = MAX_FAILURES - 1;
	p.end_current(EndReason::Failed);
	assert_eq!(p.len(), 0);
	assert_eq!(p.failures, 0);
	assert!(matches!(p.announcements.last(), Some(Announcement::Error { .. })));
}

#[tokio::test]
async fn skipping_while_paused_only_clears_pause_at_the_end_of_the_queue() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	queued(&mut p, "Next");
	p.set_paused(true);
	p.skip("Arthur").unwrap();
	assert!(p.paused);
	p.skip("Arthur").unwrap();
	assert!(p.is_idle());
	assert!(!p.paused);
}

#[tokio::test]
async fn failed_resume_is_a_failure() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	p.stream.as_mut().unwrap().frames_played = 60 * 50;
	p.begin_blind();
	p.end_blind();
	// The resume produces no sound.
	p.stream.as_mut().unwrap().rx = closed_rx();
	p.tick();
	assert_eq!(p.finished.len(), 1);
	assert_eq!((p.finished[0].end.as_str(), p.finished[0].secs), ("echec", 60));
}

#[tokio::test]
async fn blind_enqueue_and_mutators() {
	let mut p = new_player();
	p.begin_blind();
	assert!(p.is_idle());
	assert!(matches!(p.enqueue(info("Un", Some(100)), "Arthur", None, None, false), Enqueued::Stashed(1)));
	assert!(matches!(p.enqueue(info("Deux", Some(100)), "Arthur", None, Some("pl1"), false), Enqueued::Stashed(2)));
	assert!(matches!(p.enqueue(info("Zéro", Some(100)), "Arthur", None, None, true), Enqueued::Stashed(1)));
	assert_eq!(p.stash().unwrap().queue[2].playlist.as_deref(), Some("pl1"));
	assert!(p.current.is_none() && p.stream.is_none() && p.preload.is_none() && p.queue.is_empty());
	assert!(p.announcements.is_empty());
	assert_eq!(p.len(), 3);

	assert!(p.skip("Merlin").is_none());
	assert_eq!(p.clear_queue(), 0);
	p.shuffle();
	assert!(p.remove(1).is_none());
	let first = p.stash().unwrap().queue[0].id;
	assert!(p.remove_id(first).is_none());
	assert!(!p.move_id(first, 2));
	p.drop_next(2);
	p.set_loop(LoopMode::Track);
	p.set_paused(true);
	p.stop();
	assert!(p.is_blind());
	assert!(!p.paused && p.loop_mode == LoopMode::Off);
	assert!(p.finished.is_empty());
	let titles: Vec<&str> = p.stash().unwrap().queue.iter().map(|t| t.info.title.as_str()).collect();
	assert_eq!(titles, ["Zéro", "Un", "Deux"]);

	// End of the game with no interrupted track: the queue starts.
	p.end_blind();
	assert_eq!(p.current.as_ref().map(|t| t.info.title.as_str()), Some("Zéro"));
	assert_eq!(p.queue.len(), 2);
	assert_eq!(now_playing(&p).len(), 1);
	assert!(now_playing(&p)[0].starts_with("[b]▶ Lecture :[/b]"));
}

#[tokio::test]
async fn excerpt_plays_without_history() {
	let mut p = new_player();
	p.spawn_excerpt(ExcerptSpec {
		slot: 1,
		url: "https://youtu.be/x".into(),
		info_json: None,
		start: 30,
		secs: 36,
		ready_frames: 1750,
		min_frames: 1600,
	});
	assert!(p.excerpts.is_empty(), "no excerpt outside a blind test");

	p.begin_blind();
	excerpt(&mut p, 7, 10);
	assert!(!p.play_excerpt(99));
	assert!(p.play_excerpt(7));
	for i in 0..10 {
		assert!(p.tick().is_some());
		if i == 4 {
			assert_eq!(p.excerpt_position_ms(), Some(100));
		}
	}
	// No more sound: end of transmission and `Ended`.
	assert!(p.tick().is_some());
	assert!(!p.sending);
	assert_eq!(p.take_excerpt_events(), [(7, ExcerptEvent::Ended)]);
	assert!(p.tick().is_none());
	assert_eq!(p.excerpt_position_ms(), None);
	assert!(p.finished.is_empty() && p.announcements.is_empty());
	p.end_blind();
	assert!(p.finished.is_empty() && p.current.is_none());
}

#[tokio::test]
async fn excerpt_notices() {
	let mut p = new_player();
	p.begin_blind();
	let id = excerpt(&mut p, 3, 5);
	p.excerpts[0].ready = false;
	p.on_notice(Notice::ExcerptReady { stream_id: id });
	p.on_notice(Notice::ExcerptReady { stream_id: id });
	p.on_notice(Notice::DecoderDone { stream_id: id });
	assert_eq!(p.take_excerpt_events(), [(3, ExcerptEvent::Ready)]);

	// Failure: no announcement (it would reveal the title), excerpt removed.
	let id = excerpt(&mut p, 4, 0);
	p.on_notice(Notice::DecoderFailed {
		stream_id: id,
		title: "Get Lucky".into(),
		reason: "x".into(),
		notify: Some(Notify { clid: 5, uid: Some("u5".into()) }),
	});
	assert!(p.announcements.is_empty());
	assert_eq!(p.take_excerpt_events(), [(4, ExcerptEvent::Failed)]);
	assert!(!p.play_excerpt(4));

	// Excerpt already removed: notice ignored, still no announcement.
	let id = excerpt(&mut p, 5, 0);
	p.drop_excerpt(5);
	p.on_notice(Notice::DecoderFailed { stream_id: id, title: "Papaoutai".into(), reason: "x".into(), notify: None });
	assert!(p.announcements.is_empty());
	assert!(p.take_excerpt_events().is_empty());

	// After the game too.
	let id = excerpt(&mut p, 6, 0);
	p.end_blind();
	p.on_notice(Notice::DecoderFailed { stream_id: id, title: "Médicament".into(), reason: "x".into(), notify: None });
	assert!(p.announcements.is_empty());
}

#[test]
fn fade_gain_ramp() {
	let gains: Vec<f32> = (0..FADE_FRAMES).rev().map(fade_gain).collect();
	assert_eq!(gains.len(), 40);
	assert!(gains.windows(2).all(|w| w[1] < w[0]));
	assert!(gains[0] < 1.0 && gains[39] == 0.0);
	let mut frame = [10_000i16, -8_000];
	apply_gain(&mut frame, 0.5);
	assert_eq!(frame, [5_000, -4_000]);
}

#[tokio::test]
async fn excerpt_fade_out() {
	let mut p = new_player();
	p.begin_blind();
	excerpt(&mut p, 2, 200);
	assert!(p.play_excerpt(2));
	for _ in 0..3 {
		assert!(p.tick().is_some());
	}
	p.fade_out();
	assert!(p.excerpts.is_empty() && p.active_excerpt.is_none());
	// Removing the excerpt (end of the reveal) does not interrupt the ramp.
	p.drop_excerpt(2);
	let mut left = Vec::new();
	for _ in 0..FADE_FRAMES {
		assert!(p.tick().is_some());
		left.push(p.fading.as_ref().unwrap().left);
	}
	assert!(left.windows(2).all(|w| w[1] < w[0]));
	assert_eq!(left.last(), Some(&0));
	// Ramp over: stream removed, end-of-transmission packet.
	assert!(p.tick().is_some());
	assert!(p.fading.is_none() && !p.sending);
	assert!(p.tick().is_none());
	assert!(p.take_excerpt_events().is_empty());
}

#[tokio::test]
async fn fade_survives_end_of_game() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	p.paused = true;
	p.begin_blind();
	excerpt(&mut p, 1, 100);
	p.play_excerpt(1);
	p.tick();
	p.fade_out();
	p.end_blind();
	// Earlier playback paused: the fade still finishes its ramp.
	assert!(p.paused);
	for _ in 0..FADE_FRAMES {
		assert!(p.tick().is_some());
	}
	assert!(p.tick().is_some());
	assert!(p.fading.is_none() && !p.sending);
}

#[tokio::test]
async fn abandon_then_stop_records_once() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	queued(&mut p, "Deux");
	p.note_listeners(vec!["Merlin".into()]);
	p.stream.as_mut().unwrap().frames_played = 90 * 50;
	p.begin_blind();
	excerpt(&mut p, 1, 50);
	p.play_excerpt(1);
	p.tick();
	p.abandon_blind();
	assert!(!p.is_blind());
	assert_eq!(p.current.as_ref().map(|t| t.id), Some(1));
	assert!(p.announcements.is_empty(), "nothing is restarted");
	p.stop();
	assert_eq!(p.finished.len(), 1);
	let e = &p.finished[0];
	assert_eq!((e.end.as_str(), e.secs), ("arret", 90));
	assert_eq!(e.heard.get("Merlin"), Some(&90));
}

#[tokio::test]
async fn listening_time() {
	let (tx, _rx) = mpsc::unbounded_channel();
	let mut p = Player::new(AudioConfig::default(), ToolsConfig::default(), tx).unwrap();
	playing(&mut p, "Arthur");
	p.note_listeners(vec!["Arthur".into(), "Merlin".into()]);
	// 10 s played, then Arthur leaves and Lancelot arrives (Merlin counted only once).
	p.stream.as_mut().unwrap().frames_played = 500;
	p.note_listeners(vec!["Merlin".into(), "Lancelot".into(), "Merlin".into()]);
	// Paused: no frame played, nothing is counted.
	p.note_listeners(vec!["Merlin".into(), "Lancelot".into(), "Perceval".into()]);
	// 5 more seconds before !skip: credited to the last people present.
	p.stream.as_mut().unwrap().frames_played = 750;
	assert!(p.skip("Perceval").is_some());
	let e = p.finished.pop().unwrap();
	assert_eq!((e.secs, e.end.as_str(), e.by.as_str()), (15, "passe", "Arthur"));
	assert_eq!(e.skipped_by.as_deref(), Some("Perceval"));
	let heard: Vec<(&str, u64)> = e.heard.iter().map(|(n, s)| (n.as_str(), *s)).collect();
	assert_eq!(heard, [("Lancelot", 15), ("Merlin", 15), ("Perceval", 5)]);

	// Next track: counters reset, normal end without "skipped by".
	playing(&mut p, "Merlin");
	p.stream.as_mut().unwrap().frames_played = 100;
	p.note_listeners(vec!["Merlin".into()]);
	p.end_current(EndReason::Finished);
	let e = p.finished.pop().unwrap();
	assert_eq!(e.skipped_by, None);
	assert_eq!(e.heard.get("Merlin"), Some(&2));
	assert_eq!(e.heard.len(), 1);
}

#[tokio::test]
async fn identities_recorded() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	// The requester's identity travels with the track.
	assert!(matches!(
		p.enqueue(info("Deux", Some(100)), Who::new("Arthur", Some("u-arthur".into())), None, None, false),
		Enqueued::Queued(1)
	));
	assert_eq!(p.queue[0].requested_uid.as_deref(), Some("u-arthur"));
	p.current.as_mut().unwrap().requested_uid = Some("u-arthur".into());
	p.queue.clear();
	p.note_listeners(vec![
		Who::new("Arthur", Some("u-arthur".into())),
		Who::new("Merlin", Some("u-merlin".into())),
		"Invité".into(),
	]);
	// 10 s, then Merlin changes nickname: still one listener, under his new nickname.
	p.stream.as_mut().unwrap().frames_played = 500;
	p.note_listeners(vec![
		Who::new("Arthur", Some("u-arthur".into())),
		Who::new("Merlin l'Enchanteur", Some("u-merlin".into())),
		"Invité".into(),
	]);
	p.stream.as_mut().unwrap().frames_played = 1000;
	assert!(p.skip(Who::new("Merlin l'Enchanteur", Some("u-merlin".into()))).is_some());
	let e = p.finished.pop().unwrap();
	assert_eq!((e.by.as_str(), e.by_uid.as_deref()), ("Arthur", Some("u-arthur")));
	assert_eq!((e.skipped_by.as_deref(), e.skipped_uid.as_deref()), (Some("Merlin l'Enchanteur"), Some("u-merlin")));
	let heard: Vec<(&str, u64)> = e.heard.iter().map(|(n, s)| (n.as_str(), *s)).collect();
	assert_eq!(heard, [("Arthur", 20), ("Invité", 20), ("Merlin l'Enchanteur", 20)]);
	let uids: Vec<(&str, &str)> = e.heard_uid.iter().map(|(n, u)| (n.as_str(), u.as_str())).collect();
	assert_eq!(uids, [("Arthur", "u-arthur"), ("Merlin l'Enchanteur", "u-merlin")], "no identity for a guest without one");

	// Two identities ending under the same nickname: added up, without guessing an identity.
	playing(&mut p, "Arthur");
	p.note_listeners(vec![Who::new("Perceval", Some("u1".into())), Who::new("Karadoc", Some("u2".into()))]);
	p.stream.as_mut().unwrap().frames_played = 250;
	p.note_listeners(vec![Who::new("Perceval", Some("u1".into())), Who::new("Perceval", Some("u2".into()))]);
	p.stream.as_mut().unwrap().frames_played = 500;
	p.end_current(EndReason::Finished);
	let e = p.finished.pop().unwrap();
	assert_eq!(e.heard.get("Perceval"), Some(&20));
	assert_eq!(e.heard.len(), 1);
	assert!(e.heard_uid.is_empty());
	assert_eq!((e.by_uid, e.skipped_uid), (None, None));
}

#[tokio::test]
async fn stop_and_dashboard_skip() {
	let (tx, _rx) = mpsc::unbounded_channel();
	let mut p = Player::new(AudioConfig::default(), ToolsConfig::default(), tx).unwrap();
	// Stop: the remainder goes to the last people present, nobody "skipped" the track.
	playing(&mut p, "Arthur");
	p.note_listeners(vec!["Arthur".into()]);
	p.stream.as_mut().unwrap().frames_played = 300;
	p.stop();
	let e = p.finished.pop().unwrap();
	assert_eq!((e.end.as_str(), e.skipped_by.as_deref()), ("arret", None));
	assert_eq!(e.heard.get("Arthur"), Some(&6));
	// Nothing playing any more: no listening credited.
	p.note_listeners(vec!["Arthur".into()]);
	assert!(p.heard.is_empty());

	// Arthur left before the next track.
	p.note_listeners(Vec::new());
	playing(&mut p, "Arthur");
	p.stream.as_mut().unwrap().frames_played = 100;
	assert!(p.skip(crate::stats::DASHBOARD_REQUESTER).is_some());
	let e = p.finished.pop().unwrap();
	assert_eq!(e.skipped_by.as_deref(), Some(crate::stats::DASHBOARD_REQUESTER));
	assert!(e.heard.is_empty(), "nobody in the channel");
}

#[tokio::test]
async fn heard_is_bounded() {
	let (tx, _rx) = mpsc::unbounded_channel();
	let mut p = Player::new(AudioConfig::default(), ToolsConfig::default(), tx).unwrap();
	playing(&mut p, "Arthur");
	p.stream.as_mut().unwrap().frames_played = 100;
	p.note_listeners((0..100).map(|i| Who::from(format!("p{:03}", i))).collect());
	p.stream.as_mut().unwrap().frames_played = 200;
	p.note_listeners(vec!["p099".into(), "p000".into()]);
	p.end_current(EndReason::Finished);
	let e = p.finished.pop().unwrap();
	assert_eq!(e.heard.len(), MAX_HEARD);
	assert_eq!(e.heard.get("p000"), Some(&4));
	assert_eq!(e.heard.get("p099"), None);
}

#[tokio::test]
async fn seek_moves_without_history() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	queued(&mut p, "Deux");
	p.note_listeners(vec!["Arthur".into()]);
	// 30 s listened, then seek to 1:20.
	p.stream.as_mut().unwrap().frames_played = 30 * 50;
	assert_eq!(p.seek(1, 80), Ok(80));
	assert_eq!(p.position(), 80, "the new position is published at once");
	assert!(p.seeking(), "the sound of the new position is not there yet");
	let s = p.stream.as_ref().unwrap();
	assert_eq!((s.frames_played, s.start_frames, s.sought), (80 * 50, 80 * 50, true));
	assert!(p.finished.is_empty() && p.announcements.is_empty(), "neither history nor announcement");
	assert_eq!(p.queue.len(), 1);
	// 10 s after the seek, then back to 0:05 and 5 more seconds.
	p.stream.as_mut().unwrap().frames_played += 500;
	p.note_listeners(vec!["Arthur".into(), "Merlin".into()]);
	assert_eq!(p.seek(1, 5), Ok(5));
	p.stream.as_mut().unwrap().frames_played += 250;
	p.note_listeners(vec!["Merlin".into()]);
	assert!(p.skip("Merlin").is_some());
	let e = p.finished.pop().unwrap();
	assert_eq!((e.secs, e.end.as_str()), (45, "passe"), "time actually played");
	assert_eq!(e.heard.get("Arthur"), Some(&40));
	assert_eq!(e.heard.get("Merlin"), Some(&15));
	// Next track: the seek gap starts again from zero.
	assert_eq!(p.seek_skew, 0);
}

#[tokio::test]
async fn seek_refusals_and_bounds() {
	let mut p = new_player();
	assert_eq!(p.seek(1, 10), Err(SeekError::Idle));
	playing(&mut p, "Arthur");
	assert_eq!(p.seek(2, 10), Err(SeekError::Changed), "the track changed between the click and the request");
	// Capped at the duration minus one second (200 s).
	assert_eq!(p.seek(1, 5000), Ok(199));
	assert_eq!(p.seek(1, 0), Ok(0));
	assert_eq!(p.position(), 0);
	p.current.as_mut().unwrap().info.duration = None;
	assert_eq!(p.seek(1, 10), Err(SeekError::Live));
	p.current.as_mut().unwrap().info.duration = Some(0);
	assert_eq!(p.seek(1, 10), Err(SeekError::Live));
	p.current.as_mut().unwrap().info.duration = Some(200);
	// Pause kept.
	p.paused = true;
	assert_eq!(p.seek(1, 50), Ok(50));
	assert!(p.paused);
	p.begin_blind();
	assert_eq!(p.seek(1, 10), Err(SeekError::Blind));
}

#[tokio::test]
async fn seek_during_seek() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	p.stream.as_mut().unwrap().frames_played = 20 * 50;
	assert_eq!(p.seek(1, 100), Ok(100));
	let first = p.stream.as_ref().unwrap().id;
	// Second seek before the first one's first sound.
	assert_eq!(p.seek(1, 60), Ok(60));
	assert_ne!(p.stream.as_ref().unwrap().id, first);
	assert_eq!(p.position(), 60);
	// A failure reported by a replaced stream is not announced.
	p.on_notice(Notice::DecoderFailed { stream_id: 1, title: "Titre".into(), reason: "x".into(), notify: None });
	p.on_notice(Notice::DecoderFailed { stream_id: first, title: "Titre".into(), reason: "x".into(), notify: None });
	assert!(p.announcements.is_empty());
	// Nothing has been heard yet since the first seek: 20 s in total.
	p.stop();
	assert_eq!(p.finished.pop().unwrap().secs, 20);
}

#[tokio::test]
async fn seeking_ends_with_first_sound() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	assert!(!p.seeking());
	p.seek(1, 30).unwrap();
	let (tx, rx) = mpsc::channel(4);
	p.stream.as_mut().unwrap().rx = rx;
	assert!(p.seeking());
	// Paused: the sound is ready, the wait is over even though nothing is played.
	p.paused = true;
	tx.try_send(vec![0i16; FRAME_LEN].into_boxed_slice()).unwrap();
	assert!(!p.seeking());
	p.paused = false;
	assert!(p.tick().is_some());
	assert_eq!(p.stream.as_ref().unwrap().frames_played, 30 * 50 + 1);
	assert!(!p.seeking());
}

#[tokio::test]
async fn seek_survives_blind_test() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	p.stream.as_mut().unwrap().frames_played = 90 * 50;
	// Back to the start after 90 s, 1 s played, then a blind test game.
	p.seek(1, 0).unwrap();
	p.stream.as_mut().unwrap().frames_played = 50;
	p.begin_blind();
	p.end_blind();
	// Restarted from the beginning, the time already played stays counted.
	p.stream.as_mut().unwrap().frames_played += 100;
	p.stop();
	assert_eq!(p.finished.pop().unwrap().secs, 93);
}

#[tokio::test]
async fn failure_notifies_requester() {
	let (tx, _rx) = mpsc::unbounded_channel();
	let mut p = Player::new(AudioConfig::default(), ToolsConfig::default(), tx).unwrap();
	playing(&mut p, "Arthur");
	let who = Notify { clid: 7, uid: Some("u1".into()) };
	p.on_notice(Notice::DecoderFailed {
		stream_id: 1,
		title: "Titre".into(),
		reason: "indisponible".into(),
		notify: Some(who.clone()),
	});
	// The failure message keeps the client and UID of the person who requested the track.
	match p.announcements.pop() {
		Some(Announcement::Error { notify: Some(n), .. }) => assert_eq!((n.clid, n.uid), (who.clid, who.uid)),
		other => panic!("annonce inattendue : {:?}", other),
	}
}

/// `!queue` and the announcements: French unchanged, English with real plurals.
#[tokio::test]
async fn queue_text_in_both_languages() {
	let mut p = new_player();
	assert_eq!(p.queue_text(15), "Rien en cours de lecture.\nLa file d'attente est vide.");
	p.set_lang(Lang::En);
	assert_eq!(p.queue_text(15), "Nothing is playing.\nThe queue is empty.");

	let mut p = new_player();
	playing(&mut p, "Arthur");
	queued(&mut p, "Un");
	p.set_loop(LoopMode::Track);
	assert_eq!(
		p.queue_text(15),
		"[b]▶ En cours :[/b] Titre (3:20) — demandé par Arthur\n[b]File d'attente :[/b] 1 titre(s), 3:00\n1. Un \
		 (3:00)\n\n🔂 Répétition du titre activée."
	);
	p.set_lang(Lang::En);
	assert_eq!(
		p.queue_text(15),
		"[b]▶ Playing:[/b] Titre (3:20) — requested by Arthur\n[b]Queue:[/b] 1 track, 3:00\n1. Un (3:00)\n\n🔂 \
		 Repeat track on."
	);
	queued(&mut p, "Deux");
	queued(&mut p, "Trois");
	p.paused = true;
	p.set_loop(LoopMode::Queue);
	let en = p.queue_text(2);
	assert!(en.starts_with("[b]⏸ Paused:[/b]"), "{}", en);
	assert!(en.contains("[b]Queue:[/b] 3 tracks, 9:00\n") && en.contains("… and 1 more.\n🔁 Repeat queue on."), "{}", en);
	p.set_lang(Lang::Fr);
	let fr = p.queue_text(2);
	assert!(fr.starts_with("[b]⏸ En pause :[/b]"), "{}", fr);
	assert!(fr.contains("[b]File d'attente :[/b] 3 titre(s), 9:00\n"), "{}", fr);
	assert!(fr.contains("… et 1 autre(s).\n🔁 Répétition de la file activée."), "{}", fr);
}

/// The stored dashboard requester ("Tableau de bord") is shown translated in English and
/// unchanged in French.
#[tokio::test]
async fn queue_text_translates_the_dashboard_requester() {
	let mut p = new_player();
	playing(&mut p, crate::stats::DASHBOARD_REQUESTER);
	assert_eq!(p.queue_text(15), "[b]▶ En cours :[/b] Titre (3:20) — demandé par Tableau de bord\nLa file d'attente est vide.");
	p.set_lang(Lang::En);
	let en = p.queue_text(15);
	assert_eq!(en, "[b]▶ Playing:[/b] Titre (3:20) — requested by Dashboard\nThe queue is empty.");
	crate::i18n::tests::assert_english(&en.replace("Titre", "Song"));
}

#[tokio::test]
async fn announcements_follow_the_bot_language() {
	let mut p = new_player();
	p.set_lang(Lang::En);
	queued(&mut p, "Un");
	p.start_next();
	assert_eq!(now_playing(&p), ["[b]▶ Now playing:[/b] Un (3:00)"]);

	let mut p = new_player();
	p.set_lang(Lang::En);
	playing(&mut p, "Arthur");
	p.stream.as_mut().unwrap().frames_played = 125 * 50;
	p.begin_blind();
	p.end_blind();
	let np = now_playing(&p);
	assert!(np[0].starts_with("[b]▶ Resuming:[/b] Titre") && np[0].ends_with("(at 2:05)"), "{}", np[0]);

	assert_eq!(could_not_play("[x]", "boom", Lang::Fr), "[color=red]Impossible de lire[/color] « (x) » : boom");
	assert_eq!(could_not_play("[x]", "boom", Lang::En), "[color=red]Could not play[/color] \"(x)\": boom");
	assert_eq!(
		too_many_failures(3, Lang::Fr),
		"[color=red]5 échecs de lecture d'affilée : lecture arrêtée[/color] (3 titre(s) retiré(s) de la file). YouTube \
		 bloque peut-être le serveur : voir « YouTube refuse ce serveur » dans le README."
	);
	assert!(too_many_failures(1, Lang::En).contains("(1 track removed from the queue)"));
	assert_eq!(state_label(false, Lang::Fr), "▶ En cours");
	assert_eq!(state_label(true, Lang::Fr), "⏸ En pause");
}

/// English player texts contain no French.
#[test]
fn english_texts() {
	use crate::i18n::tests::assert_english;
	for t in [
		could_not_play("Song", "no sound received.", Lang::En),
		too_many_failures(4, Lang::En),
		state_label(false, Lang::En).to_string(),
		state_label(true, Lang::En).to_string(),
	] {
		assert_english(&t);
	}
}

/// Player preparing the next track ahead of time, with a yt-dlp that cannot start (no request
/// leaves the tests), playing a 200 s track whose stream holds `frames` frames.
fn preparing_player(frames: usize) -> (Player, mpsc::Sender<Frame>) {
	let (tx, _rx) = mpsc::unbounded_channel();
	let tools = ToolsConfig { ytdlp: "/nonexistent/yt-dlp".into(), ffmpeg: "/nonexistent/ffmpeg".into(), ..Default::default() };
	let mut p = Player::new(AudioConfig::default(), tools, tx).unwrap();
	p.set_prepare_ahead(true);
	playing(&mut p, "Arthur");
	// `playing` uses id 1 without taking it.
	p.new_id();
	let (ftx, frx) = mpsc::channel(frames.max(1));
	for _ in 0..frames {
		ftx.try_send(vec![0i16; FRAME_LEN].into_boxed_slice()).unwrap();
	}
	p.stream.as_mut().unwrap().rx = frx;
	(p, ftx)
}

fn prepared_id(p: &Player) -> Option<u64> {
	p.prepared.as_ref().map(|x| x.track_id)
}

#[tokio::test]
async fn next_track_prepared_after_the_first_second() {
	let (mut p, _tx) = preparing_player(60);
	let next = queued(&mut p, "Deux");
	p.sync_preload();
	// The current track has not played its first second: its own start comes first.
	assert_eq!(prepared_id(&p), None);
	for _ in 0..PREPARE_AFTER_FRAMES - 1 {
		assert!(p.tick().is_some());
	}
	assert_eq!(prepared_id(&p), None);
	assert!(p.tick().is_some());
	assert_eq!(prepared_id(&p), Some(next));
	// Checked again later: the same preparation is kept, not restarted.
	let task_id = p.prepared.as_ref().unwrap().task.0.id();
	p.sync_preload();
	assert_eq!(p.prepared.as_ref().unwrap().task.0.id(), task_id);
}

#[tokio::test]
async fn preparation_follows_the_queue() {
	let (mut p, _tx) = preparing_player(0);
	p.stream.as_mut().unwrap().frames_played = 10 * 50;
	let deux = queued(&mut p, "Deux");
	let trois = queued(&mut p, "Trois");
	p.sync_preload();
	assert_eq!(prepared_id(&p), Some(deux));
	// The next track changes: the other one is prepared instead.
	assert!(p.move_id(trois, 0));
	assert_eq!(prepared_id(&p), Some(trois));
	assert!(p.remove_id(trois).is_some());
	assert_eq!(prepared_id(&p), Some(deux));
	p.clear_queue();
	assert_eq!(prepared_id(&p), None);
	// Repeating the track: the next one is the current one, nothing to prepare.
	queued(&mut p, "Quatre");
	p.set_loop(LoopMode::Track);
	assert_eq!(prepared_id(&p), None);
	p.set_loop(LoopMode::Off);
	assert!(prepared_id(&p).is_some());
	// Blind test and stop: nothing is prepared.
	p.begin_blind();
	assert_eq!(prepared_id(&p), None);
	p.end_blind();
	p.stop();
	assert_eq!(prepared_id(&p), None);
}

#[tokio::test]
async fn preparation_waits_for_the_end_of_long_tracks() {
	let (mut p, _tx) = preparing_player(0);
	p.current.as_mut().unwrap().info.duration = Some(PREPARE_AHEAD_SECS + 600);
	p.stream.as_mut().unwrap().frames_played = 10 * 50;
	let next = queued(&mut p, "Deux");
	p.sync_preload();
	assert_eq!(prepared_id(&p), None, "the prepared info would be stale by its turn");
	p.stream.as_mut().unwrap().frames_played = 600 * 50;
	p.sync_preload();
	assert_eq!(prepared_id(&p), Some(next));
	// Live stream: no end in sight, nothing prepared.
	let (mut p, _tx) = preparing_player(0);
	p.current.as_mut().unwrap().info.duration = None;
	p.stream.as_mut().unwrap().frames_played = 10 * 50;
	queued(&mut p, "Deux");
	p.sync_preload();
	assert_eq!(prepared_id(&p), None);
	// Turned off: nothing prepared.
	let (mut p, _tx) = preparing_player(0);
	p.set_prepare_ahead(false);
	p.stream.as_mut().unwrap().frames_played = 10 * 50;
	queued(&mut p, "Deux");
	p.sync_preload();
	assert_eq!(prepared_id(&p), None);
}

#[tokio::test]
async fn preparation_handed_over_to_the_preload() {
	let (mut p, _tx) = preparing_player(0);
	p.stream.as_mut().unwrap().frames_played = 10 * 50;
	let next = queued(&mut p, "Deux");
	p.sync_preload();
	assert_eq!(prepared_id(&p), Some(next));
	// The current track is fully decoded: the preload of the same track takes the preparation over
	// (its decoding waits for it) instead of starting a second one.
	p.on_notice(Notice::DecoderDone { stream_id: 1 });
	assert_eq!(p.preload.as_ref().map(|s| s.track_id), Some(next));
	assert!(p.prepared.is_none());
}

#[tokio::test]
async fn preparation_restarted_with_new_ytdlp_settings() {
	let (mut p, _tx) = preparing_player(0);
	p.stream.as_mut().unwrap().frames_played = 10 * 50;
	let next = queued(&mut p, "Deux");
	p.sync_preload();
	let task_id = p.prepared.as_ref().unwrap().task.0.id();
	// Other settings that do not change what yt-dlp extracts: the preparation goes on.
	let tools = ToolsConfig { soundcloud_fallback: true, ..p.tools.clone() };
	p.set_config(AudioConfig::default(), tools.clone());
	assert_eq!(p.prepared.as_ref().unwrap().task.0.id(), task_id);
	// Another proxy: the preparation through the old one is dropped and started again.
	p.set_config(AudioConfig::default(), ToolsConfig { proxy: "http://127.0.0.1:9".into(), ..tools });
	assert_eq!(prepared_id(&p), Some(next));
	assert_ne!(p.prepared.as_ref().unwrap().task.0.id(), task_id);
}

#[test]
fn saved_info_only_when_yt_dlp_downloads() {
	assert!(uses_saved_info(&PlayOpts::default()));
	assert!(uses_saved_info(&PlayOpts { cut: Some(Cut::Resume { start: 30 }), ..PlayOpts::default() }));
	assert!(uses_saved_info(&PlayOpts { cut: Some(Cut::Excerpt { start: 30, secs: 10 }), ..PlayOpts::default() }));
	let seek = Cut::Seek { start: 300, direct_url: "https://x/videoplayback".into() };
	assert!(!uses_saved_info(&PlayOpts { cut: Some(seek), ..PlayOpts::default() }), "ffmpeg reads the direct link");
	assert!(!uses_saved_info(&PlayOpts { info_json: Some("/tmp/blind-1-1.json".into()), ..PlayOpts::default() }));
}

/// Fake yt-dlp and ffmpeg: yt-dlp writes `AUDIO` unless it is given an info file (`fail_info`),
/// and logs its arguments; ffmpeg turns any input into two PCM frames, and no input into none.
#[cfg(unix)]
fn fake_tools(name: &str, fail_info: bool) -> (ToolsConfig, PathBuf) {
	use std::os::unix::fs::PermissionsExt;
	let dir = std::env::temp_dir().join(format!("tsmb-fake-{}-{}", name, std::process::id()));
	let _ = std::fs::remove_dir_all(&dir);
	std::fs::create_dir_all(&dir).unwrap();
	let log = dir.join("calls.log");
	let info_case = if fail_info { "echo 'ERROR: HTTP Error 403: Forbidden' >&2; exit 1" } else { "printf AUDIO; exit 0" };
	let ytdlp = format!(
		"#!/bin/sh\necho \"$*\" >> '{}'\ncase \"$*\" in *--load-info-json*) {} ;; esac\nprintf AUDIO\n",
		log.display(),
		info_case
	);
	let ffmpeg = format!("#!/bin/sh\nif [ -n \"$(cat)\" ]; then head -c {} /dev/zero; fi\n", FRAME_BYTES * 2);
	for (file, text) in [("yt-dlp", ytdlp), ("ffmpeg", ffmpeg)] {
		let path = dir.join(file);
		std::fs::write(&path, text).unwrap();
		std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
	}
	let tools = ToolsConfig {
		ytdlp: dir.join("yt-dlp").to_string_lossy().into_owned(),
		ffmpeg: dir.join("ffmpeg").to_string_lossy().into_owned(),
		..Default::default()
	};
	(tools, dir)
}

#[cfg(unix)]
#[tokio::test]
async fn saved_info_falls_back_to_the_link() {
	let url = "https://www.youtube.com/watch?v=abcdefghijk";
	let (notice_tx, _notices) = mpsc::unbounded_channel();
	for (name, fail_info, expected_calls) in [("info-ok", false, 1), ("info-refused", true, 2)] {
		let (tools, dir) = fake_tools(name, fail_info);
		let info = dir.join("info-1.json");
		std::fs::write(&info, "{}").unwrap();
		let (tx, mut rx) = mpsc::channel(8);
		let opts = PlayOpts::default();
		let frames =
			play_with_info(url, Some(info.clone()), "Titre", &tools, false, &tx, &opts, &notice_tx, Lang::En).await.unwrap();
		assert_eq!(frames, 2, "{}", name);
		assert!(rx.try_recv().is_ok());
		let calls = std::fs::read_to_string(dir.join("calls.log")).unwrap();
		let calls: Vec<&str> = calls.lines().collect();
		assert_eq!(calls.len(), expected_calls, "{}: {:?}", name, calls);
		// Played from the info file first, without the link.
		assert!(calls[0].contains(&format!("--load-info-json {}", info.display())) && !calls[0].contains(url));
		if fail_info {
			// No sound from the info: the link is extracted and played as usual.
			assert!(calls[1].ends_with(&format!("-- {}", url)) && !calls[1].contains("--load-info-json"));
		}
		let _ = std::fs::remove_dir_all(&dir);
	}
	// Without an info file: the link directly, a single call.
	let (tools, dir) = fake_tools("no-info", false);
	let (tx, _rx) = mpsc::channel(8);
	let frames =
		play_with_info(url, None, "Titre", &tools, false, &tx, &PlayOpts::default(), &notice_tx, Lang::En).await.unwrap();
	assert_eq!(frames, 2);
	assert_eq!(std::fs::read_to_string(dir.join("calls.log")).unwrap().lines().count(), 1);
	let _ = std::fs::remove_dir_all(&dir);
}

/// A track taken out of its playlist is skipped for good: the repeat modes do not bring it back,
/// and its later copies from the same playlist leave the queue.
#[tokio::test]
async fn disliked_track_is_not_played_again() {
	let mut p = new_player();
	p.loop_mode = LoopMode::Queue;
	playing_from(&mut p, "Un", "pl1");
	let copy = queued_from(&mut p, "Un", Some("pl1"));
	let other_playlist = queued_from(&mut p, "Un", Some("pl2"));
	let by_hand = queued(&mut p, "Un");
	let deux = queued_from(&mut p, "Deux", Some("pl1"));
	let (t, copies) = p.drop_current("Perceval").unwrap();
	assert_eq!((t.id, t.info.title.as_str(), copies), (1, "Un", 1));
	assert!(!p.queue.iter().any(|t| t.id == copy || t.id == 1));
	assert_eq!(p.current.as_ref().map(|t| t.id), Some(other_playlist));
	assert_eq!(queue_ids(&p), [by_hand, deux]);
	// Recorded like a skip, by whoever removed it.
	let e = p.finished.pop().unwrap();
	assert_eq!((e.title.as_str(), e.end.as_str(), e.secs), ("Un", "passe", 10));
	assert_eq!(e.skipped_by.as_deref(), Some("Perceval"));
	// A plain skip still goes back to the end of the queue.
	p.skip("Arthur");
	assert_eq!(queue_ids(&p), [deux, other_playlist]);

	// Repeating the track: the next one starts instead.
	let mut p = new_player();
	p.loop_mode = LoopMode::Track;
	playing_from(&mut p, "Un", "pl1");
	let deux = queued_from(&mut p, "Deux", Some("pl1"));
	p.drop_current("Perceval").unwrap();
	assert_eq!(p.current.as_ref().map(|t| t.id), Some(deux));
	assert!(p.queue.is_empty());
	// Last track: playback ends.
	p.loop_mode = LoopMode::Queue;
	p.drop_current("Perceval").unwrap();
	assert!(p.current.is_none() && p.queue.is_empty());
	assert!(p.drop_current("Perceval").is_none(), "nothing playing");
}

#[tokio::test]
async fn disliked_track_refused_during_blind_test() {
	let mut p = new_player();
	playing_from(&mut p, "Un", "pl1");
	queued_from(&mut p, "Un", Some("pl1"));
	p.begin_blind();
	assert!(p.drop_current("Perceval").is_none());
	let stash = p.stash().unwrap();
	assert_eq!((stash.current.as_ref().map(|t| t.id), stash.queue.len()), (Some(1), 1));
	assert!(p.finished.is_empty());
}

/// One identity connected twice (a computer and a phone, two nicknames) is credited once.
#[tokio::test]
async fn same_identity_connected_twice() {
	let mut p = new_player();
	playing(&mut p, "Arthur");
	let both = || vec![Who::new("Bob", Some("u-bob".into())), Who::new("Bob_phone", Some("u-bob".into())), "Invité".into()];
	p.note_listeners(both());
	p.stream.as_mut().unwrap().frames_played = 500;
	p.note_listeners(both());
	p.stream.as_mut().unwrap().frames_played = 1000;
	p.end_current(EndReason::Finished);
	let e = p.finished.pop().unwrap();
	assert_eq!(e.secs, 20);
	assert_eq!(e.heard.values().sum::<u64>(), 40, "20 s for Bob, 20 s for the guest: {:?}", e.heard);
	assert_eq!(e.heard.get("Invité"), Some(&20));
	assert_eq!(e.heard_uid.values().filter(|u| *u == "u-bob").count(), 1);
}
