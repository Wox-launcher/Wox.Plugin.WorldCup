import { ActionContext, Context, Plugin, PluginInitParams, PublicAPI, Query, QueryRefinement, QueryResponse, Result, ResultTail, WoxImage } from "@wox-launcher/wox-plugin"
import { execFile } from "child_process"

const BASE_URL = "https://api.fifa.com/api/v3"
const FIFA_SEASON_ID = "285023"
const MATCH_COUNT = 104
const CACHE_TTL_MS = 60_000
const PLUGIN_ICON: WoxImage = { ImageType: "relative", ImageData: "images/app.svg" }
const OPEN_ICON: WoxImage = { ImageType: "emoji", ImageData: "⚽" }
const COPY_ICON: WoxImage = { ImageType: "emoji", ImageData: "📋" }

export const STATUS_REFINEMENT_ID = "status"

type MatchStatusFilter = "all" | "live" | "upcoming" | "finished"
type FifaLanguage = "zh" | "en"

type LocalizedText = {
  Description?: string
  Locale?: string
}

export type WorldCupGoal = {
  Type?: number
  IdPlayer?: string
  Minute?: string
  IdAssistPlayer?: string
  Period?: number
  IdGoal?: string | null
  IdTeam?: string
}

export type WorldCupPlayer = {
  IdPlayer?: string
  IdTeam?: string
  PlayerName?: LocalizedText[]
}

export type WorldCupTeam = {
  IdTeam?: string
  TeamName?: LocalizedText[]
  Abbreviation?: string
  Tactics?: string
  Goals?: WorldCupGoal[]
  Players?: WorldCupPlayer[]
  Score?: number | null
}

export type WorldCupMatch = {
  Date: string
  MatchTime: string | null
  IdCompetition: string
  IdSeason: string
  IdStage: string
  Attendance: string | null
  IdMatch: string
  Stadium?: { Name?: LocalizedText[] }
  GroupName?: LocalizedText[]
  StageName?: LocalizedText[]
  HomeTeamScore: number | null
  AwayTeamScore: number | null
  MatchStatus: number
  Home: WorldCupTeam | null
  Away: WorldCupTeam | null
  Officials?: { NameShort?: LocalizedText[] }[]
}

export type WorldCupLiveData = {
  MatchTime?: string | null
  HomeTeam?: WorldCupTeam | null
  AwayTeam?: WorldCupTeam | null
}

export type WorldCupApiClient = {
  fetchMatches(language: FifaLanguage): Promise<WorldCupMatch[]>
  fetchLiveMatch(match: WorldCupMatch): Promise<WorldCupLiveData | null>
}

export type CacheClock = {
  now(): number
  locale(): string
}

type CacheEntry = {
  language: FifaLanguage
  matches: WorldCupMatch[]
  fetchedAt: number
}

type MatchLoadResult = {
  matches: WorldCupMatch[]
  stale: boolean
  error?: Error
}

type WorldCupPluginDeps = {
  client: WorldCupApiClient
  clock: CacheClock
}

type RenderMatchResultParams = {
  api: PublicAPI
  ctx: Context
  match: WorldCupMatch
  language: FifaLanguage
  nowMs: number
  liveData?: WorldCupLiveData | null
  stale?: boolean
  score?: number
}

