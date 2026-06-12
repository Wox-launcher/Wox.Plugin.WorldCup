import { Context, PublicAPI, Query, QueryResponse, WoxImage } from "@wox-launcher/wox-plugin"
import { CacheClock, createWorldCupPlugin, filterMatches, getFifaLanguage, renderMatchResult, sortMatches, STATUS_REFINEMENT_ID, WorldCupApiClient, WorldCupMatch } from "../index"

const fixedNow = new Date("2026-06-12T12:00:00Z").getTime()

const baseQuery: Query = {
  Id: "query-1",
  Env: { ActiveWindowTitle: "", ActiveWindowPid: 0, ActiveBrowserUrl: "", ActiveWindowIcon: {} as WoxImage },
  RawQuery: "wc",
  Selection: { Type: "text", Text: "", FilePaths: [] },
  Type: "input",
  Search: "",
  TriggerKeyword: "wc",
  Command: "",
  Refinements: {},
  IsGlobalQuery(): boolean {
    return false
  }
} as Query

const translations: Record<string, string> = {
  action_copy_summary: "Copy Summary",
  action_open_fifa: "Open on FIFA.com",
  copied_match_summary: "Match summary copied",
  error_network: "Unable to load World Cup matches.",
  error_open_url: "Unable to open FIFA.com",
  fifa_language: "en",
  label_attendance: "Attendance",
  label_group: "Group",
  label_officials: "Officials",
  label_stage: "Stage",
  label_stadium: "Stadium",
  label_status: "Status",
  no_matches_title: "No matches found",
  refinement_status: "Status",
  refinement_status_all: "All",
  refinement_status_finished: "Finished",
  refinement_status_live: "Live",
  refinement_status_upcoming: "Upcoming",
  status_finished: "Finished",
  status_live: "Live",
  status_tbd: "TBD",
  status_upcoming: "Upcoming",
  tail_using_cached_data: "Cached"
}

function makeApi(overrides: Partial<PublicAPI> = {}): PublicAPI {
  return {
    Log: jest.fn(async () => undefined),
    Notify: jest.fn(async () => undefined),
    GetTranslation: jest.fn(async (_ctx: Context, key: string) => translations[key] || key),
    Copy: jest.fn(async () => undefined),
    ...overrides
  } as unknown as PublicAPI
}

function makeZhApi(): PublicAPI {
  return makeApi({
    GetTranslation: jest.fn(async (_ctx: Context, key: string) => {
      const zhTranslations: Record<string, string> = {
        ...translations,
        action_copy_summary: "复制比赛摘要",
        action_open_fifa: "在 FIFA.com 打开",
        copied_match_summary: "已复制比赛摘要",
        error_network: "无法加载世界杯赛程。",
        fifa_language: "zh",
        no_matches_title: "未找到比赛",
        refinement_status: "状态",
        refinement_status_all: "全部",
        refinement_status_finished: "已结束",
        refinement_status_live: "直播中",
        refinement_status_upcoming: "未开始",
        status_finished: "已结束",
        status_live: "直播中",
        status_tbd: "待定",
        status_upcoming: "未开始",
        tail_using_cached_data: "缓存"
      }
      return zhTranslations[key] || key
    })
  })
}

function makeMatch(overrides: Partial<WorldCupMatch>): WorldCupMatch {
  return {
    Date: "2026-06-13T19:00:00Z",
    MatchTime: null,
    IdCompetition: "17",
    IdSeason: "285023",
    IdStage: "289273",
    Attendance: null,
    IdMatch: "match-1",
    Stadium: { Name: [{ Description: "Estadio Azteca", Locale: "en" }] },
    GroupName: [{ Description: "Group A" }],
    StageName: [{ Description: "First Stage" }],
    HomeTeamScore: null,
    AwayTeamScore: null,
    MatchStatus: 1,
    Home: {
      IdTeam: "team-usa",
      TeamName: [{ Description: "United States", Locale: "en" }],
      Abbreviation: "USA",
      Tactics: ""
    },
    Away: {
      IdTeam: "team-mex",
      TeamName: [{ Description: "Mexico", Locale: "en" }],
      Abbreviation: "MEX",
      Tactics: ""
    },
    Officials: [],
    ...overrides
  }
}

