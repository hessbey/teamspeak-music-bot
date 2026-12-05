//! Decoding pipeline: yt-dlp and ffmpeg subprocesses turning a link into 20 ms PCM frames.

use super::*;

pub(super) const LOUDNORM: &str = "loudnorm=I=-16:TP=-1.5:LRA=11";

/// ffmpeg arguments: input (pipe, or direct link for `Cut::Seek`), filters, PCM output.
pub(super) fn ffmpeg_args(normalize: bool, cut: Option<&Cut>) -> Vec<String> {
	let mut args: Vec<String> = ["-hide_banner", "-loglevel", "error"].iter().map(|s| s.to_string()).collect();
	match cut {
		Some(Cut::Seek { start, direct_url }) => {
			args.extend(["-reconnect", "1", "-reconnect_delay_max", "5", "-ss"].iter().map(|s| s.to_string()));
			args.push(start.to_string());
			args.push("-i".into());
			args.push(direct_url.clone());
		}
		_ => args.extend(["-i", "pipe:0"].iter().map(|s| s.to_string())),
	}
	args.extend(["-vn", "-sn", "-dn"].iter().map(|s| s.to_string()));
	// A leading `asetpts` neutralises inputs whose timestamps do not start at 0.
	let mut filters: Vec<String> = Vec::new();
	match cut {
		Some(Cut::Excerpt { start, secs }) => {
			filters.push(format!("asetpts=PTS-STARTPTS,atrim=start={}:duration={},asetpts=PTS-STARTPTS", start, secs))
		}
		Some(Cut::Resume { start }) => filters.push(format!("asetpts=PTS-STARTPTS,atrim=start={},asetpts=PTS-STARTPTS", start)),
		_ => {}
	}
	// Normalisation before the fade-in (otherwise it would boost the attenuated start).
	if normalize {
		filters.push(LOUDNORM.to_string());
	}
	if let Some(Cut::Excerpt { .. }) = cut {
		filters.push("afade=t=in:st=0:d=0.5".to_string());
	}
	if !filters.is_empty() {
		args.push("-af".into());
		args.push(filters.join(","));
	}
	// Duration as an output option: ffmpeg stops and closes its input even if `atrim` does not
	// propagate the end of the stream.
	if let Some(Cut::Excerpt { secs, .. }) = cut {
		args.push("-t".into());
		args.push(secs.to_string());
	}
	args.extend(["-f", "s16le", "-acodec", "pcm_s16le", "-ar", "48000", "-ac", "2", "pipe:1"].iter().map(|s| s.to_string()));
	args
}

/// Resumes a track interrupted by a blind test at `start` seconds (0 = no cut).
#[allow(clippy::too_many_arguments)]
pub(super) async fn decode_resume(
	info: TrackInfo,
	resolved: Option<String>,
	start: u64,
	tools: &ToolsConfig,
	normalize: bool,
	tx: mpsc::Sender<Frame>,
	notice_tx: &mpsc::UnboundedSender<Notice>,
	stream_id: u64,
	lang: Lang,
) -> Result<u64, String> {
	let cut = (start > 0).then_some(Cut::Resume { start });
	let target = resume_target(resolved.as_deref(), &info.source);
	// 1. HTTP seeking on the direct link; if that yields nothing, cut after decoding.
	if let Some(url) = target.as_deref().filter(|u| wants_seek(start, u)) {
		match seek_link(tools, url, lang).await {
			Ok(direct_url) => {
				let opts = PlayOpts { cut: Some(Cut::Seek { start, direct_url }), ..PlayOpts::default() };
				match play_url(url, &info.title, tools, normalize, &tx, &opts, notice_tx, lang).await {
					Ok(frames) => return Ok(frames),
					Err(e) => tracing::debug!("Resume by seeking failed ({}), cutting after decoding", e),
				}
			}
			Err(e) => tracing::debug!("Direct link unavailable ({}), cutting after decoding", e),
		}
	}
	// 2. Link already played (a searched track might land on another video).
	if let Some(url) = &resolved {
		let opts = PlayOpts { cut: cut.clone(), ..PlayOpts::default() };
		match play_link(url, &info.title, tools, normalize, &tx, &opts, notice_tx, lang).await {
			Ok(frames) => return Ok(frames),
			Err(e) => tracing::warn!("Could not resume \"{}\" from the already played link: {}", info.title, e),
		}
	}
	// 3. Original source, with the usual SoundCloud fallback.
	decode(info, tools, normalize, tx, cut, notice_tx, stream_id, lang).await
}