const flags: Record<string, string> = {
  ALG: "🇩🇿",
  ARG: "🇦🇷",
  AUS: "🇦🇺",
  AUT: "🇦🇹",
  BEL: "🇧🇪",
  BIH: "🇧🇦",
  BRA: "🇧🇷",
  CAN: "🇨🇦",
  CIV: "🇨🇮",
  COD: "🇨🇩",
  COL: "🇨🇴",
  CPV: "🇨🇻",
  CRO: "🇭🇷",
  CUW: "🇨🇼",
  CZE: "🇨🇿",
  ECU: "🇪🇨",
  EGY: "🇪🇬",
  ENG: "🏴",
  ESP: "🇪🇸",
  FRA: "🇫🇷",
  GER: "🇩🇪",
  GHA: "🇬🇭",
  HAI: "🇭🇹",
  IRN: "🇮🇷",
  IRQ: "🇮🇶",
  JOR: "🇯🇴",
  JPN: "🇯🇵",
  KOR: "🇰🇷",
  KSA: "🇸🇦",
  MAR: "🇲🇦",
  MEX: "🇲🇽",
  NED: "🇳🇱",
  NOR: "🇳🇴",
  NZL: "🇳🇿",
  PAN: "🇵🇦",
  PAR: "🇵🇾",
  POR: "🇵🇹",
  QAT: "🇶🇦",
  RSA: "🇿🇦",
  SCO: "🏴",
  SEN: "🇸🇳",
  SUI: "🇨🇭",
  SWE: "🇸🇪",
  TUN: "🇹🇳",
  TUR: "🇹🇷",
  URU: "🇺🇾",
  USA: "🇺🇸",
  UZB: "🇺🇿"
}

const zhCountryNames: Record<string, string> = {
  ALG: "阿尔及利亚",
  ARG: "阿根廷",
  AUS: "澳大利亚",
  AUT: "奥地利",
  BEL: "比利时",
  BIH: "波黑",
  BRA: "巴西",
  CAN: "加拿大",
  CIV: "科特迪瓦",
  COD: "刚果民主共和国",
  COL: "哥伦比亚",
  CPV: "佛得角",
  CRO: "克罗地亚",
  CUW: "库拉索",
  CZE: "捷克",
  ECU: "厄瓜多尔",
  EGY: "埃及",
  ENG: "英格兰",
  ESP: "西班牙",
  FRA: "法国",
  GER: "德国",
  GHA: "加纳",
  HAI: "海地",
  IRN: "伊朗",
  IRQ: "伊拉克",
  JOR: "约旦",
  JPN: "日本",
  KOR: "韩国",
  KSA: "沙特阿拉伯",
  MAR: "摩洛哥",
  MEX: "墨西哥",
  NED: "荷兰",
  NOR: "挪威",
  NZL: "新西兰",
  PAN: "巴拿马",
  PAR: "巴拉圭",
  POR: "葡萄牙",
  QAT: "卡塔尔",
  RSA: "南非",
  SCO: "苏格兰",
  SEN: "塞内加尔",
  SUI: "瑞士",
  SWE: "瑞典",
  TUN: "突尼斯",
  TUR: "土耳其",
  URU: "乌拉圭",
  USA: "美国",
  UZB: "乌兹别克斯坦"
}

class FifaWorldCupApiClient implements WorldCupApiClient {
  async fetchMatches(language: FifaLanguage): Promise<WorldCupMatch[]> {
    const url = `${BASE_URL}/calendar/matches?language=${encodeURIComponent(language)}&count=${MATCH_COUNT}&idSeason=${FIFA_SEASON_ID}`
    const response = await fetch(url)
    if (!response.ok) {
      throw new Error(`FIFA calendar request failed: ${response.status}`)
    }

    const data = (await response.json()) as { Results?: WorldCupMatch[] }
    return Array.isArray(data.Results) ? data.Results : []
  }

  async fetchLiveMatch(match: WorldCupMatch): Promise<WorldCupLiveData | null> {
    const url = `${BASE_URL}/live/football/${match.IdCompetition}/${match.IdSeason}/${match.IdStage}/${match.IdMatch}`
    const response = await fetch(url)
    if (!response.ok) {
      return null
    }

    return (await response.json()) as WorldCupLiveData
  }
}

const systemClock: CacheClock = {
  now: () => Date.now(),
  locale: () => Intl.DateTimeFormat().resolvedOptions().locale
}

export function getFifaLanguage(locale: string): FifaLanguage {
  return locale.toLowerCase().replace("_", "-").startsWith("zh") ? "zh" : "en"
}

