mod widget;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use wox_plugin::{
    export_wox_plugin, Context, CopyParams, GetWidgetSnapshotsOption, GetWidgetSnapshotsResult,
    HttpFetchBatchOption, HttpFetchOption, InitParams, LogLevel, OpenUrlOption, PluginResult,
    Query, QueryRefinement, QueryRefinementOption, QueryResponse, QueryResult, QueryResultRestore,
    QueryResultTail, ReadCacheOption, RestoreQueryResultRequest, RunWidgetActionOption,
    RunWidgetActionResult, ShowToastMsgOption, WoxApi, WoxImage, WoxPlugin, WriteCacheOption,
};

const BASE_URL: &str = "https://api.fifa.com/api/v3";
const FIFA_SEASON_ID: &str = "285023";
const MATCH_COUNT: usize = 104;
const CACHE_TTL_MS: i64 = 60_000;
const STATUS_REFINEMENT_ID: &str = "status";

const OPEN_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M14 5h5v5M19 5l-9 9"/><path d="M13 7H6a2 2 0 0 0-2 2v9a2 2 0 0 0 2 2h9a2 2 0 0 0 2-2v-7"/></svg>"#;
const COPY_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MatchStatusFilter {
    All,
    Live,
    Upcoming,
    Finished,
}

impl MatchStatusFilter {
    fn parse(raw: &str) -> Self {
        match raw.trim() {
            "live" => Self::Live,
            "upcoming" => Self::Upcoming,
            "finished" => Self::Finished,
            _ => Self::All,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum FifaLanguage {
    En,
    Zh,
}

impl FifaLanguage {
    fn as_str(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Zh => "zh",
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct LocalizedText {
    description: Option<String>,
    locale: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct WorldCupTeam {
    id_team: Option<String>,
    team_name: Option<Vec<LocalizedText>>,
    abbreviation: Option<String>,
    score: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Stadium {
    name: Option<Vec<LocalizedText>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct Official {
    name_short: Option<Vec<LocalizedText>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct WorldCupMatch {
    date: String,
    match_time: Option<String>,
    id_competition: String,
    id_season: String,
    id_stage: String,
    attendance: Option<String>,
    id_match: String,
    stadium: Option<Stadium>,
    group_name: Option<Vec<LocalizedText>>,
    stage_name: Option<Vec<LocalizedText>>,
    home_team_score: Option<i64>,
    away_team_score: Option<i64>,
    match_status: i32,
    home: Option<WorldCupTeam>,
    away: Option<WorldCupTeam>,
    officials: Option<Vec<Official>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct CalendarResponse {
    results: Vec<WorldCupMatch>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct WorldCupLiveData {
    match_time: Option<String>,
    home_team: Option<WorldCupTeam>,
    away_team: Option<WorldCupTeam>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct CacheEntry {
    language: FifaLanguage,
    matches: Vec<WorldCupMatch>,
    fetched_at_ms: i64,
}

struct MatchLoadResult {
    matches: Vec<WorldCupMatch>,
    stale: bool,
    warning: Option<String>,
}

fn country_flag(abbr: &str) -> &'static str {
    match abbr {
        "ALG" => "🇩🇿",
        "ARG" => "🇦🇷",
        "AUS" => "🇦🇺",
        "AUT" => "🇦🇹",
        "BEL" => "🇧🇪",
        "BIH" => "🇧🇦",
        "BRA" => "🇧🇷",
        "CAN" => "🇨🇦",
        "CIV" => "🇨🇮",
        "COD" => "🇨🇩",
        "COL" => "🇨🇴",
        "CPV" => "🇨🇻",
        "CRO" => "🇭🇷",
        "CUW" => "🇨🇼",
        "CZE" => "🇨🇿",
        "ECU" => "🇪🇨",
        "EGY" => "🇪🇬",
        "ENG" => "🏴",
        "ESP" => "🇪🇸",
        "FRA" => "🇫🇷",
        "GER" => "🇩🇪",
        "GHA" => "🇬🇭",
        "HAI" => "🇭🇹",
        "IRN" => "🇮🇷",
        "IRQ" => "🇮🇶",
        "JOR" => "🇯🇴",
        "JPN" => "🇯🇵",
        "KOR" => "🇰🇷",
        "KSA" => "🇸🇦",
        "MAR" => "🇲🇦",
        "MEX" => "🇲🇽",
        "NED" => "🇳🇱",
        "NOR" => "🇳🇴",
        "NZL" => "🇳🇿",
        "PAN" => "🇵🇦",
        "PAR" => "🇵🇾",
        "POR" => "🇵🇹",
        "QAT" => "🇶🇦",
        "RSA" => "🇿🇦",
        "SCO" => "🏴",
        "SEN" => "🇸🇳",
        "SUI" => "🇨🇭",
        "SWE" => "🇸🇪",
        "TUN" => "🇹🇳",
        "TUR" => "🇹🇷",
        "URU" => "🇺🇾",
        "USA" => "🇺🇸",
        "UZB" => "🇺🇿",
        _ => "",
    }
}

fn zh_country_name(abbr: &str) -> Option<&'static str> {
    Some(match abbr {
        "ALG" => "阿尔及利亚",
        "ARG" => "阿根廷",
        "AUS" => "澳大利亚",
        "AUT" => "奥地利",
        "BEL" => "比利时",
        "BIH" => "波黑",
        "BRA" => "巴西",
        "CAN" => "加拿大",
        "CIV" => "科特迪瓦",
        "COD" => "刚果民主共和国",
        "COL" => "哥伦比亚",
        "CPV" => "佛得角",
        "CRO" => "克罗地亚",
        "CUW" => "库拉索",
        "CZE" => "捷克",
        "ECU" => "厄瓜多尔",
        "EGY" => "埃及",
        "ENG" => "英格兰",
        "ESP" => "西班牙",
        "FRA" => "法国",
        "GER" => "德国",
        "GHA" => "加纳",
        "HAI" => "海地",
        "IRN" => "伊朗",
        "IRQ" => "伊拉克",
        "JOR" => "约旦",
        "JPN" => "日本",
        "KOR" => "韩国",
        "KSA" => "沙特阿拉伯",
        "MAR" => "摩洛哥",
        "MEX" => "墨西哥",
        "NED" => "荷兰",
        "NOR" => "挪威",
        "NZL" => "新西兰",
        "PAN" => "巴拿马",
        "PAR" => "巴拉圭",
        "POR" => "葡萄牙",
        "QAT" => "卡塔尔",
        "RSA" => "南非",
        "SCO" => "苏格兰",
        "SEN" => "塞内加尔",
        "SUI" => "瑞士",
        "SWE" => "瑞典",
        "TUN" => "突尼斯",
        "TUR" => "土耳其",
        "URU" => "乌拉圭",
        "USA" => "美国",
        "UZB" => "乌兹别克斯坦",
        _ => return None,
    })
}

fn now_unix_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Parses an ISO-8601 UTC timestamp like `2026-06-11T19:00:00Z` into Unix milliseconds.
fn parse_iso8601_utc_ms(raw: &str) -> Option<i64> {
    let s = raw.trim();
    if s.len() < 19 {
        return None;
    }
    let year: i64 = s.get(0..4)?.parse().ok()?;
    let month: u32 = s.get(5..7)?.parse().ok()?;
    let day: u32 = s.get(8..10)?.parse().ok()?;
    let hour: i64 = s.get(11..13)?.parse().ok()?;
    let minute: i64 = s.get(14..16)?.parse().ok()?;
    let second: i64 = s.get(17..19)?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let days = days_from_civil(year, month, day);
    let total_secs = days * 86_400 + hour * 3600 + minute * 60 + second;
    Some(total_secs * 1000)
}

/// Howard Hinnant's civil-to-days algorithm (days since 1970-01-01).
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = m as u64;
    let d = d as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

fn format_match_date(raw: &str, language: FifaLanguage) -> String {
    let s = raw.trim();
    if s.len() < 16 {
        return s.to_string();
    }
    let month: u32 = match s.get(5..7).and_then(|v| v.parse().ok()) {
        Some(m) if (1..=12).contains(&m) => m,
        _ => return s.to_string(),
    };
    let day = &s[8..10];
    let time = &s[11..16];
    match language {
        FifaLanguage::Zh => format!("{month:02}月{day}日 {time} UTC"),
        FifaLanguage::En => {
            let month_name = [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ][(month - 1) as usize];
            format!("{month_name} {day}, {time} UTC")
        }
    }
}

fn format_upcoming_time(date: &str, now_ms: i64, language: FifaLanguage) -> String {
    if let Some(match_ms) = parse_iso8601_utc_ms(date) {
        if match_ms / 86_400_000 == now_ms / 86_400_000 && match_ms > now_ms {
            let minutes = ((match_ms - now_ms) as f64 / 60_000.0).round() as i64;
            if minutes > 60 {
                let hours = (minutes as f64 / 60.0).round() as i64;
                return format!("in {hours}h");
            }
            if minutes > 0 {
                return format!("in {minutes}m");
            }
        }
    }
    format_match_date(date, language)
}

fn is_finished(m: &WorldCupMatch) -> bool {
    m.match_status == 0
}

fn is_live(m: &WorldCupMatch) -> bool {
    m.match_status == 3
}

fn is_upcoming(m: &WorldCupMatch) -> bool {
    m.match_status == 1 || m.match_status == 12
}

fn first_description(values: &Option<Vec<LocalizedText>>) -> String {
    values
        .as_ref()
        .and_then(|list| {
            list.iter()
                .filter_map(|item| item.description.as_deref())
                .find(|s| !s.is_empty())
        })
        .unwrap_or("")
        .to_string()
}

fn team_display(team: Option<&WorldCupTeam>, language: FifaLanguage) -> String {
    let abbr = team
        .and_then(|t| t.abbreviation.as_deref())
        .filter(|s| !s.is_empty())
        .unwrap_or("TBD");
    let flag = country_flag(abbr);
    let name = if language == FifaLanguage::Zh {
        zh_country_name(abbr).unwrap_or(abbr)
    } else {
        abbr
    };
    if flag.is_empty() {
        name.to_string()
    } else {
        format!("{flag} {name}")
    }
}

fn build_search_text(m: &WorldCupMatch) -> String {
    let mut parts: Vec<String> = Vec::new();
    for team in [&m.home, &m.away].into_iter().flatten() {
        if let Some(abbr) = team.abbreviation.as_deref() {
            parts.push(abbr.to_string());
            if let Some(zh) = zh_country_name(abbr) {
                parts.push(zh.to_string());
            }
        }
        let team_name = first_description(&team.team_name);
        if !team_name.is_empty() {
            parts.push(team_name);
        }
    }
    for extra in [
        first_description(&m.stage_name),
        first_description(&m.group_name),
        m.stadium
            .as_ref()
            .map(|s| first_description(&s.name))
            .unwrap_or_default(),
    ] {
        if !extra.is_empty() {
            parts.push(extra);
        }
    }
    parts.join(" ").to_lowercase()
}

fn filter_matches(
    matches: &[WorldCupMatch],
    status: MatchStatusFilter,
    search: &str,
) -> Vec<WorldCupMatch> {
    let needle = search.trim().to_lowercase();
    matches
        .iter()
        .filter(|m| match status {
            MatchStatusFilter::All => true,
            MatchStatusFilter::Live => is_live(m),
            MatchStatusFilter::Upcoming => is_upcoming(m),
            MatchStatusFilter::Finished => is_finished(m),
        })
        .filter(|m| needle.is_empty() || build_search_text(m).contains(&needle))
        .cloned()
        .collect()
}

fn all_sort_priority(m: &WorldCupMatch) -> u8 {
    if is_live(m) {
        0
    } else if is_upcoming(m) {
        1
    } else if is_finished(m) {
        2
    } else {
        3
    }
}

fn sort_matches(mut matches: Vec<WorldCupMatch>, status: MatchStatusFilter) -> Vec<WorldCupMatch> {
    matches.sort_by(|left, right| {
        if status == MatchStatusFilter::All {
            let p = all_sort_priority(left).cmp(&all_sort_priority(right));
            if p != std::cmp::Ordering::Equal {
                return p;
            }
        }
        let lt = parse_iso8601_utc_ms(&left.date).unwrap_or(0);
        let rt = parse_iso8601_utc_ms(&right.date).unwrap_or(0);
        let descending = status == MatchStatusFilter::Finished
            || (status == MatchStatusFilter::All && is_finished(left) && is_finished(right));
        if descending {
            rt.cmp(&lt)
        } else {
            lt.cmp(&rt)
        }
    });
    matches
}

fn score_text(m: &WorldCupMatch, live: Option<&WorldCupLiveData>) -> String {
    let home = live
        .and_then(|l| l.home_team.as_ref())
        .and_then(|t| t.score)
        .or(m.home_team_score);
    let away = live
        .and_then(|l| l.away_team.as_ref())
        .and_then(|t| t.score)
        .or(m.away_team_score);
    match (home, away) {
        (Some(h), Some(a)) => format!("{h} : {a}"),
        _ => String::new(),
    }
}

fn fifa_match_url(m: &WorldCupMatch) -> String {
    format!(
        "https://www.fifa.com/en/match-centre/match/{}/{}/{}/{}",
        m.id_competition, m.id_season, m.id_stage, m.id_match
    )
}

fn match_icon(m: &WorldCupMatch) -> WoxImage {
    if is_finished(m) {
        WoxImage::emoji("🟢")
    } else if is_live(m) {
        WoxImage::emoji("🟡")
    } else {
        WoxImage::emoji("🔴")
    }
}

fn status_tail_category(m: &WorldCupMatch) -> &'static str {
    if is_finished(m) {
        "success"
    } else if is_live(m) {
        "warning"
    } else if is_upcoming(m) {
        "danger"
    } else {
        "default"
    }
}

fn build_subtitle(m: &WorldCupMatch, status_text: &str) -> String {
    let mut parts: Vec<String> = Vec::new();
    if !status_text.is_empty() {
        parts.push(status_text.to_string());
    }
    for piece in [
        first_description(&m.stage_name),
        first_description(&m.group_name),
        m.stadium
            .as_ref()
            .map(|s| first_description(&s.name))
            .unwrap_or_default(),
    ] {
        if !piece.is_empty() {
            parts.push(piece);
        }
    }
    if let Some(officials) = &m.officials {
        for o in officials {
            let name = first_description(&o.name_short);
            if !name.is_empty() {
                parts.push(name);
            }
        }
    }
    parts.join(" · ")
}

fn build_summary(
    m: &WorldCupMatch,
    status_text: &str,
    score: &str,
    language: FifaLanguage,
) -> String {
    let home = team_display(m.home.as_ref(), language);
    let away = team_display(m.away.as_ref(), language);
    let title = if score.is_empty() {
        format!("{home} vs {away}")
    } else {
        format!("{home} {score} {away}")
    };
    let stage = {
        let g = first_description(&m.group_name);
        if g.is_empty() {
            first_description(&m.stage_name)
        } else {
            g
        }
    };
    [title, status_text.to_string(), stage, format_match_date(&m.date, language)]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn translate_or(ctx: &Context, api: &WoxApi, key: &str, fallback: &str) -> String {
    let v = api.get_translation(ctx, key);
    if v.is_empty() || v == key {
        fallback.to_string()
    } else {
        v
    }
}

fn primary_shift_hotkey(platform: &str, key: &str) -> String {
    if platform.eq_ignore_ascii_case("darwin") || platform.eq_ignore_ascii_case("macos") {
        format!("Command+Shift+{}", key.to_ascii_uppercase())
    } else {
        format!("Ctrl+Shift+{}", key.to_ascii_uppercase())
    }
}

#[derive(Default)]
pub struct WorldCupPlugin {
    platform: String,
    cache: Option<CacheEntry>,
}

impl WorldCupPlugin {
    fn language(&self, ctx: &Context, api: &WoxApi) -> FifaLanguage {
        if api.get_translation(ctx, "fifa_language").trim() == "zh" {
            FifaLanguage::Zh
        } else {
            FifaLanguage::En
        }
    }

    fn cache_key(language: FifaLanguage) -> String {
        format!("matches_{}", language.as_str())
    }

    fn load_matches(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        language: FifaLanguage,
        now_ms: i64,
    ) -> Result<MatchLoadResult, String> {
        self.load_matches_with_force(ctx, api, language, now_ms, false)
    }

    fn load_matches_with_force(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        language: FifaLanguage,
        now_ms: i64,
        force_refresh: bool,
    ) -> Result<MatchLoadResult, String> {
        if !force_refresh {
            if let Some(entry) = &self.cache {
                if entry.language == language && now_ms - entry.fetched_at_ms <= CACHE_TTL_MS {
                    return Ok(MatchLoadResult {
                        matches: entry.matches.clone(),
                        stale: false,
                        warning: None,
                    });
                }
            }
        }

        // Hydrate from disk cache on cold start before hitting the network (also serves as offline fallback).
        if self.cache.is_none() {
            let disk = api.read_cache(ctx, ReadCacheOption::new(Self::cache_key(language)));
            if disk.success && disk.found {
                if let Ok(entry) = serde_json::from_str::<CacheEntry>(&disk.data) {
                    let fresh = !force_refresh && now_ms - entry.fetched_at_ms <= CACHE_TTL_MS;
                    self.cache = Some(entry.clone());
                    if fresh {
                        return Ok(MatchLoadResult {
                            matches: entry.matches,
                            stale: false,
                            warning: None,
                        });
                    }
                }
            }
        }

        let url = format!(
            "{BASE_URL}/calendar/matches?language={}&count={MATCH_COUNT}&idSeason={FIFA_SEASON_ID}",
            language.as_str()
        );
        let resp = api.http_fetch(ctx, HttpFetchOption::new(url).timeout_ms(8000));
        if resp.success && (200..300).contains(&resp.status_code) {
            match serde_json::from_str::<CalendarResponse>(&resp.body) {
                Ok(parsed) => {
                    let entry = CacheEntry {
                        language,
                        matches: parsed.results.clone(),
                        fetched_at_ms: now_ms,
                    };
                    if let Ok(serialized) = serde_json::to_string(&entry) {
                        let _ = api.write_cache(
                            ctx,
                            WriteCacheOption::new(Self::cache_key(language), serialized),
                        );
                    }
                    self.cache = Some(entry);
                    return Ok(MatchLoadResult {
                        matches: parsed.results,
                        stale: false,
                        warning: None,
                    });
                }
                Err(err) => {
                    return self.fallback_or_err(language, format!("Invalid FIFA payload: {err}"));
                }
            }
        }

        let err_msg = if !resp.err_msg.is_empty() {
            resp.err_msg
        } else {
            format!("FIFA calendar request failed: HTTP {}", resp.status_code)
        };
        self.fallback_or_err(language, err_msg)
    }

    fn fallback_or_err(
        &self,
        language: FifaLanguage,
        err_msg: String,
    ) -> Result<MatchLoadResult, String> {
        if let Some(entry) = &self.cache {
            if entry.language == language {
                return Ok(MatchLoadResult {
                    matches: entry.matches.clone(),
                    stale: true,
                    warning: Some(err_msg),
                });
            }
        }
        Err(err_msg)
    }

    fn fetch_live_data(
        &self,
        ctx: &Context,
        api: &WoxApi,
        matches: &[WorldCupMatch],
    ) -> HashMap<String, WorldCupLiveData> {
        let live_matches: Vec<&WorldCupMatch> = matches.iter().filter(|m| is_live(m)).collect();
        if live_matches.is_empty() {
            return HashMap::new();
        }
        let requests: Vec<HttpFetchOption> = live_matches
            .iter()
            .map(|m| {
                let url = format!(
                    "{BASE_URL}/live/football/{}/{}/{}/{}",
                    m.id_competition, m.id_season, m.id_stage, m.id_match
                );
                HttpFetchOption::new(url).timeout_ms(4000)
            })
            .collect();
        let batch = api.http_fetch_batch(ctx, HttpFetchBatchOption::new(requests));
        let mut map = HashMap::new();
        for (m, resp) in live_matches.into_iter().zip(batch.results.into_iter()) {
            if resp.success && (200..300).contains(&resp.status_code) {
                if let Ok(live) = serde_json::from_str::<WorldCupLiveData>(&resp.body) {
                    map.insert(m.id_match.clone(), live);
                }
            }
        }
        map
    }

    fn build_refinements(&self, ctx: &Context, api: &WoxApi) -> Vec<QueryRefinement> {
        let mut opt_live = QueryRefinementOption::new(
            "live",
            translate_or(ctx, api, "refinement_status_live", "Live"),
        );
        opt_live.icon = WoxImage::emoji("🟡");

        let mut opt_upcoming = QueryRefinementOption::new(
            "upcoming",
            translate_or(ctx, api, "refinement_status_upcoming", "Upcoming"),
        );
        opt_upcoming.icon = WoxImage::emoji("🔴");

        let mut opt_finished = QueryRefinementOption::new(
            "finished",
            translate_or(ctx, api, "refinement_status_finished", "Finished"),
        );
        opt_finished.icon = WoxImage::emoji("🟢");

        let mut refinement = QueryRefinement::single_select(
            STATUS_REFINEMENT_ID,
            translate_or(ctx, api, "refinement_status", "Status"),
            vec![
                QueryRefinementOption::new(
                    "all",
                    translate_or(ctx, api, "refinement_status_all", "All"),
                ),
                opt_live,
                opt_upcoming,
                opt_finished,
            ],
        );
        refinement.default_value = vec!["all".to_string()];
        refinement.hotkey = primary_shift_hotkey(&self.platform, "S");
        refinement.persist = false;
        vec![refinement]
    }

    fn render_match(
        &self,
        ctx: &Context,
        api: &WoxApi,
        m: &WorldCupMatch,
        language: FifaLanguage,
        now_ms: i64,
        live: Option<&WorldCupLiveData>,
        stale: bool,
        score: i64,
    ) -> QueryResult {
        let home = team_display(m.home.as_ref(), language);
        let away = team_display(m.away.as_ref(), language);
        let sc = score_text(m, live);
        let status_text = if is_finished(m) {
            translate_or(ctx, api, "status_finished", "Finished")
        } else if is_live(m) {
            live.and_then(|l| l.match_time.clone())
                .or_else(|| m.match_time.clone())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| translate_or(ctx, api, "status_live", "Live"))
        } else if is_upcoming(m) {
            format_upcoming_time(&m.date, now_ms, language)
        } else {
            translate_or(ctx, api, "status_tbd", "TBD")
        };

        let stage = first_description(&m.stage_name);
        let group = first_description(&m.group_name);
        let summary = build_summary(m, &status_text, &sc, language);
        let url = fifa_match_url(m);

        // Keep at most 3 tails per row so tags are never clipped.
        let mut tails = Vec::new();
        if !sc.is_empty() {
            let mut t = QueryResultTail::text(&sc);
            t.text_category = if is_live(m) { "warning" } else { "default" }.to_string();
            tails.push(t);
        } else if !group.is_empty() {
            tails.push(QueryResultTail::text(&group));
        } else if !stage.is_empty() {
            tails.push(QueryResultTail::text(&stage));
        }
        let mut status_tail = QueryResultTail::text(&status_text);
        status_tail.text_category = status_tail_category(m).to_string();
        tails.push(status_tail);
        if stale {
            let mut cached =
                QueryResultTail::text(translate_or(ctx, api, "tail_using_cached_data", "Cached"));
            cached.text_category = "warning".to_string();
            tails.push(cached);
        }

        let open_err = translate_or(ctx, api, "error_open_url", "Unable to open FIFA.com");
        let url_clone = url.clone();
        let open_action = api
            .action(ctx, "i18n:action_open_fifa", move |act_ctx, act_api, _| {
                let res = act_api.open_url(act_ctx, OpenUrlOption::new(&url_clone));
                if !res.success {
                    act_api.log(
                        act_ctx,
                        LogLevel::Error,
                        format!("Failed to open FIFA URL: {}", res.err_msg),
                    );
                    let _ = act_api.show_toast_msg(act_ctx, ShowToastMsgOption::new(&open_err));
                }
            })
            .with_icon(WoxImage::svg(OPEN_ICON_SVG))
            .with_default(true);

        let copied_msg = translate_or(ctx, api, "copied_match_summary", "Match summary copied");
        let summary_clone = summary.clone();
        let copy_action = api
            .action(ctx, "i18n:action_copy_summary", move |act_ctx, act_api, _| {
                act_api.copy(act_ctx, CopyParams::text(&summary_clone));
                let _ = act_api.show_toast_msg(act_ctx, ShowToastMsgOption::new(&copied_msg));
            })
            .with_icon(WoxImage::svg(COPY_ICON_SVG));

        let restore_data = HashMap::from([
            ("match_id".to_string(), m.id_match.clone()),
            ("url".to_string(), url),
            ("summary".to_string(), summary),
        ]);

        QueryResult::new(format!("{home} vs {away}"))
            .with_id(format!("match-{}", m.id_match))
            .with_subtitle(build_subtitle(m, &status_text))
            .with_icon(match_icon(m))
            .with_identity_key(format!("worldcup:match:{}", m.id_match))
            .with_restore(
                QueryResultRestore::new()
                    .with_data(restore_data)
                    .with_dynamic(true),
            )
            .with_tails(tails)
            .with_score(score)
            .with_actions(vec![open_action, copy_action])
    }
}

impl WoxPlugin for WorldCupPlugin {
    fn init(&mut self, ctx: &Context, api: &WoxApi, params: InitParams) -> PluginResult<()> {
        self.platform = params.platform;
        api.log(ctx, LogLevel::Info, "World Cup WASM plugin initialized");
        Ok(())
    }

    fn query(&mut self, ctx: &Context, api: &WoxApi, query: Query) -> PluginResult<QueryResponse> {
        let language = self.language(ctx, api);
        let refinements = self.build_refinements(ctx, api);
        let now_ms = now_unix_ms();

        let load_result = match self.load_matches(ctx, api, language, now_ms) {
            Ok(res) => res,
            Err(err) => {
                api.log(
                    ctx,
                    LogLevel::Error,
                    format!("Failed to load World Cup matches: {err}"),
                );
                let mut err_tail = QueryResultTail::text("Error");
                err_tail.text_category = "danger".to_string();
                let err_res = QueryResult::new(translate_or(
                    ctx,
                    api,
                    "error_network",
                    "Unable to load World Cup matches.",
                ))
                .with_id("world-cup-error")
                .with_subtitle(err)
                .with_icon(WoxImage::emoji("⚠️"))
                .with_tails(vec![err_tail]);
                let mut resp = QueryResponse::from_results(vec![err_res]);
                resp.refinements = refinements;
                return Ok(resp);
            }
        };

        if let Some(warn) = load_result.warning {
            api.log(
                ctx,
                LogLevel::Warning,
                format!("Using cached World Cup matches after refresh failed: {warn}"),
            );
        }

        let status = MatchStatusFilter::parse(
            query
                .refinements
                .get(STATUS_REFINEMENT_ID)
                .map(String::as_str)
                .unwrap_or("all"),
        );
        let filtered = sort_matches(
            filter_matches(&load_result.matches, status, &query.search),
            status,
        );

        if filtered.is_empty() {
            let empty = QueryResult::new(translate_or(
                ctx,
                api,
                "no_matches_title",
                "No matches found",
            ))
            .with_id("world-cup-empty")
            .with_icon(WoxImage::relative_path("images/app.svg"));
            let mut resp = QueryResponse::from_results(vec![empty]);
            resp.refinements = refinements;
            return Ok(resp);
        }

        let live_map = self.fetch_live_data(ctx, api, &filtered);
        let results: Vec<QueryResult> = filtered
            .iter()
            .enumerate()
            .map(|(index, m)| {
                self.render_match(
                    ctx,
                    api,
                    m,
                    language,
                    now_ms,
                    live_map.get(&m.id_match),
                    load_result.stale,
                    1000 - index as i64,
                )
            })
            .collect();

        let mut resp = QueryResponse::from_results(results);
        resp.refinements = refinements;
        Ok(resp)
    }

    fn restore_query_result(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        request: RestoreQueryResultRequest,
    ) -> PluginResult<Option<QueryResult>> {
        let match_id = request
            .data
            .get("match_id")
            .map(String::as_str)
            .or_else(|| request.identity_key.strip_prefix("worldcup:match:"))
            .unwrap_or("")
            .trim()
            .to_string();
        if match_id.is_empty() {
            return Ok(None);
        }

        let language = self.language(ctx, api);
        let now_ms = now_unix_ms();
        if let Ok(loaded) = self.load_matches(ctx, api, language, now_ms) {
            if let Some(m) = loaded.matches.iter().find(|item| item.id_match == match_id) {
                let live_map = self.fetch_live_data(ctx, api, std::slice::from_ref(m));
                return Ok(Some(self.render_match(
                    ctx,
                    api,
                    m,
                    language,
                    now_ms,
                    live_map.get(&m.id_match),
                    loaded.stale,
                    1000,
                )));
            }
        }

        // Offline fallback using persisted restore payload when FIFA calendar cannot be reached.
        let Some(url) = request.data.get("url").cloned().filter(|u| !u.is_empty()) else {
            return Ok(None);
        };
        let summary = request.data.get("summary").cloned().unwrap_or_default();
        let open_err = translate_or(ctx, api, "error_open_url", "Unable to open FIFA.com");
        let url_clone = url.clone();
        let open_action = api
            .action(ctx, "i18n:action_open_fifa", move |act_ctx, act_api, _| {
                let res = act_api.open_url(act_ctx, OpenUrlOption::new(&url_clone));
                if !res.success {
                    let _ = act_api.show_toast_msg(act_ctx, ShowToastMsgOption::new(&open_err));
                }
            })
            .with_icon(WoxImage::svg(OPEN_ICON_SVG))
            .with_default(true);

        let copied_msg = translate_or(ctx, api, "copied_match_summary", "Match summary copied");
        let copy_action = api
            .action(ctx, "i18n:action_copy_summary", move |act_ctx, act_api, _| {
                act_api.copy(act_ctx, CopyParams::text(&summary));
                let _ = act_api.show_toast_msg(act_ctx, ShowToastMsgOption::new(&copied_msg));
            })
            .with_icon(WoxImage::svg(COPY_ICON_SVG));

        Ok(Some(
            QueryResult::new(request.title)
                .with_id(format!("match-{match_id}"))
                .with_subtitle(request.sub_title)
                .with_icon(request.icon)
                .with_identity_key(request.identity_key)
                .with_restore(
                    QueryResultRestore::new()
                        .with_data(request.data)
                        .with_dynamic(true),
                )
                .with_actions(vec![open_action, copy_action]),
        ))
    }

    fn get_widget_snapshots(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        option: GetWidgetSnapshotsOption,
    ) -> PluginResult<GetWidgetSnapshotsResult> {
        widget::snapshots(self, ctx, api, option)
    }

    fn run_widget_action(
        &mut self,
        ctx: &Context,
        api: &WoxApi,
        option: RunWidgetActionOption,
    ) -> PluginResult<RunWidgetActionResult> {
        widget::widget_action(ctx, api, option)
    }
}

export_wox_plugin!(WorldCupPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_match(id: &str, status: i32, date: &str, home: &str, away: &str) -> WorldCupMatch {
        WorldCupMatch {
            id_match: id.to_string(),
            id_competition: "17".to_string(),
            id_season: FIFA_SEASON_ID.to_string(),
            id_stage: "285026".to_string(),
            date: date.to_string(),
            match_status: status,
            home: Some(WorldCupTeam {
                abbreviation: Some(home.to_string()),
                ..Default::default()
            }),
            away: Some(WorldCupTeam {
                abbreviation: Some(away.to_string()),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    #[test]
    fn parses_iso8601_utc_and_formats_dates() {
        let ms = parse_iso8601_utc_ms("2026-06-11T19:00:00Z").expect("valid timestamp");
        assert_eq!(ms, 1_781_204_400_000);
        assert_eq!(
            format_match_date("2026-06-11T19:00:00Z", FifaLanguage::En),
            "Jun 11, 19:00 UTC"
        );
        assert_eq!(
            format_match_date("2026-06-11T19:00:00Z", FifaLanguage::Zh),
            "06月11日 19:00 UTC"
        );
    }

    #[test]
    fn filters_by_chinese_and_english_country_names() {
        let matches = vec![
            sample_match("1", 1, "2026-06-11T19:00:00Z", "BRA", "ARG"),
            sample_match("2", 0, "2026-06-10T19:00:00Z", "JPN", "FRA"),
        ];
        let by_zh = filter_matches(&matches, MatchStatusFilter::All, "巴西");
        assert_eq!(by_zh.len(), 1);
        assert_eq!(by_zh[0].id_match, "1");

        let finished = filter_matches(&matches, MatchStatusFilter::Finished, "");
        assert_eq!(finished.len(), 1);
        assert_eq!(finished[0].id_match, "2");
    }

    #[test]
    fn sorts_all_matches_live_then_upcoming_then_finished() {
        let matches = vec![
            sample_match("fin-old", 0, "2026-06-09T19:00:00Z", "USA", "CAN"),
            sample_match("fin-new", 0, "2026-06-10T19:00:00Z", "MEX", "GER"),
            sample_match("up-late", 1, "2026-06-15T19:00:00Z", "ESP", "POR"),
            sample_match("up-early", 1, "2026-06-12T19:00:00Z", "BRA", "ARG"),
            sample_match("live-now", 3, "2026-06-11T19:00:00Z", "FRA", "ENG"),
        ];
        let sorted = sort_matches(matches, MatchStatusFilter::All);
        let ids: Vec<&str> = sorted.iter().map(|m| m.id_match.as_str()).collect();
        assert_eq!(ids, vec!["live-now", "up-early", "up-late", "fin-new", "fin-old"]);
    }
}