/// Plays a track and sends the PCM frames into `tx`. Returns the number of frames, or the reason
/// of the failure in `lang` (the bot language).
#[allow(clippy::too_many_arguments)]
pub(super) async fn decode(
	info: TrackInfo,
	tools: &ToolsConfig,
	normalize: bool,
	tx: mpsc::Sender<Frame>,
	cut: Option<Cut>,
	notice_tx: &mpsc::UnboundedSender<Notice>,
	stream_id: u64,
	lang: Lang,
) -> Result<u64, String> {
	let opts = PlayOpts { cut, ..PlayOpts::default() };
	let query = match &info.source {
		Source::Search { query, .. } => query.clone(),
		Source::Url(_) => info.title.clone(),
	};
	let direct_other_site = matches!(&info.source, Source::Url(u) if !resolve::is_youtube_url(u));

	// 1. YouTube (or the link's site), unless YouTube is currently blocking this server.
	if direct_other_site || !tools.soundcloud_fallback || !resolve::youtube_blocked() {
		let url = match &info.source {
			Source::Url(u) => Ok(u.clone()),
			Source::Search { query, duration, isrc } => find_search(tools, query, *duration, isrc.as_deref(), lang).await,
		};
		let err = match url {
			Ok(url) => {
				if matches!(info.source, Source::Search { .. }) {
					let _ = notice_tx.send(Notice::Resolved { stream_id, url: url.clone() });
				}
				match play_link(&url, &info.title, tools, normalize, &tx, &opts, notice_tx, lang).await {
					Ok(frames) => return Ok(frames),
					Err(e) => e,
				}
			}
			Err(e) => e,
		};
		if direct_other_site || !resolve::is_bot_check(&err) {
			return Err(err);
		}
		resolve::mark_youtube_blocked();
		if !tools.soundcloud_fallback {
			return Err(err);
		}
	}

	// 2. YouTube blocks the server: same track searched on SoundCloud.
	let sc_query = resolve::soundcloud_query(&query);
	let url = resolve::search_best(tools, "scsearch5", &sc_query, info.duration, lang).await.map_err(|e| {
		tr!(lang,
			en: format!("YouTube blocks the server and SoundCloud found nothing ({})", e),
			fr: format!("YouTube bloque le serveur et SoundCloud n'a rien donné ({})", e),
		)
	})?;
	tracing::info!("\"{}\" played via SoundCloud", info.title);
	let _ = notice_tx.send(Notice::Resolved { stream_id, url: url.clone() });
	play_url(&url, &info.title, tools, normalize, &tx, &opts, notice_tx, lang).await
}

/// Link to play for a track searched at playback time: the one already chosen when the track was
/// prepared ahead of its turn, otherwise the search itself (`resolve::find_track`).
async fn find_search(
	tools: &ToolsConfig,
	query: &str,
	duration: Option<u64>,
	isrc: Option<&str>,
	lang: Lang,
) -> Result<String, String> {
	let key = info_cache::search_key(query, duration, isrc);
	if let Some(url) = info_cache::choice(&key) {
		return Ok(url);
	}
	let url = resolve::find_track(tools, query, duration, isrc, lang).await?;
	info_cache::save_choice(&key, &url, tools);
	Ok(url)
}

/// Direct link for seeking: from the info already extracted when there is one (no request to the
/// site), otherwise from a new extraction.
async fn seek_link(tools: &ToolsConfig, url: &str, lang: Lang) -> Result<String, String> {
	if let Some(path) = info_cache::lookup(url) {
		match resolve::direct_url_from_info(tools, &path, lang).await {
			Ok(direct) => return Ok(direct),
			Err(e) => {
				tracing::debug!("Saved stream info of {} gave no direct link ({}), extracting it again", url, e);
				info_cache::forget(url);
			}
		}
	}
	resolve::direct_url(tools, url, lang).await
}

/// Plays a link (`play_url`), first from the stream info already extracted for it when there is
/// some (`info_cache`): playback then starts without extracting the page again.
#[allow(clippy::too_many_arguments)]
async fn play_link(
	url: &str,
	title: &str,
	tools: &ToolsConfig,
	normalize: bool,
	tx: &mpsc::Sender<Frame>,
	opts: &PlayOpts,
	notice_tx: &mpsc::UnboundedSender<Notice>,
	lang: Lang,
) -> Result<u64, String> {
	let saved = if uses_saved_info(opts) { info_cache::lookup(url) } else { None };
	play_with_info(url, saved, title, tools, normalize, tx, opts, notice_tx, lang).await
}