export function filterMatches(matches: WorldCupMatch[], status: string, search: string): WorldCupMatch[] {
  const normalizedStatus = normalizeStatus(status)
  const normalizedSearch = search.trim().toLowerCase()

  return matches.filter(match => {
    if (normalizedStatus === "finished" && !isFinished(match)) {
      return false
    }
    if (normalizedStatus === "live" && !isLive(match)) {
      return false
    }
    if (normalizedStatus === "upcoming" && !isUpcoming(match)) {
      return false
    }

    if (!normalizedSearch) {
      return true
    }

    return buildSearchText(match).includes(normalizedSearch)
  })
}

export function sortMatches(matches: WorldCupMatch[], status: string): WorldCupMatch[] {
  return [...matches].sort((left, right) => {
    const normalizedStatus = normalizeStatus(status)
    if (normalizedStatus === "all") {
      const priorityDiff = getAllMatchSortPriority(left) - getAllMatchSortPriority(right)
      if (priorityDiff !== 0) {
        return priorityDiff
      }
    }

    const direction = normalizedStatus === "finished" || (normalizedStatus === "all" && isFinished(left) && isFinished(right)) ? -1 : 1
    return direction * (new Date(left.Date).getTime() - new Date(right.Date).getTime())
  })
}

export async function renderMatchResult(params: RenderMatchResultParams): Promise<Result> {
  const { api, ctx, match, language, nowMs, liveData, stale } = params
  const home = getTeamDisplay(match.Home, language)
  const away = getTeamDisplay(match.Away, language)
  const scoreText = getScoreText(match, liveData)
  const statusText = await getMatchStatusText(api, ctx, match, liveData, nowMs, language)
  const stage = getFirstDescription(match.StageName)
  const group = getFirstDescription(match.GroupName)
  const summary = buildMatchSummary(match, statusText, scoreText, language)

  const tails: ResultTail[] = []
  if (scoreText) {
    tails.push({ Type: "text", Text: scoreText, TextCategory: isLive(match) ? "warning" : "default" })
  }
  if (stage) {
    tails.push({ Type: "text", Text: stage })
  }
  if (group) {
    tails.push({ Type: "text", Text: group })
  }
  tails.push({ Type: "text", Text: statusText, TextCategory: getStatusTailCategory(match) })
  if (stale) {
    tails.push({ Type: "text", Text: await translate(api, ctx, "tail_using_cached_data"), TextCategory: "warning" })
  }

  return {
    Id: `match-${match.IdMatch}`,
    Title: `${home} vs ${away}`,
    SubTitle: buildMatchSubtitle(match, statusText),
    Icon: getMatchIcon(match),
    Tails: tails,
    Score: params.score ?? getResultScore(match, nowMs),
    Actions: [
      {
        Id: "open-fifa",
        Name: await translate(api, ctx, "action_open_fifa"),
        Icon: OPEN_ICON,
        IsDefault: true,
        ContextData: { url: buildFifaMatchUrl(match) },
        Action: async (actionCtx: Context, actionContext: ActionContext): Promise<void> => {
          const url = String(actionContext.ContextData.url || "")
          try {
            await openUrl(url)
          } catch (error) {
            await api.Log(actionCtx, "Error", `Failed to open FIFA URL: ${formatError(error)}`)
            await api.Notify(actionCtx, await translate(api, actionCtx, "error_open_url"))
          }
        }
      },
      {
        Id: "copy-summary",
        Name: await translate(api, ctx, "action_copy_summary"),
        Icon: COPY_ICON,
        ContextData: { summary },
        Action: async (actionCtx: Context, actionContext: ActionContext): Promise<void> => {
          await api.Copy(actionCtx, { type: "text", text: String(actionContext.ContextData.summary || "") })
          await api.Notify(actionCtx, await translate(api, actionCtx, "copied_match_summary"))
        }
      }
    ]
  }
}

