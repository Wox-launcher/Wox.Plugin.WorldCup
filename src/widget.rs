use crate::{
    filter_matches, first_description, format_upcoming_time, is_finished, is_live, is_upcoming,
    now_unix_ms, score_text, sort_matches, team_display, translate_or, FifaLanguage,
    MatchStatusFilter, WorldCupLiveData, WorldCupMatch, WorldCupPlugin,
};
use std::collections::{HashMap, HashSet};
use wox_plugin::{
    Context, GetWidgetSnapshotsOption, GetWidgetSnapshotsResult, LogLevel, OpenUrlOption,
    PluginResult, RunWidgetActionOption, RunWidgetActionResult, WidgetAction, WidgetEmptyState,
    WidgetItem, WidgetReason, WidgetSnapshot, WidgetTextSpan, WidgetTextTone, WoxApi,
};

pub const MATCHES_WIDGET_ID: &str = "matches";
const MAX_ITEMS: usize = 12;

fn match_icon_str(m: &WorldCupMatch) -> &'static str {
    if is_finished(m) {
        "emoji:🟢"
    } else if is_live(m) {
        "emoji:🟡"
    } else {
        "emoji:🔴"
    }
}

fn match_subtitle(m: &WorldCupMatch) -> Option<String> {
    let group = first_description(&m.group_name);
    let stage = first_description(&m.stage_name);
    let primary = if !group.is_empty() {
        group
    } else if !stage.is_empty() {
        stage
    } else {
        m.stadium
            .as_ref()
            .map(|s| first_description(&s.name))
            .unwrap_or_default()
    };
    (!primary.is_empty()).then_some(primary)
}

fn encode_match_action(m: &WorldCupMatch) -> String {
    format!(
        "open/{}/{}/{}/{}",
        m.id_competition, m.id_season, m.id_stage, m.id_match
    )
}

fn decode_match_url(action_id: &str) -> Option<String> {
    let rest = action_id.strip_prefix("open/")?;
    let parts: Vec<&str> = rest.split('/').collect();
    if parts.len() != 4
        || parts.iter().any(|p| {
            p.is_empty()
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        })
    {
        return None;
    }
    Some(format!(
        "https://www.fifa.com/en/match-centre/match/{}/{}/{}/{}",
        parts[0], parts[1], parts[2], parts[3]
    ))
}

fn build_matches_card(
    instance_id: String,
    matches: &[WorldCupMatch],
    live_map: &HashMap<String, WorldCupLiveData>,
    language: FifaLanguage,
    now_ms: i64,
    open_label: &str,
) -> WidgetSnapshot {
    let mut items = Vec::new();
    let mut actions = Vec::new();
    let mut seen_ids = HashSet::new();

    for m in matches.iter().take(MAX_ITEMS) {
        if m.id_match.is_empty() || !seen_ids.insert(m.id_match.clone()) {
            continue;
        }
        let home = team_display(m.home.as_ref(), language);
        let away = team_display(m.away.as_ref(), language);
        let title = format!("{home} vs {away}");
        let live = live_map.get(&m.id_match);
        let score = score_text(m, live);

        let mut accessories = Vec::new();
        if !score.is_empty() {
            accessories.push(WidgetTextSpan {
                text: score,
                tone: Some(if is_live(m) {
                    WidgetTextTone::Positive
                } else {
                    WidgetTextTone::Neutral
                }),
                ..Default::default()
            });
        }
        if is_live(m) {
            let live_text = live
                .and_then(|l| l.match_time.clone())
                .or_else(|| m.match_time.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| "i18n:status_live".to_string());
            accessories.push(WidgetTextSpan {
                text: live_text,
                tone: Some(WidgetTextTone::Positive),
                ..Default::default()
            });
        } else if is_finished(m) {
            accessories.push(WidgetTextSpan {
                text: "i18n:status_finished".into(),
                ..Default::default()
            });
        } else if is_upcoming(m) {
            accessories.push(WidgetTextSpan {
                text: format_upcoming_time(&m.date, now_ms, language),
                ..Default::default()
            });
        } else {
            accessories.push(WidgetTextSpan {
                text: "i18n:status_tbd".into(),
                ..Default::default()
            });
        }

        let action_id = encode_match_action(m);
        actions.push(WidgetAction {
            id: action_id.clone(),
            title: open_label.replace("{title}", &title),
            toolbar_title: Some("i18n:action_open_fifa".into()),
            search_aliases: Some(vec![format!("Open {title}")]),
        });
        items.push(WidgetItem {
            id: m.id_match.clone(),
            title,
            subtitle: match_subtitle(m),
            icon: Some(match_icon_str(m).into()),
            accessories: Some(accessories),
            action_id: Some(action_id),
            ..Default::default()
        });
    }

    WidgetSnapshot {
        instance_id,
        items: Some(items),
        actions: Some(actions),
        card_action_ids: Some(vec![]),
        empty_state: Some(WidgetEmptyState {
            title: "i18n:no_matches_title".into(),
            subtitle: Some("i18n:widget_empty_subtitle".into()),
            ..Default::default()
        }),
        ..Default::default()
    }
}

