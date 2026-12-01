use super::*;
use serde_json::json;

#[test]
fn links() {
	let id = "4uLU6hMCjMI75M1A2tKUQC";
	for s in [
		format!("https://open.spotify.com/track/{}", id),
		format!("https://open.spotify.com/intl-fr/track/{}?si=abcdef123", id),
		format!("open.spotify.com/embed/track/{}", id),
		format!("spotify:track:{}", id),
	] {
		assert_eq!(parse_link(&s), Some(Link { kind: Kind::Track, id: id.into() }), "{}", s);
	}
	assert_eq!(parse_link(&format!("https://open.spotify.com/playlist/{}?si=x", id)).unwrap().kind, Kind::Playlist);
	assert!(parse_link("https://www.youtube.com/watch?v=abc").is_none());
	assert!(is_short_link("https://spotify.link/AbCdEf"));
}

#[test]
fn embed_track() {
	let id = "4uLU6hMCjMI75M1A2tKUQC";
	let page = format!(
		r#"<html><script id="__NEXT_DATA__" type="application/json">{}</script></html>"#,
		json!({"props": {"pageProps": {"state": {"data": {"entity": {
			"type": "track", "name": "Never Gonna Give You Up", "duration": 213573,
			"artists": [{"name": "Rick Astley"}]
		}}}}}})
	);
	let r = parse_embed(&page, &Link { kind: Kind::Track, id: id.into() }, 10, Lang::Fr).unwrap();
	assert_eq!(r.tracks.len(), 1);
	assert_eq!(r.tracks[0].title, "Rick Astley - Never Gonna Give You Up");
	assert_eq!(r.tracks[0].duration, Some(214));
	assert_eq!(r.tracks[0].meta.as_ref().unwrap().artists, ["Rick Astley"]);
	match &r.tracks[0].source {
		Source::Search { query, duration, .. } => {
			assert_eq!(query, "Rick Astley - Never Gonna Give You Up");
			assert_eq!(*duration, Some(214));
		}
		_ => panic!(),
	}
}

#[test]
fn track_metadata() {
	let artists: Vec<String> = vec!["Daft Punk".into(), "Pharrell\u{a0}Williams".into(), " ".into()];
	let t = make_track(" Get Lucky ", &artists, Some(248_000), None).unwrap();
	assert_eq!(t.title, "Daft Punk, Pharrell Williams - Get Lucky");
	let meta = t.meta.unwrap();
	assert_eq!(meta.track.as_deref(), Some("Get Lucky"));
	assert_eq!(meta.artists, ["Daft Punk", "Pharrell Williams"]);
	assert_eq!(meta.channel, None);
	let alone = make_track("Titre", &[], None, None).unwrap();
	assert_eq!(alone.title, "Titre");
	assert!(make_track("  ", &artists, None, None).is_none());
	// Lists given as one string: commas, "The" rejoining, ambiguous lists.
	assert_eq!(split_artists("Artiste\u{a0}A, Artiste B"), ["Artiste A", "Artiste B"]);
	assert_eq!(split_artists("Tyler, The Creator"), ["Tyler, The Creator"]);
	assert_eq!(split_artists("Earth, Wind & Fire"), ["Earth, Wind & Fire"]);
	assert_eq!(split_artists("Niska, Booba & Ninho"), ["Niska, Booba & Ninho"]);
	assert_eq!(split_artists("Simon & Garfunkel"), ["Simon & Garfunkel"]);
}

#[test]
fn embed_playlist() {
	let entity = json!({
		"type": "playlist", "name": "Ma playlist",
		"trackList": [
			{"uri": "spotify:track:4uLU6hMCjMI75M1A2tKUQC", "title": "Titre 1", "subtitle": "Artiste\u{a0}A, Artiste B", "duration": 180000},
			{"uri": "spotify:track:5uLU6hMCjMI75M1A2tKUQC", "title": "Indispo", "subtitle": "X", "isPlayable": false},
			{"uri": "spotify:episode:30OKRjokggAXaSApwFBXln", "title": "Un épisode", "subtitle": "Podcast"},
			{"uri": "spotify:track:6uLU6hMCjMI75M1A2tKUQC", "title": "Titre 3", "subtitle": "C", "duration": 1000}
		]
	});
	let link = Link { kind: Kind::Playlist, id: "x".into() };
	let r = parse_entity(&entity, &link, 10, Lang::Fr).unwrap();
	assert_eq!(r.collection.as_deref(), Some("Ma playlist"));
	// Unplayable track and podcast episode are skipped.
	assert_eq!(r.tracks.len(), 2);
	assert_eq!(r.tracks[1].title, "C - Titre 3");
	assert_eq!(r.tracks[0].title, "Artiste A, Artiste B - Titre 1");
	assert_eq!(r.tracks[0].meta.as_ref().unwrap().artists, ["Artiste A", "Artiste B"]);
	assert_eq!(r.tracks[0].meta.as_ref().unwrap().track.as_deref(), Some("Titre 1"));
	assert_eq!(r.tracks[0].link.as_deref(), Some("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC"));
	let r = parse_entity(&entity, &link, 1, Lang::Fr).unwrap();
	assert_eq!(r.tracks.len(), 1);
	assert!(r.truncated);
}