/// A saved info file can be used: yt-dlp downloads the stream (ffmpeg reads the direct link
/// itself for `Cut::Seek`) and no file was given already.
pub(super) fn uses_saved_info(opts: &PlayOpts) -> bool {
	opts.info_json.is_none() && !matches!(opts.cut, Some(Cut::Seek { .. }))
}

/// Plays `url` from the info file `saved` if there is one. If that gives no sound (links expired
/// or refused), the file is forgotten and the link is extracted and played as usual.
#[allow(clippy::too_many_arguments)]
pub(super) async fn play_with_info(
	url: &str,
	saved: Option<PathBuf>,
	title: &str,
	tools: &ToolsConfig,
	normalize: bool,
	tx: &mpsc::Sender<Frame>,
	opts: &PlayOpts,
	notice_tx: &mpsc::UnboundedSender<Notice>,
	lang: Lang,
) -> Result<u64, String> {
	if let Some(path) = saved {
		let from_info = PlayOpts { info_json: Some(path), ..opts.clone() };
		match play_url(url, title, tools, normalize, tx, &from_info, notice_tx, lang).await {
			Ok(frames) => return Ok(frames),
			Err(e) => {
				tracing::info!("Saved stream info of \"{}\" did not play ({}), extracting it again", title, e);
				info_cache::forget(url);
			}
		}
	}
	play_url(url, title, tools, normalize, tx, opts, notice_tx, lang).await
}

/// Prepares a queued track before its turn, so that its playback starts at once: the link of a
/// track searched at playback time is chosen, and the stream info of a YouTube link is extracted.
/// Errors are only logged: playback will try again and report them.
pub(super) async fn prepare(info: TrackInfo, tools: ToolsConfig, lang: Lang) {
	// YouTube blocks the server: playback goes through SoundCloud, or tries YouTube once itself.
	if resolve::youtube_blocked() {
		return;
	}
	let url = match &info.source {
		Source::Search { query, duration, isrc } => match find_search(&tools, query, *duration, isrc.as_deref(), lang).await {
			Ok(url) => url,
			Err(e) => return prepare_failed(&info.title, &e),
		},
		Source::Url(u) => u.clone(),
	};
	if !resolve::is_youtube_url(&url) || info_cache::lookup(&url).is_some() {
		return;
	}
	match resolve::video_details(&tools, &url, lang).await {
		Ok(json) => info_cache::save(&url, &json, &tools),
		Err(e) => prepare_failed(&info.title, &e),
	}
}

/// A track could not be prepared. If YouTube rejects the server, it is marked as blocked, as
/// playback does, so that the next tracks do not ask it again.
fn prepare_failed(title: &str, e: &str) {
	tracing::debug!("Could not prepare \"{}\": {}", title, e);
	if resolve::is_bot_check(e) {
		resolve::mark_youtube_blocked();
	}
}

