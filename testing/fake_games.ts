// Discord's games (Activities) for testing/fake_discord.ts: each starts with
// its app's Entry Point command, POST /activities only joins one going on, and
// each change tells the gateway EMBEDDED_ACTIVITY_UPDATE_V2, in Discord's
// shapes (https://docs.discord.food/resources/application). Colonist's app
// answers its command itself, and has to be added first: until POST
// /oauth2/authorize adds it to Alice's account, its command is refused. A
// game's page signs in with the token "game-token", which GET /oauth2/@me
// knows as Alice's. GET /activities/shelf is what Discord's launcher offers:
// these and more that only list, one of them for adults and one still being
// made. POST /_control/game-list-fails makes its next answer an error. GET
// /application-directory-static/search finds apps by name, as the App
// Directory does: those games, Skribbl and others that the launcher doesn't
// have, and bots. POST /applications/{id}/attachment keeps a picture for a
// game to show.
//
// GET /_control/games lists each request a client made about a game, oldest
// first: its method, path and body. POST
// /_control/game?user=bob&channel=ID[&app=ID] makes someone play in a
// channel, or with &stop leave, and POST /_control/game-refuses makes the
// next start fail with the reason_code in its body.

const WORDLE = "1211781489931452447";
const COLONIST = "1400000000000000988";
// `handler` is the command's: 1 when the app answers it, 2 when Discord does.
export const GAMES: Record<string, { name: string; handler: 1 | 2 }> = {
  [WORDLE]: { name: "Wordle", handler: 1 },
  [COLONIST]: { name: "Colonist", handler: 1 },
  "1400000000000000990": { name: "Chess", handler: 2 },
  "1400000000000000989": { name: "Skribbl", handler: 2 },
};
/** The one only the App Directory has. */
const DIRECTORY_ONLY = "1400000000000000989";
/** Those the launcher lists besides, as far as they go. */
const LISTED = [
  "Putt Party", "Letter League", "Sketch Heads", "Blazing 8s", "Bobble League", "Know What I Meme",
  "Land-io", "SpellCast", "Checkers In The Park", "Watch Together", "Krunker Strike FRVR",
];
/** The games whose app has to be added first, and isn't yet. */
const unadded = new Set([COLONIST]);
const LAUNCH_COMMAND = "1400000000000000991";

type Player = { user_id: string; session_id: string; nonce: string | null };
type Instance = { application: string; instance: string; guild?: string; channel: string; players: Player[] };

export type Fake = {
  me: string;
  dispatch: (name: string, data: unknown) => void;
  guildOf: (channel: string) => { guild_id?: string };
  /** A server member as Discord sends one, or nothing in a DM. */
  member: (guild: string, user: string) => unknown;
  user: (id: string) => unknown;
  live: (session: string) => boolean;
  nextId: () => string;
  /** Keeps a picture on the CDN, and gives it as an attachment. */
  keep: (channel: string, file: Blob, name: string, origin: string) => Promise<{ url: string }>;
};

const instances: Instance[] = [];
const requests: { method: string; path: string; body: unknown }[] = [];
const authorizations: Record<string, unknown>[] = [];
let refuse: number | null = null;
let shelfFails = false;

const json = (body: unknown, status = 200) => Response.json(body, { status });
const empty = () => new Response(null, { status: 204 });
const unknown = () => json({ message: "Unknown Application", code: 10002 }, 404);
const nowhere = () => json({ message: "404: Not Found", code: 0 }, 404);

function wire(game: Instance, fake: Fake) {
  const kind = game.guild ? "gc" : "pc";
  const location = [kind, game.guild, game.channel].filter(Boolean).join("-");
  return {
    application_id: game.application,
    composite_instance_id: `i-${game.instance}-${location}`,
    instance_id: game.instance,
    launch_id: game.instance,
    location: { id: location, kind, channel_id: game.channel, ...(game.guild ? { guild_id: game.guild } : {}) },
    participants: game.players.map((player) => ({
      ...player,
      ...(game.guild ? { member: fake.member(game.guild, player.user_id) } : {}),
    })),
  };
}