test("maps zh locales to FIFA zh and defaults other locales to en", () => {
  expect(getFifaLanguage("zh_CN")).toBe("zh")
  expect(getFifaLanguage("zh-Hans")).toBe("zh")
  expect(getFifaLanguage("en_US")).toBe("en")
  expect(getFifaLanguage("de_DE")).toBe("en")
})

test("uses Wox translation language for FIFA data instead of Node process locale", async () => {
  const client: WorldCupApiClient = {
    fetchMatches: jest.fn(async () => []),
    fetchLiveMatch: jest.fn()
  }
  const plugin = createWorldCupPlugin({ client, clock: { now: () => fixedNow, locale: () => "en_US" } })

  await plugin.init({} as Context, { PluginDirectory: "", API: makeZhApi() })
  await plugin.query({} as Context, baseQuery)

  expect(client.fetchMatches).toHaveBeenCalledWith("zh")
})

test("filters matches by status refinement", () => {
  const finished = makeMatch({ IdMatch: "finished", MatchStatus: 0 })
  const upcoming = makeMatch({ IdMatch: "upcoming", MatchStatus: 1 })
  const live = makeMatch({ IdMatch: "live", MatchStatus: 3 })

  expect(filterMatches([finished, upcoming, live], "all", "").map(match => match.IdMatch)).toEqual(["finished", "upcoming", "live"])
  expect(filterMatches([finished, upcoming, live], "finished", "").map(match => match.IdMatch)).toEqual(["finished"])
  expect(filterMatches([finished, upcoming, live], "upcoming", "").map(match => match.IdMatch)).toEqual(["upcoming"])
  expect(filterMatches([finished, upcoming, live], "live", "").map(match => match.IdMatch)).toEqual(["live"])
})

test("filters matches by team, stage, group, and stadium search text", () => {
  const match = makeMatch({})
  expect(filterMatches([match], "all", "usa")).toHaveLength(1)
  expect(filterMatches([match], "all", "mexico")).toHaveLength(1)
  expect(filterMatches([match], "all", "first")).toHaveLength(1)
  expect(filterMatches([match], "all", "group a")).toHaveLength(1)
  expect(filterMatches([match], "all", "azteca")).toHaveLength(1)
  expect(filterMatches([match], "all", "brazil")).toHaveLength(0)
})

test("sorts finished matches newest first", () => {
  const early = makeMatch({ IdMatch: "early", Date: "2026-06-11T19:00:00Z", MatchStatus: 0 })
  const late = makeMatch({ IdMatch: "late", Date: "2026-06-12T19:00:00Z", MatchStatus: 0 })

  expect(sortMatches([early, late], "all").map(match => match.IdMatch)).toEqual(["late", "early"])
  expect(sortMatches([early, late], "finished").map(match => match.IdMatch)).toEqual(["late", "early"])
})

test("sorts all matches by useful status groups instead of mixing by closeness score", () => {
  const finishedOld = makeMatch({ IdMatch: "finished-old", Date: "2026-06-11T19:00:00Z", MatchStatus: 0 })
  const finishedNew = makeMatch({ IdMatch: "finished-new", Date: "2026-06-12T19:00:00Z", MatchStatus: 0 })
  const upcomingSoon = makeMatch({ IdMatch: "upcoming-soon", Date: "2026-06-13T03:00:00Z", MatchStatus: 1 })
  const upcomingLater = makeMatch({ IdMatch: "upcoming-later", Date: "2026-06-14T03:00:00Z", MatchStatus: 1 })
  const live = makeMatch({ IdMatch: "live", Date: "2026-06-12T12:00:00Z", MatchStatus: 3 })

  expect(sortMatches([finishedOld, upcomingLater, finishedNew, live, upcomingSoon], "all").map(match => match.IdMatch)).toEqual([
    "live",
    "upcoming-soon",
    "upcoming-later",
    "finished-new",
    "finished-old"
  ])
})