export function createWorldCupPlugin(deps: WorldCupPluginDeps): Plugin {
  let api: PublicAPI
  let cache: CacheEntry | null = null

  async function loadMatches(language: FifaLanguage): Promise<MatchLoadResult> {
    const now = deps.clock.now()
    if (cache && cache.language === language && now - cache.fetchedAt <= CACHE_TTL_MS) {
      return { matches: cache.matches, stale: false }
    }

    try {
      const matches = await deps.client.fetchMatches(language)
      cache = { language, matches, fetchedAt: now }
      return { matches, stale: false }
    } catch (error) {
      if (cache && cache.language === language) {
        return { matches: cache.matches, stale: true, error: toError(error) }
      }
      throw error
    }
  }

  return {
    init: async (ctx: Context, initParams: PluginInitParams): Promise<void> => {
      api = initParams.API
      await api.Log(ctx, "Info", "World Cup plugin initialized")
    },

    query: async (ctx: Context, query: Query): Promise<QueryResponse> => {
      const language = await getWoxFifaLanguage(api, ctx, deps.clock.locale())
      const refinements = await buildStatusRefinements(api, ctx)
      let loadResult: MatchLoadResult

      try {
        loadResult = await loadMatches(language)
      } catch (error) {
        await api.Log(ctx, "Error", `Failed to load World Cup matches: ${formatError(error)}`)
        return {
          Results: [await buildErrorResult(api, ctx, "error_network", formatError(error))],
          Refinements: refinements
        }
      }

      if (loadResult.error) {
        await api.Log(ctx, "Warning", `Using cached World Cup matches after refresh failed: ${formatError(loadResult.error)}`)
      }

      const selectedStatus = normalizeStatus(query.Refinements?.[STATUS_REFINEMENT_ID] || "all")
      const filteredMatches = sortMatches(filterMatches(loadResult.matches, selectedStatus, query.Search || ""), selectedStatus)
      if (filteredMatches.length === 0) {
        return {
          Results: [await buildEmptyResult(api, ctx)],
          Refinements: refinements
        }
      }

      const liveData = await fetchLiveData(deps.client, filteredMatches)
      const results = await Promise.all(
        filteredMatches.map((match, index) => {
          return renderMatchResult({
            api,
            ctx,
            match,
            language,
            nowMs: deps.clock.now(),
            liveData: liveData[match.IdMatch] || null,
            stale: loadResult.stale,
            score: 1000 - index
          })
        })
      )

      return {
        Results: results,
        Refinements: refinements
      }
    }
  }
}

export const plugin: Plugin = createWorldCupPlugin({
  client: new FifaWorldCupApiClient(),
  clock: systemClock
})

async function buildStatusRefinements(api: PublicAPI, ctx: Context): Promise<QueryRefinement[]> {
  return [
    {
      Id: STATUS_REFINEMENT_ID,
      Title: await translate(api, ctx, "refinement_status"),
      Type: "singleSelect",
      DefaultValue: ["all"],
      Hotkey: primaryHotkey("s"),
      Persist: false,
      Options: [
        { Value: "all", Title: await translate(api, ctx, "refinement_status_all") },
        { Value: "live", Title: await translate(api, ctx, "refinement_status_live"), Icon: { ImageType: "emoji", ImageData: "🟡" } },
        { Value: "upcoming", Title: await translate(api, ctx, "refinement_status_upcoming"), Icon: { ImageType: "emoji", ImageData: "🔴" } },
        { Value: "finished", Title: await translate(api, ctx, "refinement_status_finished"), Icon: { ImageType: "emoji", ImageData: "🟢" } }
      ]
    }
  ]
}

async function fetchLiveData(client: WorldCupApiClient, matches: WorldCupMatch[]): Promise<Record<string, WorldCupLiveData | null>> {
  const liveMatches = matches.filter(isLive)
  const entries = await Promise.all(
    liveMatches.map(async match => {
      try {
        return [match.IdMatch, await client.fetchLiveMatch(match)] as [string, WorldCupLiveData | null]
      } catch {
        return [match.IdMatch, null] as [string, WorldCupLiveData | null]
      }
    })
  )

  const data: Record<string, WorldCupLiveData | null> = {}
  entries.forEach(([matchId, live]) => {
    data[matchId] = live
  })
  return data
}