#[test]
fn embed_album_truncated_at_100() {
	// An album's embed page also stops at 100 tracks.
	let list: Vec<Value> = (0..EMBED_LIMIT)
		.map(|i| json!({"uri": "spotify:track:4uLU6hMCjMI75M1A2tKUQC", "title": format!("T{}", i), "subtitle": "A"}))
		.collect();
	let entity = json!({"type": "album", "name": "Coffret", "trackList": list});
	let r = parse_entity(&entity, &Link { kind: Kind::Album, id: "x".into() }, 300, Lang::Fr).unwrap();
	assert_eq!(r.tracks.len(), 100);
	assert!(r.truncated);
}

#[test]
fn visitor_token_from_embed() {
	let html = include_str!("testdata/embed_playlist.html");
	let (token, exp) = visitor::token_from_html(html).unwrap();
	assert_eq!(token, "BQ_faux_jeton_visiteur_pour_les_tests_0123456789");
	assert_eq!(exp, Some(1_796_064_401_840));
	// The same page still gives the name and the first tracks.
	let r = parse_embed(html, &Link { kind: Kind::Playlist, id: "37i9dQZF1DX4UtSsGT1Sbe".into() }, 300, Lang::Fr).unwrap();
	assert_eq!(r.collection.as_deref(), Some("All Out 80s"));
	assert_eq!(r.tracks.len(), 3);
	assert!(!r.truncated);
	// Unknown structure: the token is still found as is in the page.
	let other = r#"<script>{"x":{"accessToken":"BQ_autre_faux_jeton_de_test_42","accessTokenExpirationTimestampMs":1700000000000}}</script>"#;
	assert_eq!(visitor::token_from_html(other), Some(("BQ_autre_faux_jeton_de_test_42".into(), Some(1_700_000_000_000))));
	assert_eq!(visitor::token_from_html("<html></html>"), None);
	let empty = r#"<script id="__NEXT_DATA__" type="application/json">{"props":{"pageProps":{"state":{"settings":{"session":{"accessToken":""}}}}}}</script>"#;
	assert_eq!(visitor::token_from_html(empty), None);
}

#[test]
fn visitor_playlist_page() {
	let v: Value = serde_json::from_str(include_str!("testdata/pathfinder_playlist.json")).unwrap();
	let page = visitor::parse_page(&v, visitor::Op::Playlist, Lang::Fr).unwrap();
	assert_eq!(page.name.as_deref(), Some("All Out 80s"));
	assert_eq!(page.total, Some(150));
	assert_eq!(page.offset, Some(100));
	// Seven items: unplayable track, episode and removed track skipped, local file kept.
	assert_eq!(page.items, 7);
	let titles: Vec<&str> = page.tracks.iter().map(|t| t.title.as_str()).collect();
	assert_eq!(
		titles,
		[
			"Luther Vandross - Never Too Much",
			"The Human League - Don't You Want Me",
			"Titre local",
			"The Romantics - Talking In Your Sleep (2023 Remaster)"
		]
	);
	assert_eq!(page.tracks[2].link, None);
	let t = &page.tracks[0];
	assert_eq!(t.duration, Some(230));
	assert_eq!(t.link.as_deref(), Some("https://open.spotify.com/track/3nFJbZCHP4d9vduKjJLdBL"));
	let meta = t.meta.as_ref().unwrap();
	assert_eq!(meta.track.as_deref(), Some("Never Too Much"));
	assert_eq!(meta.artists, ["Luther Vandross"]);
	match &t.source {
		Source::Search { query, duration, isrc } => {
			assert_eq!(query, "Luther Vandross - Never Too Much");
			assert_eq!(*duration, Some(230));
			assert_eq!(*isrc, None);
		}
		_ => panic!(),
	}

	let missing = json!({"data": {"playlistV2": {"__typename": "NotFound", "message": "x"}}});
	assert_eq!(
		visitor::parse_page(&missing, visitor::Op::Playlist, Lang::Fr).unwrap_err(),
		"cette playlist Spotify n'existe pas ou est privée."
	);
	assert_eq!(
		visitor::parse_page(&missing, visitor::Op::Playlist, Lang::En).unwrap_err(),
		"this Spotify playlist does not exist or is private."
	);
}

