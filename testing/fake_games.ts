// Discord's games (Activities) for testing/fake_discord.ts: each starts with
// its app's Entry Point command, POST /activities only joins one going on, and
// each change tells the gateway EMBEDDED_ACTIVITY_UPDATE_V2, in Discord's
// shapes (https://docs.discord.food/resources/application). Gartic Phone's app
// has to be added first: until POST /oauth2/authorize adds it to Alice's
// account, its command index is refused. A game's page signs in with the
// token "game-token", which GET /oauth2/@me knows as Alice's.
//
// GET /_control/games lists each request a client made about a game, oldest
// first: its method, path and body. POST
// /_control/game?user=bob&channel=ID[&app=ID] makes someone play in a
// channel, or with &stop leave, and POST /_control/game-refuses makes the
// next start fail with the reason_code in its body.

const WORDLE = "1211781489931452447";
const GARTIC = "1007373802981822582";
// `handler` is the command's: 1 when the app answers it, 2 when Discord does.
export const GAMES: Record<string, { name: string; handler: 1 | 2 }> = {
  [WORDLE]: { name: "Wordle", handler: 1 },
  [GARTIC]: { name: "Gartic Phone", handler: 2 },
  "1400000000000000990": { name: "Chess", handler: 2 },
};
/** The games whose app has to be added first, and isn't yet. */
const unadded = new Set([GARTIC]);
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
};

const instances: Instance[] = [];
const requests: { method: string; path: string; body: unknown }[] = [];
const authorizations: Record<string, unknown>[] = [];
let refuse: number | null = null;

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
  if (method === "GET" && (m = path.match(/^\/oauth2\/applications\/(\d+)\/rpc$/)) && GAMES[m[1]!]) {
    return json({ id: m[1], name: GAMES[m[1]!]!.name, description: "", icon: null, integration_types_config: { "0": {}, "1": {} } });
  }
  if (method === "GET" && (m = path.match(/^\/applications\/(\d+)\/application-command-index$/))) {
    const game = GAMES[m[1]!];
    if (!game) return unknown();
    await asked();
    if (unadded.has(m[1]!)) return json({ message: "Missing Access", code: 50001 }, 403);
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