test("renders a finished match without preview and distributes details into subtitle and tails", async () => {
  const api = makeApi()
  const match = makeMatch({
    MatchStatus: 0,
    HomeTeamScore: 2,
    AwayTeamScore: 1,
    Attendance: "80820",
    Officials: [{ NameShort: [{ Description: "A. Referee", Locale: "en" }] }]
  })

  const result = await renderMatchResult({ api, ctx: {} as Context, match, language: "en", nowMs: fixedNow })

  expect(result.Title).toBe("🇺🇸 USA vs 🇲🇽 MEX")
  expect(result.SubTitle).toBe("Finished · First Stage · Group A · Estadio Azteca · A. Referee")
  expect(result.Tails?.map(tail => tail.Text)).toEqual(["2 : 1", "First Stage", "Group A", "Finished"])
  expect(result.Preview).toBeUndefined()
  expect(result.Actions?.[0].Name).toBe("Open on FIFA.com")
  expect(result.Actions?.[1].Name).toBe("Copy Summary")
})

test("renders common country codes with local Chinese names", async () => {
  const result = await renderMatchResult({
    api: makeZhApi(),
    ctx: {} as Context,
    match: makeMatch({
      Home: {
        IdTeam: "team-can",
        TeamName: [{ Description: "加拿大", Locale: "zh" }],
        Abbreviation: "CAN",
        Tactics: ""
      },
      Away: {
        IdTeam: "team-bih",
        TeamName: [{ Description: "波黑", Locale: "zh" }],
        Abbreviation: "BIH",
        Tactics: ""
      }
    }),
    language: "zh",
    nowMs: fixedNow
  })

  expect(result.Title).toBe("🇨🇦 加拿大 vs 🇧🇦 波黑")
})

test("opens FIFA match centre with English URL even when data language is Chinese", async () => {
  const result = await renderMatchResult({
    api: makeZhApi(),
    ctx: {} as Context,
    match: makeMatch({
      IdMatch: "400021449",
      IdCompetition: "17",
      IdSeason: "285023",
      IdStage: "289273"
    }),
    language: "zh",
    nowMs: fixedNow
  })

  expect(result.Actions?.[0].ContextData?.url).toBe("https://www.fifa.com/en/match-centre/match/17/285023/289273/400021449")
})

test("formats upcoming match date with selected Chinese language", async () => {
  const match = makeMatch({
    Date: "2026-06-14T06:00:00Z",
    MatchStatus: 1,
    StageName: [{ Description: "第一阶段", Locale: "zh" }],
    GroupName: [{ Description: "A 组", Locale: "zh" }]
  })

  const result = await renderMatchResult({ api: makeZhApi(), ctx: {} as Context, match, language: "zh", nowMs: fixedNow })

  expect(result.SubTitle).toContain("6月")
  expect(result.SubTitle).toContain("第一阶段")
  expect(result.SubTitle).toContain("A 组")
  expect(result.SubTitle).not.toContain("Jun")
})