pub(crate) fn snapshots(
    plugin: &mut WorldCupPlugin,
    ctx: &Context,
    api: &WoxApi,
    option: GetWidgetSnapshotsOption,
) -> PluginResult<GetWidgetSnapshotsResult> {
    let manual = option.refresh_reason() == Some(WidgetReason::Manual);
    let requests: Vec<_> = option
        .instances
        .into_iter()
        .filter(|req| req.widget_id == MATCHES_WIDGET_ID)
        .collect();
    if requests.is_empty() {
        return Ok(GetWidgetSnapshotsResult::default());
    }

    let language = plugin.language(ctx, api);
    let now_ms = now_unix_ms();
    let loaded = match plugin.load_matches_with_force(ctx, api, language, now_ms, manual) {
        Ok(res) => res,
        Err(err) => {
            api.log(
                ctx,
                LogLevel::Error,
                format!("Failed to load World Cup widget matches: {err}"),
            );
            return Ok(GetWidgetSnapshotsResult {
                snapshots: requests
                    .into_iter()
                    .map(|req| WidgetSnapshot {
                        instance_id: req.instance_id,
                        error: Some(err.clone()),
                        ..Default::default()
                    })
                    .collect(),
            });
        }
    };

    let filtered_per_req: Vec<(String, Vec<WorldCupMatch>)> = requests
        .into_iter()
        .map(|req| {
            let status = MatchStatusFilter::parse(
                req.settings
                    .get("status")
                    .map(String::as_str)
                    .unwrap_or("all"),
            );
            let team = req.settings.get("team").map(String::as_str).unwrap_or("");
            let list = sort_matches(filter_matches(&loaded.matches, status, team), status);
            (req.instance_id, list)
        })
        .collect();

    // Fetch live scores only once for visible live matches across all cards.
    let mut visible_live = Vec::new();
    let mut seen_live = HashSet::new();
    for (_, list) in &filtered_per_req {
        for m in list.iter().take(MAX_ITEMS) {
            if is_live(m) && seen_live.insert(m.id_match.clone()) {
                visible_live.push(m.clone());
            }
        }
    }
    let live_map = plugin.fetch_live_data(ctx, api, &visible_live);
    let open_label = translate_or(ctx, api, "widget_open_match", "Open {title}");

    let snapshots = filtered_per_req
        .into_iter()
        .map(|(instance_id, list)| {
            build_matches_card(instance_id, &list, &live_map, language, now_ms, &open_label)
        })
        .collect();

    Ok(GetWidgetSnapshotsResult { snapshots })
}

pub(crate) fn widget_action(
    ctx: &Context,
    api: &WoxApi,
    option: RunWidgetActionOption,
) -> PluginResult<RunWidgetActionResult> {
    if option.widget_id != MATCHES_WIDGET_ID {
        return Ok(RunWidgetActionResult { success: false });
    }
    let Some(url) = decode_match_url(&option.action_id) else {
        return Ok(RunWidgetActionResult { success: false });
    };
    let res = api.open_url(ctx, OpenUrlOption::new(url));
    Ok(RunWidgetActionResult {
        success: res.success,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{LocalizedText, WorldCupTeam};

    fn make_match(
        id: &str,
        status: i32,
        home: &str,
        away: &str,
        hs: Option<i64>,
        as_: Option<i64>,
    ) -> WorldCupMatch {
        WorldCupMatch {
            id_match: id.into(),
            id_competition: "17".into(),
            id_season: "285023".into(),
            id_stage: "285026".into(),
            date: "2026-06-11T19:00:00Z".into(),
            match_status: status,
            home_team_score: hs,
            away_team_score: as_,
            group_name: Some(vec![LocalizedText {
                description: Some("Group A".into()),
                locale: Some("en".into()),
            }]),
            home: Some(WorldCupTeam {
                abbreviation: Some(home.into()),
                ..Default::default()
            }),
            away: Some(WorldCupTeam {
                abbreviation: Some(away.into()),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn builds_live_and_upcoming_match_items() {
        let matches = vec![
            make_match("101", 3, "BRA", "ARG", Some(2), Some(1)),
            make_match("102", 1, "FRA", "GER", None, None),
        ];
        let mut live = HashMap::new();
        live.insert(
            "101".to_string(),
            WorldCupLiveData {
                match_time: Some("67'".into()),
                ..Default::default()
            },
        );
        let card = build_matches_card(
            "w1".into(),
            &matches,
            &live,
            FifaLanguage::En,
            0,
            "Open {title}",
        );
        let items = card.items.unwrap();
        let actions = card.actions.unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].icon.as_deref(), Some("emoji:🟡"));
        let acc = items[0].accessories.as_ref().unwrap();
        assert_eq!(acc[0].text, "2 : 1");
        assert_eq!(acc[1].text, "67'");
        assert_eq!(items[0].subtitle.as_deref(), Some("Group A"));
        for item in &items {
            assert!(actions
                .iter()
                .any(|a| Some(&a.id) == item.action_id.as_ref()));
        }
    }

    #[test]
    fn decodes_only_valid_fifa_match_actions() {
        assert_eq!(
            decode_match_url("open/17/285023/285026/400123").as_deref(),
            Some("https://www.fifa.com/en/match-centre/match/17/285023/285026/400123")
        );
        assert_eq!(decode_match_url("open/17/285023/bad?x=1/1"), None);
        assert_eq!(decode_match_url("open/17/285023"), None);
    }
}
