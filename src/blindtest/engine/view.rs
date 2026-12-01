//! What the dashboard shows of a game: serialisable views built from the engine state.

use super::*;

#[derive(Debug, Clone, Serialize)]
pub struct PlaylistRef {
	pub id: String,
	pub name: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SettingsView {
	pub rounds: u32,
	pub round_secs: u64,
	pub reveal_secs: u64,
	pub lobby_secs: u64,
	pub playlists: Vec<PlaylistRef>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SlotView {
	pub kind: Kind,
	pub index: u8,
	/// Only if the viewer found it, or during the reveal.
	pub label: Option<String>,
	pub found_by_me: bool,
	pub finders: usize,
	pub my_points: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct PlayerView {
	pub id: String,
	pub name: String,
	pub score: u32,
	pub rank: u32,
	pub round_points: u32,
	pub round_found: Vec<Kind>,
	pub rounds_played: u32,
	pub active: bool,
	pub is_me: bool,
	pub is_launcher: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeedItem {
	pub t: u64,
	pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct FindView {
	pub player_id: String,
	pub name: String,
	pub kind: Kind,
	pub index: u8,
	pub points: u32,
	pub rank: u32,
	pub ms: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct RevealView {
	pub round: u32,
	pub title: String,
	pub artist: Option<String>,
	pub feats: Vec<String>,
	pub playlist: String,
	pub link: Option<String>,
	pub skipped_by: Option<String>,
	pub finds: Vec<FindView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StandingView {
	pub id: String,
	pub name: String,
	pub score: u32,
	pub rank: u32,
	pub titles: u32,
	pub artists: u32,
	pub feats: u32,
	pub rounds_played: u32,
	pub is_me: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct FinalView {
	pub game_id: String,
	pub ended_at: u64,
	pub aborted: bool,
	pub reason: Option<String>,
	pub rounds_played: u32,
	pub standings: Vec<StandingView>,
	pub rounds: Vec<RevealView>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MeView {
	pub id: String,
	pub name: String,
	pub score: u32,
	pub rank: Option<u32>,
}

/// Game state as seen by one person (`GET /api/blindtest`).
#[derive(Debug, Clone, Serialize)]
pub struct View {
	pub phase: &'static str,
	pub server_now: u64,
	pub game_id: Option<String>,
	pub settings: Option<SettingsView>,
	pub round: u32,
	pub phase_started_at: Option<u64>,
	pub phase_ends_at: Option<u64>,
	pub first_ready: bool,
	pub launcher: Option<String>,
	pub can_control: bool,
	pub skip_available_at: Option<u64>,
	pub can_play: bool,
	pub me: Option<MeView>,
	pub suggested_name: String,
	pub slots: Vec<SlotView>,
	pub players: Vec<PlayerView>,
	pub feed: Vec<FeedItem>,
	pub reveal: Option<RevealView>,
	pub previous_reveal: Option<RevealView>,
	pub last_result: Option<FinalView>,
	pub message: Option<String>,
}

impl Engine {
	pub(super) fn view(&self, v: &Viewer, now: Instant, wall: u64, l: Lang) -> View {
		let mut out = View {
			phase: "idle",
			server_now: wall,
			game_id: None,
			settings: None,
			round: 0,
			phase_started_at: None,
			phase_ends_at: None,
			first_ready: false,
			launcher: None,
			can_control: false,
			skip_available_at: None,
			can_play: v.can_play,
			me: None,
			suggested_name: v.suggested_name.clone(),
			slots: Vec::new(),
			players: Vec::new(),
			feed: Vec::new(),
			reveal: None,
			previous_reveal: None,
			last_result: None,
			message: None,
		};
		let Some(g) = &self.game else {
			if let Some(last) = &self.last {
				out.phase = "finished";
				let mut view = last.view.clone();
				for (s, k) in view.standings.iter_mut().zip(&last.keys) {
					s.is_me = *k == v.key;
				}
				out.game_id = Some(view.game_id.clone());
				out.message = view.reason.clone();
				out.round = view.rounds_played;
				out.last_result = Some(view);
			}
			return out;
		};
		let in_channel = &self.in_channel;
		let s = &g.settings;
		out.phase = g.phase.name();
		out.game_id = Some(format!("{:08x}", g.id));
		out.settings = Some(SettingsView {
			rounds: s.rounds,
			round_secs: s.round_secs,
			reveal_secs: s.reveal_secs,
			lobby_secs: s.lobby_secs,
			playlists: s.playlists.iter().map(|(id, name)| PlaylistRef { id: id.clone(), name: name.clone() }).collect(),
		});
		out.round = g.phase.round();
		out.phase_started_at = Some(wall_of(g.phase_since, now, wall));
		out.phase_ends_at = g.phase.ends().map(|t| wall_of(t, now, wall));
		out.first_ready = g.front_ready();
		out.launcher = Some(g.launcher.name.clone());
		out.can_control = v.can_play && g.may_control(&v.key, v.is_admin, v.is_owner, now, in_channel);
		out.message = g.launcher_gone.then(|| msg_launcher_gone(l).to_string());
		let me = g.player_index(&v.key);
		let order = standings_order(&g.players);
		if let Phase::Round { started, .. } = g.phase {
			let interrupted = g.current.as_ref().is_some_and(|c| c.interrupted);
			let at = started + SKIP_DELAY;
			if !v.is_owner && !interrupted && at > now {
				out.skip_available_at = Some(wall_of(at, now, wall));
			}
		}
		if let Some(i) = me {
			let p = &g.players[i];
			let rank = order.iter().find(|(j, _)| *j == i).map(|(_, r)| *r);
			out.me = Some(MeView { id: p.id.clone(), name: p.name.clone(), score: p.score, rank });
		}
		let revealing = matches!(g.phase, Phase::Reveal { .. });
		let cur = g.current.as_ref().filter(|_| matches!(g.phase, Phase::Round { .. } | Phase::Reveal { .. }));
		if let Some(cur) = cur {
			out.slots = cur
				.targets
				.iter()
				.enumerate()
				.map(|(t, target)| {
					let mine = me.and_then(|i| cur.finds.iter().find(|f| f.player == i && f.target == t));
					SlotView {
						kind: target.kind,
						index: target.index,
						label: (mine.is_some() || revealing).then(|| target.display.clone()),
						found_by_me: mine.is_some(),
						finders: cur.finds.iter().filter(|f| f.target == t).count(),
						my_points: mine.map_or(0, |f| f.points),
					}
				})
				.collect();
		}
		out.players = order
			.iter()
			.map(|&(i, rank)| {
				let p = &g.players[i];
				let mine: Vec<&Find> = cur.map(|c| c.finds.iter().filter(|f| f.player == i).collect()).unwrap_or_default();
				PlayerView {
					id: p.id.clone(),
					name: p.name.clone(),
					score: p.score,
					rank,
					round_points: mine.iter().map(|f| f.points).sum(),
					round_found: mine.iter().filter_map(|f| cur.map(|c| c.targets[f.target].kind)).collect(),
					rounds_played: p.rounds_played,
					active: g.is_active(p, now, in_channel),
					is_me: Some(i) == me,
					is_launcher: p.key == g.launcher.key,
				}
			})
			.collect();
		out.feed = g.feed.iter().cloned().collect();
		if revealing {
			out.reveal = g.history.last().cloned();
		}
		if matches!(g.phase, Phase::Countdown { .. } | Phase::Loading { .. }) {
			out.previous_reveal = g.history.last().cloned();
		}
		out
	}
}