/** What GET /activities/shelf answers. */
function shelf() {
  const config = (id: string, rank: number, more = {}) => ({
    application_id: id,
    activity_preview_video_asset_id: null,
    supported_platforms: ["web", "ios", "android"],
    requires_age_gate: false,
    client_platform_config: { web: { label_type: 0, label_until: null, release_phase: "global_launch", omit_badge_from_surfaces: [] } },
    shelf_rank: rank,
    displays_advertisements: false,
    ...more,
  });
  const app = (id: string, name: string) => ({
    id, name, icon: `${name.toLowerCase().replace(/[^a-z0-9]/g, "")}`, cover_image: null,
    description: `${name} is a game to play with friends.\n\nIt takes a while to learn and longer to win, so bring snacks.`,
  });
  const own = Object.entries(GAMES).filter(([id]) => id !== DIRECTORY_ONLY);
  const listed = [...own.map(([id, { name }]) => app(id, name)), ...LISTED.map((name, at) => app(`14000000000000011${10 + at}`, name))];
  const [casino, coming] = [app("1400000000000001190", "Grown-Up Casino"), app("1400000000000001191", "Unfinished")];
  return {
    activities: [
      ...listed.map(({ id }, at) => config(id, listed.length - at)),
      config(casino.id, 0, { requires_age_gate: true }),
      config(coming.id, 0, { client_platform_config: { web: { release_phase: "in_development" } } }),
    ],
    applications: [...listed, casino, coming],
    assets: {},
  };
}

/** The apps in the App Directory, by how well they fit any search: those of
 *  the launcher, and others, whose games are all "in development". */
function directory() {
  const { activities, applications } = shelf();
  const theirs = activities[0]!.client_platform_config.web;
  const other = (id: string, name: string, servers: number, about: string) => ({
    id, name, icon: name.toLowerCase().replace(/[^a-z0-9]/g, ""), description: about,
    directory_entry: { guild_count: servers, short_description: about },
    embedded_activity_config: {
      supported_platforms: ["web", "ios", "android"], requires_age_gate: false, shelf_rank: 2147483647,
      client_platform_config: { web: { ...theirs, release_phase: "in_development" } },
    },
  });
  const bot = { ...other("1400000000000000971", "Skribbl Bot", 9000, "Keeps scores."), embedded_activity_config: undefined };
  return [
    bot,
    other("1400000000000000972", "Skribbl Night", 2, "Draw in the dark."),
    other(DIRECTORY_ONLY, GAMES[DIRECTORY_ONLY]!.name, 900, "Draw and guess."),
    // Somebody else's, under the name of one of the launcher's.
    other("1400000000000000973", "Chess", 40, "Not the one you know."),
    ...applications.map((app) => {
      const { application_id, ...config } = activities.find((config) => config.application_id === app.id)!;
      return { ...app, directory_entry: { guild_count: 5000, short_description: app.description.split("\n")[0] }, embedded_activity_config: config };
    }),
  ];
}

/** The games going on in a server, as its `activity_instances`. */
export function gamesIn(guild: string, fake: Fake) {
  return instances.filter((game) => game.guild === guild && game.players.length).map((game) => wire(game, fake));
}

function join(application: string, channel: string, user: string, session: string, fake: Fake) {
  let game = instances.find((known) => known.application === application && known.channel === channel);
  if (!game) {
    game = { application, instance: fake.nextId(), guild: fake.guildOf(channel).guild_id, channel, players: [] };
    instances.push(game);
  }
  game.players = game.players.filter((player) => player.user_id !== user);
  game.players.push({ user_id: user, session_id: session, nonce: null });
  fake.dispatch("EMBEDDED_ACTIVITY_UPDATE_V2", wire(game, fake));
}

function leave(game: Instance, user: string, fake: Fake) {
  game.players = game.players.filter((player) => player.user_id !== user);
  fake.dispatch("EMBEDDED_ACTIVITY_UPDATE_V2", wire(game, fake));
  if (!game.players.length) instances.splice(instances.indexOf(game), 1);
}

/** Runs a game's Entry Point command, as POST /interactions with it does;
 *  null when `body` isn't one. */