function buildMatchSummary(match: WorldCupMatch, statusText: string, scoreText: string, language: FifaLanguage): string {
  const home = getTeamDisplay(match.Home, language)
  const away = getTeamDisplay(match.Away, language)
  const title = scoreText ? `${home} ${scoreText} ${away}` : `${home} vs ${away}`
  const stage = getFirstDescription(match.GroupName) || getFirstDescription(match.StageName)
  return [title, statusText, stage, formatMatchDate(match.Date, language)].filter(Boolean).join(" · ")
}

function buildMatchSubtitle(match: WorldCupMatch, statusText: string): string {
  return [statusText, getFirstDescription(match.StageName), getFirstDescription(match.GroupName), getFirstDescription(match.Stadium?.Name), ...getOfficials(match)].filter(Boolean).join(" · ")
}

async function buildErrorResult(api: PublicAPI, ctx: Context, titleKey: string, detail: string): Promise<Result> {
  return {
    Id: "world-cup-error",
    Title: await translate(api, ctx, titleKey),
    SubTitle: detail,
    Icon: { ImageType: "emoji", ImageData: "⚠️" },
    Tails: [{ Type: "text", Text: "Error", TextCategory: "danger" }],
    Actions: []
  }
}

async function buildEmptyResult(api: PublicAPI, ctx: Context): Promise<Result> {
  return {
    Id: "world-cup-empty",
    Title: await translate(api, ctx, "no_matches_title"),
    Icon: PLUGIN_ICON,
    Actions: []
  }
}

async function translate(api: PublicAPI, ctx: Context, key: string): Promise<string> {
  try {
    const value = await api.GetTranslation(ctx, key)
    return value || key
  } catch {
    return key
  }
}

async function getWoxFifaLanguage(api: PublicAPI, ctx: Context, fallbackLocale: string): Promise<FifaLanguage> {
  const translatedLanguage = await translate(api, ctx, "fifa_language")
  if (translatedLanguage === "zh" || translatedLanguage === "en") {
    return translatedLanguage
  }

  return getFifaLanguage(fallbackLocale)
}

function getTeamDisplay(team: WorldCupTeam | null | undefined, language: FifaLanguage): string {
  const abbreviation = team?.Abbreviation || "TBD"
  const flag = flags[abbreviation] || ""
  const displayName = getTeamDisplayName(team, language)
  return `${flag} ${displayName}`.trim()
}

function getTeamDisplayName(team: WorldCupTeam | null | undefined, language: FifaLanguage): string {
  const abbreviation = team?.Abbreviation || "TBD"
  if (language === "zh" && zhCountryNames[abbreviation]) {
    return zhCountryNames[abbreviation]
  }

  return abbreviation
}

function getFirstDescription(values: LocalizedText[] | undefined): string {
  return values?.find(value => Boolean(value.Description))?.Description || ""
}

function getOfficials(match: WorldCupMatch): string[] {
  return (match.Officials || []).map(official => getFirstDescription(official.NameShort)).filter(Boolean)
}

function getScoreText(match: WorldCupMatch, liveData?: WorldCupLiveData | null): string {
  const homeScore = liveData?.HomeTeam?.Score ?? match.HomeTeamScore
  const awayScore = liveData?.AwayTeam?.Score ?? match.AwayTeamScore
  if (homeScore === null || homeScore === undefined || awayScore === null || awayScore === undefined) {
    return ""
  }

  return `${homeScore} : ${awayScore}`
}

async function getMatchStatusText(api: PublicAPI, ctx: Context, match: WorldCupMatch, liveData: WorldCupLiveData | null | undefined, nowMs: number, language: FifaLanguage): Promise<string> {
  if (isFinished(match)) {
    return translate(api, ctx, "status_finished")
  }
  if (isLive(match)) {
    return liveData?.MatchTime || match.MatchTime || translate(api, ctx, "status_live")
  }
  if (isUpcoming(match)) {
    return formatUpcomingTime(match.Date, nowMs, language)
  }

  return translate(api, ctx, "status_tbd")
}

function getStatusTailCategory(match: WorldCupMatch): "default" | "danger" | "warning" | "success" {
  if (isFinished(match)) {
    return "success"
  }
  if (isLive(match)) {
    return "warning"
  }
  if (isUpcoming(match)) {
    return "danger"
  }
  return "default"
}