test("returns query response with status refinement and selected live results", async () => {
  const client: WorldCupApiClient = {
    fetchMatches: jest.fn(async () => [makeMatch({ IdMatch: "finished", MatchStatus: 0 }), makeMatch({ IdMatch: "live", MatchStatus: 3 })]),
    fetchLiveMatch: jest.fn(async () => ({
      MatchTime: "55'",
      HomeTeam: { Score: 1, Goals: [], Players: [] },
      AwayTeam: { Score: 1, Goals: [], Players: [] }
    }))
  }
  const plugin = createWorldCupPlugin({ client, clock: { now: () => fixedNow, locale: () => "en_US" } })
  const api = makeApi()

  await plugin.init({} as Context, { PluginDirectory: "", API: api })
  const response = (await plugin.query({} as Context, {
    ...baseQuery,
    Refinements: { [STATUS_REFINEMENT_ID]: "live" }
  })) as QueryResponse

  expect(response.Refinements?.[0]).toMatchObject({
    Id: STATUS_REFINEMENT_ID,
    Type: "singleSelect",
    DefaultValue: ["all"],
    Persist: false
  })
  expect(response.Results).toHaveLength(1)
  expect(response.Results[0].Id).toBe("match-live")
  expect(response.Results[0].SubTitle).toBe("55' · First Stage · Group A · Estadio Azteca")
  expect(response.Results[0].Preview).toBeUndefined()
})

test("assigns descending scores after plugin sorting so Wox preserves result order", async () => {
  const client: WorldCupApiClient = {
    fetchMatches: jest.fn(async () => [
      makeMatch({ IdMatch: "finished-new", Date: "2026-06-12T19:00:00Z", MatchStatus: 0 }),
      makeMatch({ IdMatch: "upcoming-later", Date: "2026-06-14T03:00:00Z", MatchStatus: 1 }),
      makeMatch({ IdMatch: "upcoming-soon", Date: "2026-06-13T03:00:00Z", MatchStatus: 1 })
    ]),
    fetchLiveMatch: jest.fn()
  }
  const plugin = createWorldCupPlugin({ client, clock: { now: () => fixedNow, locale: () => "en_US" } })

  await plugin.init({} as Context, { PluginDirectory: "", API: makeApi() })
  const response = (await plugin.query({} as Context, baseQuery)) as QueryResponse

  expect(response.Results.map(result => result.Id)).toEqual(["match-upcoming-soon", "match-upcoming-later", "match-finished-new"])
  expect(response.Results.map(result => result.Score)).toEqual([1000, 999, 998])
})

test("reuses fresh cached matches and falls back to stale cache on fetch failure", async () => {
  let now = fixedNow
  const client: WorldCupApiClient = {
    fetchMatches: jest
      .fn()
      .mockResolvedValueOnce([makeMatch({ IdMatch: "cached", MatchStatus: 1 })])
      .mockRejectedValueOnce(new Error("network down")),
    fetchLiveMatch: jest.fn()
  }
  const clock: CacheClock = { now: () => now, locale: () => "en_US" }
  const plugin = createWorldCupPlugin({ client, clock })
  const api = makeApi()

  await plugin.init({} as Context, { PluginDirectory: "", API: api })

  await plugin.query({} as Context, baseQuery)
  now += 30_000
  await plugin.query({} as Context, baseQuery)
  expect(client.fetchMatches).toHaveBeenCalledTimes(1)

  now += 61_000
  const staleResponse = (await plugin.query({} as Context, baseQuery)) as QueryResponse

  expect(client.fetchMatches).toHaveBeenCalledTimes(2)
  expect(staleResponse.Results.map(result => result.Id)).toContain("match-cached")
  expect(staleResponse.Results[0].Tails?.some(tail => tail.Text === "Cached")).toBe(true)
})

test("returns a network error result when no cache is available", async () => {
  const client: WorldCupApiClient = {
    fetchMatches: jest.fn(async () => {
      throw new Error("network down")
    }),
    fetchLiveMatch: jest.fn()
  }
  const plugin = createWorldCupPlugin({ client, clock: { now: () => fixedNow, locale: () => "en_US" } })
  const api = makeApi()

  await plugin.init({} as Context, { PluginDirectory: "", API: api })
  const response = (await plugin.query({} as Context, baseQuery)) as QueryResponse

  expect(response.Results).toHaveLength(1)
  expect(response.Results[0].Title).toBe("Unable to load World Cup matches.")
})