/// Plays a link with yt-dlp + ffmpeg (or ffmpeg alone on a direct link, `Cut::Seek`) and sends
/// the PCM frames into `tx`. Returns the number of frames, or the reason of the failure in
/// `lang`.
#[allow(clippy::too_many_arguments)]
pub(super) async fn play_url(
	url: &str,
	title: &str,
	tools: &ToolsConfig,
	normalize: bool,
	tx: &mpsc::Sender<Frame>,
	opts: &PlayOpts,
	notice_tx: &mpsc::UnboundedSender<Notice>,
	lang: Lang,
) -> Result<u64, String> {
	if opts.quiet {
		tracing::debug!("Playing \"{}\" ({})", title, url);
	} else {
		tracing::info!("Playing \"{}\" ({})", title, url);
	}

	// With a direct link, ffmpeg reads the stream itself: no yt-dlp pipe.
	let (mut ytdlp, yt_err, ff_stdin) = if matches!(opts.cut, Some(Cut::Seek { .. })) {
		(None, None, Stdio::null())
	} else {
		let args = match &opts.info_json {
			Some(path) => resolve::info_json_stream_args(tools, path),
			None => resolve::stream_args(tools, url),
		};
		let mut child = Command::new(&tools.ytdlp)
			.args(args)
			.stdin(Stdio::null())
			.stdout(Stdio::piped())
			.stderr(Stdio::piped())
			.kill_on_drop(true)
			.spawn()
			.map_err(|e| cannot_start("yt-dlp", &tools.ytdlp, e, lang))?;
		let stdout: Stdio = child
			.stdout
			.take()
			.expect("stdout yt-dlp")
			.try_into()
			.map_err(|e| tr!(lang, en: format!("pipe error: {}", e), fr: format!("erreur de tube : {}", e)))?;
		let err = tokio::spawn(read_tail(child.stderr.take().expect("stderr yt-dlp")));
		(Some(child), Some(err), stdout)
	};

	let mut ffmpeg = Command::new(&tools.ffmpeg)
		.args(ffmpeg_args(normalize, opts.cut.as_ref()))
		.stdin(ff_stdin)
		.stdout(Stdio::piped())
		.stderr(Stdio::piped())
		.kill_on_drop(true)
		.spawn()
		.map_err(|e| cannot_start("ffmpeg", &tools.ffmpeg, e, lang))?;
	let ff_err = tokio::spawn(read_tail(ffmpeg.stderr.take().expect("stderr ffmpeg")));
	let mut pcm = ffmpeg.stdout.take().expect("stdout ffmpeg");

	let mut buf = vec![0u8; FRAME_BYTES];
	let mut frames = 0u64;
	loop {
		let n = read_full(&mut pcm, &mut buf)
			.await
			.map_err(|e| tr!(lang, en: format!("audio read error: {}", e), fr: format!("lecture audio : {}", e)))?;
		if n == 0 {
			break;
		}
		buf[n..].fill(0);
		let frame: Frame = buf.as_chunks::<2>().0.iter().map(|b| i16::from_le_bytes(*b)).collect();
		if tx.send(frame).await.is_err() {
			// The player no longer wants this track (skip/stop).
			return Ok(frames);
		}
		frames += 1;
		if let Some((stream_id, wanted)) = opts.ready {
			if frames == wanted {
				let _ = notice_tx.send(Notice::ExcerptReady { stream_id });
			}
		}
		if n < FRAME_BYTES {
			break;
		}
	}

	let yt_status = match ytdlp.as_mut() {
		Some(child) => {
			// Excerpt: ffmpeg is done, no need to wait for the download to finish.
			if matches!(opts.cut, Some(Cut::Excerpt { .. })) {
				let _ = child.start_kill();
			}
			child.wait().await.ok()
		}
		None => None,
	};
	let _ = ffmpeg.wait().await;
	if frames == 0 {
		let yt_msg = match yt_err {
			Some(h) => h.await.unwrap_or_default(),
			None => String::new(),
		};
		let ff_msg = ff_err.await.unwrap_or_default();
		let failed_yt = ytdlp.is_some() && yt_status.is_none_or(|s| !s.success());
		let msg = if failed_yt && !yt_msg.trim().is_empty() {
			resolve::ytdlp_error(&yt_msg, lang)
		} else if !ff_msg.trim().is_empty() {
			let detail = crate::text::truncate(ff_msg.lines().last().unwrap_or("").trim(), 300);
			tr!(lang, en: format!("ffmpeg: {}", detail), fr: format!("ffmpeg : {}", detail))
		} else {
			tr!(lang, en: "no sound received.", fr: "aucun son reçu.").to_string()
		};
		return Err(msg);
	}
	Ok(frames)
}

/// A tool (yt-dlp, ffmpeg) could not be started.
fn cannot_start(name: &str, path: &str, e: std::io::Error, lang: Lang) -> String {
	tr!(lang,
		en: format!("could not start {} ({}): {}", name, path, e),
		fr: format!("impossible de lancer {} ({}) : {}", name, path, e),
	)
}

/// Fills `buf` as much as possible; returns the number of bytes read (< len = end of stream).
async fn read_full<R: AsyncRead + Unpin>(r: &mut R, buf: &mut [u8]) -> std::io::Result<usize> {
	let mut filled = 0;
	while filled < buf.len() {
		let n = r.read(&mut buf[filled..]).await?;
		if n == 0 {
			break;
		}
		filled += n;
	}
	Ok(filled)
}

/// Keeps the last 16 KB of an error output.
async fn read_tail<R: AsyncRead + Unpin>(mut r: R) -> String {
	let mut tail: Vec<u8> = Vec::new();
	let mut buf = [0u8; 4096];
	while let Ok(n) = r.read(&mut buf).await {
		if n == 0 {
			break;
		}
		tail.extend_from_slice(&buf[..n]);
		if tail.len() > 16384 {
			tail.drain(..tail.len() - 16384);
		}
	}
	String::from_utf8_lossy(&tail).into_owned()
}