function getResultScore(match: WorldCupMatch, nowMs: number): number {
  if (isLive(match)) {
    return 100
  }

  const deltaDays = Math.abs(new Date(match.Date).getTime() - nowMs) / 86_400_000
  return Math.max(1, Math.round(90 - deltaDays))
}

function getMatchIcon(match: WorldCupMatch): WoxImage {
  if (isFinished(match)) {
    return { ImageType: "emoji", ImageData: "🟢" }
  }
  if (isLive(match)) {
    return { ImageType: "emoji", ImageData: "🟡" }
  }
  return { ImageType: "emoji", ImageData: "🔴" }
}

function formatUpcomingTime(date: string, nowMs: number, language: FifaLanguage): string {
  const matchTime = new Date(date).getTime()
  const sameDay = new Date(matchTime).toISOString().slice(0, 10) === new Date(nowMs).toISOString().slice(0, 10)
  if (sameDay) {
    const minutes = Math.round((matchTime - nowMs) / 60_000)
    if (minutes > 60) {
      return `in ${Math.round(minutes / 60)}h`
    }
    if (minutes > 0) {
      return `in ${minutes}m`
    }
  }

  return formatMatchDate(date, language)
}

function formatMatchDate(date: string, language: FifaLanguage): string {
  return new Intl.DateTimeFormat(language === "zh" ? "zh-CN" : "en-US", {
    month: "short",
    day: "2-digit",
    hour: "2-digit",
    minute: "2-digit"
  }).format(new Date(date))
}

function buildSearchText(match: WorldCupMatch): string {
  return [
    match.Home?.Abbreviation,
    match.Away?.Abbreviation,
    match.Home?.Abbreviation ? zhCountryNames[match.Home.Abbreviation] : "",
    match.Away?.Abbreviation ? zhCountryNames[match.Away.Abbreviation] : "",
    getFirstDescription(match.Home?.TeamName),
    getFirstDescription(match.Away?.TeamName),
    getFirstDescription(match.StageName),
    getFirstDescription(match.GroupName),
    getFirstDescription(match.Stadium?.Name)
  ]
    .filter(Boolean)
    .join(" ")
    .toLowerCase()
}

function getAllMatchSortPriority(match: WorldCupMatch): number {
  if (isLive(match)) {
    return 0
  }
  if (isUpcoming(match)) {
    return 1
  }
  if (isFinished(match)) {
    return 2
  }
  return 3
}

function buildFifaMatchUrl(match: WorldCupMatch): string {
  return `https://www.fifa.com/en/match-centre/match/${match.IdCompetition}/${match.IdSeason}/${match.IdStage}/${match.IdMatch}`
}

function isFinished(match: WorldCupMatch): boolean {
  return match.MatchStatus === 0
}

function isLive(match: WorldCupMatch): boolean {
  return match.MatchStatus === 3
}

function isUpcoming(match: WorldCupMatch): boolean {
  return match.MatchStatus === 1 || match.MatchStatus === 12
}

function normalizeStatus(status: string): MatchStatusFilter {
  switch (status) {
    case "live":
    case "upcoming":
    case "finished":
      return status
    default:
      return "all"
  }
}

function primaryHotkey(key: string): string {
  return process.platform === "darwin" ? `Command+${key.toUpperCase()}` : `Ctrl+${key.toUpperCase()}`
}

function openUrl(url: string): Promise<void> {
  return new Promise((resolve, reject) => {
    const command = process.platform === "darwin" ? "open" : process.platform === "win32" ? "cmd" : "xdg-open"
    const args = process.platform === "darwin" ? [url] : process.platform === "win32" ? ["/c", "start", "", url] : [url]
    execFile(command, args, { windowsHide: true }, error => {
      if (error) {
        reject(error)
        return
      }
      resolve()
    })
  })
}

function toError(error: unknown): Error {
  return error instanceof Error ? error : new Error(String(error))
}

function formatError(error: unknown): string {
  return toError(error).message
}