export function startWithCommand(body: any, fake: Fake): Response | null {
  const game = GAMES[body.application_id];
  if (!game || body.type !== 2 || body.data?.type !== 4 || body.data?.id !== LAUNCH_COMMAND) return null;
  requests.push({ method: "POST", path: "/interactions", body });
  if (unadded.has(body.application_id)) return json({ message: "Missing Access", code: 50001 }, 403);
  const id = fake.nextId();
  setTimeout(() => {
    fake.dispatch("INTERACTION_CREATE", { id, nonce: body.nonce });
    if (refuse !== null) {
      fake.dispatch("INTERACTION_FAILURE", { id, nonce: body.nonce, reason_code: refuse });
      refuse = null;
      return;
    }
    fake.dispatch("INTERACTION_SUCCESS", { id, nonce: body.nonce });
    join(body.application_id, body.channel_id, fake.me, body.session_id, fake);
  }, 0);
  return empty();
}

/** Alice's requests about games, or null for any other. */
export async function gamesRoute(req: Request, method: string, path: string, url: URL, fake: Fake): Promise<Response | null> {
  let m;
  const asked = async () => {
    const body: any = method === "GET" ? null : await req.json().catch(() => ({}));
    requests.push({ method, path, body });
    return body;
  };
  if (method === "GET" && path === "/activities/shelf") {
    await asked();
    if (shelfFails) {
      shelfFails = false;
      return json({ message: "500: Internal Server Error", code: 0 }, 500);
    }
    return json(shelf());
  }
  if (method === "GET" && path === "/application-directory-static/search") {
    await asked();
    const query = (url.searchParams.get("query") ?? "").toLowerCase();
    // Asked for games alone, Discord's own finds nothing (December 2026).
    const alone = [...url.searchParams.keys()].some((name) => name.startsWith("exclude_"));
    const found = alone ? [] : directory().filter((app) => app.name.toLowerCase().includes(query));
    return json({ results: found.map((data) => ({ type: 1, data })), num_pages: 1, result_count: found.length, counts_by_category: {}, type: 1, load_id: "1" });
  }
  if (method === "POST" && (m = path.match(/^\/applications\/(\d+)\/attachment$/)) && GAMES[m[1]!]) {
    const file = (await req.formData()).get("file") as (Blob & { name: string }) | null;
    requests.push({ method, path, body: file && { name: file.name, type: file.type, size: file.size } });
    if (!file) return json({ message: "Invalid Form Body", code: 50035 }, 400);
    return json({ attachment: await fake.keep(url.searchParams.get("channel_id") ?? "0", file, file.name, url.origin) });
  }
  if (method === "GET" && (m = path.match(/^\/oauth2\/applications\/(\d+)\/rpc$/)) && GAMES[m[1]!]) {
    return json({ id: m[1], name: GAMES[m[1]!]!.name, description: "", icon: null, integration_types_config: { "0": {}, "1": {} } });
  }
  if (method === "GET" && (m = path.match(/^\/applications\/(\d+)\/application-command-index$/))) {
    const game = GAMES[m[1]!];
    if (!game) return unknown();
    await asked();
    return json({
      applications: [{ id: m[1], name: game.name, description: "", icon: null, bot_id: m[1], flags: "131072" }],
      application_commands: [
        { id: LAUNCH_COMMAND, application_id: m[1], version: LAUNCH_COMMAND, type: 4, handler: game.handler, name: "play", description: "Play", integration_types: [0, 1], contexts: [0, 1, 2] },
      ],
      version: "1",
    });
  }
  if (method === "POST" && (m = path.match(/^\/activities\/(\d+)\/(\d+)$/))) {
    const body = await asked();
    if (!GAMES[m[2]!]) return unknown();
    if (!fake.live(body.session_id)) return json({ message: "Invalid Form Body", code: 50035 }, 400);
    if (refuse !== null) {
      refuse = null;
      return json({ message: "Missing Permissions", code: 50013 }, 403);
    }
    const [channel, application] = [m[1]!, m[2]!];
    if (!instances.some((known) => known.application === application && known.channel === channel)) return nowhere();
    setTimeout(() => join(application, channel, fake.me, body.session_id, fake), 0);
    return empty();
  }
  if (method === "POST" && (m = path.match(/^\/applications\/(\d+)\/activities\/([a-z0-9-]+)\/instances\/(\d+)\/leave$/))) {
    await asked();
    const game = instances.find((known) => known.application === m![1] && known.instance === m![3]);
    if (!game) return json({ message: "Unknown Activity", code: 10087 }, 404);
    leave(game, fake.me, fake);
    return json({});
  }
  if (method === "POST" && (m = path.match(/^\/applications\/(\d+)\/proxy-tickets$/))) {
    await asked();
    if (!GAMES[m[1]!]) return unknown();
    return json({ ticket: `ticket.${m[1]}`, expires_at: new Date(Date.now() + 12 * 3600_000).toISOString() });
  }
  if (method === "GET" && (m = path.match(/^\/users\/@me\/applications\/(\d+)\/entitlements$/)) && GAMES[m[1]!]) {
    return json([{ id: "1400000000000000992", sku_id: "1400000000000000993", application_id: m[1], user_id: fake.me, gift_code_flags: 0, type: 1, consumed: false, deleted: false }]);
  }
  // The authorization a game asks for from inside its page.
  const client = url.searchParams.get("client_id") ?? "";
  if (path === "/oauth2/authorize" && GAMES[client]) {
    const scope = url.searchParams.get("scope") ?? "";
    if (method === "GET") {
      return json({
        application: { id: client, name: GAMES[client]!.name, description: "", icon: null },
        user: fake.user(fake.me),
        authorized: authorizations.some((known) => known.client_id === client && known.scope === scope),
        integration_type: Number(url.searchParams.get("integration_type") ?? 0),
        redirect_uri: null,
      });
    }
    const body = await asked();
    if (body.authorize !== true) return json({ message: "Invalid Form Body", code: 50035 }, 400);
    authorizations.push({ client_id: client, scope, integration_type: body.integration_type });
    // Adding the app, rather than signing in to a game.
    if (scope.split(" ").includes("applications.commands") && !url.searchParams.has("response_type")) {
      unadded.delete(client);
      return json({ location: "https://discord.com/oauth2/authorized" });
    }
    return json({ location: `https://${client}.discordsays.com/?code=game-code&state=${url.searchParams.get("state") ?? ""}` });
  }
  return null;
}