/// English errors of the public pages and the web player reader.
#[test]
fn english_errors() {
	use crate::i18n::tests::assert_english;
	let link = Link { kind: Kind::Playlist, id: "37i9dQZF1DX4UtSsGT1Sbe".into() };
	let album = json!({"data": {"albumUnion": {"__typename": "NotFound"}}});
	let odd = json!({"data": {"playlistV2": {"__typename": "Podcast"}}});
	let empty = json!({"data": {"playlistV2": {"__typename": "Playlist"}}});
	let texts = [
		parse_embed("<html></html>", &link, 10, Lang::En).unwrap_err(),
		parse_embed(r#"<script id="__NEXT_DATA__">{"props": {}}</script>"#, &link, 10, Lang::En).unwrap_err(),
		parse_entity(&json!({"name": "x"}), &link, 10, Lang::En).unwrap_err(),
		parse_entity(&json!({"name": ""}), &Link { kind: Kind::Track, id: "x".into() }, 10, Lang::En).unwrap_err(),
		visitor::parse_page(&json!({}), visitor::Op::Playlist, Lang::En).unwrap_err(),
		visitor::parse_page(&album, visitor::Op::Album, Lang::En).unwrap_err(),
		visitor::parse_page(&odd, visitor::Op::Playlist, Lang::En).unwrap_err(),
		visitor::parse_page(&empty, visitor::Op::Playlist, Lang::En).unwrap_err(),
		embed::answered(reqwest::StatusCode::BAD_GATEWAY, Lang::En),
		embed::unreadable("eof", Lang::En),
	];
	for t in &texts {
		assert_english(t);
	}
	assert_eq!(texts[0], "unexpected Spotify page format (__NEXT_DATA__ missing).");
	assert_eq!(
		parse_embed("<html></html>", &link, 10, Lang::Fr).unwrap_err(),
		"format de page Spotify inattendu (__NEXT_DATA__ absent)."
	);
	assert_eq!(embed::answered(reqwest::StatusCode::BAD_GATEWAY, Lang::Fr), "Spotify a répondu 502 Bad Gateway");
}

#[tokio::test]
async fn podcasts_refused() {
	let http = reqwest::Client::new();
	let cfg = Config::default();
	let show = Link { kind: Kind::Show, id: "x".into() };
	assert_eq!(resolve(&show, &cfg, &http, Lang::En).await.unwrap_err(), "Spotify podcasts are not supported.");
	assert_eq!(resolve(&show, &cfg, &http, Lang::Fr).await.unwrap_err(), "les podcasts Spotify ne sont pas pris en charge.");
}

#[test]
fn visitor_restricted_and_local() {
	let v = json!({"data": {"playlistV2": {"__typename": "Playlist", "name": "Mélange", "content": {
	"totalCount": 3, "pagingInfo": {"offset": 0, "limit": 100}, "items": [
		{"itemV2": {"__typename": "TrackResponseWrapper", "data": {"__typename": "Track",
			"uri": "spotify:track:3nFJbZCHP4d9vduKjJLdBL", "name": "Bloqué ici",
			"artists": {"items": [{"profile": {"name": "Artiste"}}]},
			"trackDuration": {"totalMilliseconds": 200000},
			"playability": {"playable": false, "reason": "COUNTRY_RESTRICTED"}}}},
		{"itemV2": {"__typename": "LocalTrackResponseWrapper", "data": {"__typename": "LocalTrack",
			"uri": "spotify:local:Juice+WRLD:4:No+Hook:140", "name": "No Hook", "artistName": "Juice WRLD",
			"albumName": "4", "localTrackDuration": {"totalMilliseconds": 140000}}}},
		{"itemV2": {"__typename": "TrackResponseWrapper", "data": {"__typename": "Track",
			"uri": "spotify:track:4uLU6hMCjMI75M1A2tKUQC", "name": "Retiré",
			"artists": {"items": []}, "playability": {"playable": false, "reason": "NOT_AVAILABLE"}}}}
	]}}}});
	let page = visitor::parse_page(&v, visitor::Op::Playlist, Lang::Fr).unwrap();
	assert_eq!((page.offset, page.total, page.items), (Some(0), Some(3), 3));
	let titles: Vec<&str> = page.tracks.iter().map(|t| t.title.as_str()).collect();
	assert_eq!(titles, ["Artiste - Bloqué ici", "Juice WRLD - No Hook"]);
	let local = &page.tracks[1];
	assert_eq!(local.duration, Some(140));
	assert_eq!(local.link, None);
	assert_eq!(local.meta.as_ref().unwrap().artists, ["Juice WRLD"]);
}

#[test]
fn visitor_page_budget() {
	// One page per 100 tracks, plus a margin for skipped items.
	assert_eq!(visitor::page_budget(100), 2);
	assert_eq!(visitor::page_budget(300), 5);
	assert_eq!(visitor::page_budget(5000), 76);
	assert_eq!(visitor::page_budget(0), 2);
}

#[test]
fn visitor_album_page() {
	let v = json!({"data": {"albumUnion": {"__typename": "Album", "name": "Coffret", "tracksV2": {"totalCount": 150, "items": [
		{"uid": "a", "track": {"uri": "spotify:track:3nFJbZCHP4d9vduKjJLdBL", "name": "Concerto",
			"artists": {"items": [{"profile": {"name": "Orchestre"}}, {"profile": {"name": "Chef\u{a0}X"}}]},
			"duration": {"totalMilliseconds": 600000}, "playability": {"playable": true}}},
		{"uid": "b", "track": {"uri": "spotify:track:4uLU6hMCjMI75M1A2tKUQC", "name": "Retiré",
			"artists": {"items": []}, "playability": {"playable": false}}}
	]}}}});
	let page = visitor::parse_page(&v, visitor::Op::Album, Lang::Fr).unwrap();
	assert_eq!(page.name.as_deref(), Some("Coffret"));
	assert_eq!((page.total, page.items, page.tracks.len()), (Some(150), 2, 1));
	assert_eq!(page.tracks[0].title, "Orchestre, Chef X - Concerto");
	assert_eq!(page.tracks[0].meta.as_ref().unwrap().artists, ["Orchestre", "Chef X"]);
	assert_eq!(page.tracks[0].duration, Some(600));
}

/// Page of `n` playable tracks, numbered from `from`.
fn fake_page(from: usize, n: usize, total: Option<usize>) -> visitor::Page {
	visitor::Page {
		name: Some("Longue".into()),
		offset: None,
		total,
		items: n,
		tracks: (from..from + n).filter_map(|i| make_track(&format!("T{}", i), &["A".into()], None, None)).collect(),
	}
}

#[test]
fn visitor_collect_pages() {
	// 250 tracks, everything is read.
	let mut c = visitor::Collect::default();
	assert!(c.add(fake_page(0, 100, Some(250)), 300));
	assert!(c.add(fake_page(100, 100, Some(250)), 300));
	assert!(!c.add(fake_page(200, 50, Some(250)), 300));
	let r = c.finish(300);
	assert_eq!(r.tracks.len(), 250);
	assert_eq!(r.collection.as_deref(), Some("Longue"));
	assert!(!r.truncated);

	// 499 tracks for at most 150: stops after the second page, list truncated.
	let mut c = visitor::Collect::default();
	assert!(c.add(fake_page(0, 100, Some(499)), 150));
	assert!(!c.add(fake_page(100, 100, Some(499)), 150));
	assert_eq!(c.offset, 200);
	let r = c.finish(150);
	assert_eq!(r.tracks.len(), 150);
	assert_eq!(r.tracks[149].title, "A - T149");
	assert!(r.truncated);

	// Exactly the maximum: nothing is missing.
	let mut c = visitor::Collect::default();
	assert!(!c.add(fake_page(0, 100, Some(100)), 100));
	assert!(!c.finish(100).truncated);

	// Skipped items on the page: the offset still advances by 100.
	let mut c = visitor::Collect::default();
	let mut p = fake_page(0, 97, Some(150));
	p.items = 100;
	assert!(c.add(p, 300));
	assert_eq!(c.offset, 100);

	// Empty page: stop, even if the reported total is larger.
	let mut c = visitor::Collect::default();
	assert!(!c.add(fake_page(0, 0, Some(10)), 300));
	assert!(c.finish(300).truncated);
}

#[test]
fn visitor_hash_from_script() {
	let js = concat!(
		r#"var x=1;let fg=new aX.l("fetchPlaylist","query","21ea11a6ac75a5f3e01fd365d29c18e0a4a8b7dc09f89bbb5d73910190c6acaf",null),"#,
		r#"fv=new aX.l("fetchPlaylistMetadata","query","aaaa11a6ac75a5f3e01fd365d29c18e0a4a8b7dc09f89bbb5d73910190c6acaf",null);"#,
		r#"let n=new i.l("getAlbum","query","0b6ce3511e1b02e4a40fa95440f992acbe85080eb308af9194322d708fc1914f",null);"#
	);
	assert_eq!(
		visitor::hash_from_script(js, visitor::Op::Playlist).as_deref(),
		Some("21ea11a6ac75a5f3e01fd365d29c18e0a4a8b7dc09f89bbb5d73910190c6acaf")
	);
	assert_eq!(
		visitor::hash_from_script(js, visitor::Op::Album).as_deref(),
		Some("0b6ce3511e1b02e4a40fa95440f992acbe85080eb308af9194322d708fc1914f")
	);
	assert_eq!(visitor::hash_from_script("fetchPlaylist query", visitor::Op::Playlist), None);
	assert_eq!(visitor::Op::Playlist.name(), "fetchPlaylist");

	let home = concat!(
		r#"<script src="https://open.spotifycdn.com/cdn/build/web-player/vendor~web-player.4ac0a26d.js"></script>"#,
		r#"<script src="https://open.spotifycdn.com/cdn/build/web-player/web-player.613fd32c.js"></script>"#
	);
	assert_eq!(
		visitor::script_url(home).as_deref(),
		Some("https://open.spotifycdn.com/cdn/build/web-player/web-player.613fd32c.js")
	);
	assert!(visitor::is_hash_error(r#"{"errors":[{"message":"PersistedQueryNotFound"}]}"#));
	assert!(visitor::is_hash_error("\"Invalid query hash\""));
	assert!(!visitor::is_hash_error(r#"{"error":{"status":401,"message":"Missing/invalid/expired access token"}}"#));
}

/// Live retries (network): rejected token, then outdated hash found again in the web player.
#[tokio::test]
#[ignore = "needs network access to Spotify"]
async fn spotify_live_recovery() {
	let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().unwrap();
	let link = parse_link("spotify:playlist:37i9dQZF1DX4UtSsGT1Sbe").unwrap();
	visitor::force(visitor::Op::Playlist, &"1".repeat(64), "BQ_faux_jeton_refuse").await;
	let html = embed_page(&link, &http, false, Lang::Fr).await.unwrap();
	let r = visitor::fetch(&link, &http, 5000, &html, Lang::Fr).await.unwrap();
	println!("after retries: {} tracks, incomplete: {}", r.tracks.len(), r.truncated);
	// The playlist is edited by Spotify: only check that more than one page (100 tracks) came back.
	assert!(r.tracks.len() > 100, "{} tracks", r.tracks.len());
}

/// Live read of long playlists (network): `cargo test -- --ignored spotify_live`.
#[tokio::test]
#[ignore = "needs network access to Spotify"]
async fn spotify_live() {
	let http = reqwest::Client::builder().timeout(Duration::from_secs(20)).build().unwrap();
	let mut cfg = Config::default();
	cfg.bot.max_playlist = 5000;
	let ids = std::env::var("SPOTIFY_LIVE").unwrap_or_else(|_| {
		"playlist:37i9dQZF1DX4UtSsGT1Sbe playlist:37i9dQZF1DXbTxeAdrVG2l playlist:37i9dQZF1DX4o1oenSJRJd album:4WINmnPu0C67ZlyD3RM9JQ".into()
	});
	for id in ids.split_whitespace() {
		let link = parse_link(&format!("spotify:{}", id)).unwrap();
		let t = Instant::now();
		let r = resolve(&link, &cfg, &http, Lang::Fr).await.unwrap();
		println!(
			"{} \"{}\": {} tracks in {:.1} s, incomplete: {}\n  first: {}\n  last: {}",
			id,
			r.collection.as_deref().unwrap_or("?"),
			r.tracks.len(),
			t.elapsed().as_secs_f32(),
			r.truncated,
			r.tracks.first().map(|t| t.title.as_str()).unwrap_or("-"),
			r.tracks.last().map(|t| t.title.as_str()).unwrap_or("-"),
		);
	}
}