/** GET /oauth2/@me, which goes by a game's own token: null for another's. */
export function tokenOwner(req: Request, path: string, fake: Fake): Response | null {
  const token = req.headers.get("authorization")?.match(/^Bearer (.+)$/)?.[1];
  if (path !== "/oauth2/@me" || !token) return null;
  const known = authorizations.at(-1);
  if (token !== "game-token" || !known) return json({ message: "401: Unauthorized", code: 0 }, 401);
  const client = String(known.client_id);
  return json({
    application: { id: client, name: GAMES[client]!.name, description: "A game.", icon: null, bot_public: true },
    scopes: String(known.scope).split(" "),
    expires: new Date(Date.now() + 7 * 86400_000).toISOString(),
    user: fake.user(fake.me),
  });
}

/** The /_control requests about games, or null for any other. */
export async function gamesControl(req: Request, path: string, url: URL, users: Record<string, { id: string }>, fake: Fake): Promise<Response | null> {
  if (req.method === "GET" && path === "/_control/games") return json(requests);
  if (req.method === "POST" && path === "/_control/game-list-fails") {
    shelfFails = true;
    return new Response("the launcher's next answer is an error\n");
  }
  if (req.method === "POST" && path === "/_control/game-refuses") {
    refuse = Number(await req.text()) || 1;
    return new Response("the next start fails\n");
  }
  if (req.method === "POST" && path === "/_control/game") {
    const user = users[url.searchParams.get("user") ?? "bob"];
    const channel = url.searchParams.get("channel");
    const application = url.searchParams.get("app") ?? WORDLE;
    if (!user || !channel || !GAMES[application]) return new Response("name someone and a channel\n", { status: 400 });
    if (url.searchParams.has("stop")) {
      const game = instances.find((known) => known.application === application && known.channel === channel);
      if (game) leave(game, user.id, fake);
    } else {
      join(application, channel, user.id, `session-of-${user.id}`, fake);
    }
    return new Response("updated the game\n");
  }
  return null;
}
