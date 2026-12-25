// A game for testing Kairo's game window: a page that does what Discord's
// games do, with Discord's own Embedded App SDK, and lists how each step
// went. The SDK reads every answer against Discord's schema, so an answer in
// the wrong shape shows as a failed step. See README.md.
import { DiscordSDK, Events, patchUrlMappings } from "@discord/embedded-app-sdk";

const app = location.hostname.split(".")[0]!;
const list = document.getElementById("steps")!;
const results: Record<string, unknown> = {};
(window as any).results = results;

function say(step: string, went: "ok" | "failed", what: unknown) {
  const line = document.createElement("li");
  const shown = typeof what === "string" ? what : JSON.stringify(what);
  line.className = went;
  line.textContent = `${step}: ${shown ?? "done"}`.slice(0, 160);
  list.append(line);
  results[step] = went === "ok" ? (what ?? true) : { failed: what };
}

async function step(name: string, run: () => Promise<unknown>): Promise<any> {
  try {
    const answer = await Promise.race([
      run(),
      new Promise((_, late) => setTimeout(() => late(new Error("no answer")), 30_000)),
    ]);
    say(name, "ok", answer);
    return answer;
  } catch (error: any) {
    say(name, "failed", error?.message ?? error);
  }
}

// As a game's page does: requests to its own server go through /.proxy/.
patchUrlMappings([{ prefix: "/server", target: "game.example" }]);

const sdk = new DiscordSDK(app);
document.getElementById("app")!.textContent = `${app} in ${sdk.channelId}`;

await step("ready", () => sdk.ready());
await step("hardware", () => sdk.commands.encourageHardwareAcceleration());
await step("config", () => sdk.commands.setConfig({ use_interactive_pip: false }));
await step("orientation", () => sdk.commands.setOrientationLockState({ lock_state: 1 }));
await step("platform", () => sdk.commands.getPlatformBehaviors());
let players = 0;
await step("follow players", async () => {
  await sdk.subscribe(Events.ACTIVITY_INSTANCE_PARTICIPANTS_UPDATE, ({ participants }) => {
    players = participants.length;
    results.players = participants.map((one) => one.nickname ?? one.global_name ?? one.username);
    document.getElementById("players")!.textContent = (results.players as string[]).join(", ");
  });
});
await step("follow layout", async () => {
  await sdk.subscribe(Events.ACTIVITY_LAYOUT_MODE_UPDATE, ({ layout_mode }) => {
    results.layout = layout_mode;
  });
});
await step("players at first", async () => (await sdk.commands.getActivityInstanceConnectedParticipants()).participants.length);

async function signIn() {
  const allowed = await step("authorize", () =>
    sdk.commands.authorize({
      client_id: app,
      response_type: "code",
      state: "",
      prompt: "none",
      scope: ["identify", "guilds", "guilds.members.read", "rpc.voice.read", "rpc.activities.write"],
    }),
  );
  if (!allowed) return;
  // A game's server trades the code for a token here.
  await step("authenticate", () => sdk.commands.authenticate({ access_token: "game-token" }));
  await step("locale", () => sdk.commands.userSettingsGetLocale());
  if (sdk.channelId) await step("channel", () => sdk.commands.getChannel({ channel_id: sdk.channelId! }));
  await step("permissions", async () => String((await sdk.commands.getChannelPermissions()).permissions));
  await step("activity", () => sdk.commands.setActivity({ activity: { type: 0, details: "Guessing", state: "In a game" } }));
  await step("things bought", () => sdk.commands.getEntitlements());
  await step("things sold", () => sdk.commands.getSkus());
  await step("follow voice", async () => {
    await sdk.subscribe(Events.VOICE_STATE_UPDATE, (state) => {
      results.voice = [...((results.voice as string[]) ?? []), state.nick];
    }, { channel_id: sdk.channelId! });
  });
  if (sdk.guildId) {
    await step("follow my profile", async () => {
      await sdk.subscribe(Events.CURRENT_GUILD_MEMBER_UPDATE, (member) => {
        results.member = member.user_id;
      }, { guild_id: sdk.guildId! });
    });
  }
  await step("follow me", async () => {
    await sdk.subscribe(Events.CURRENT_USER_UPDATE, (user) => {
      results.me = user.username;
    });
  });
  // A denied command fails, and the game goes on.
  await step("friends are refused", async () => {
    try {
      await sdk.commands.getRelationships();
    } catch (error: any) {
      return `code ${error.code}`;
    }
    throw new Error("they weren't");
  });
}

/** The picture last uploaded, for sharing it. */
let picture = "";

const press = (id: string, run: () => void) => document.getElementById(id)!.addEventListener("click", run);
press("link", () => void step("link", () => sdk.commands.openExternalLink({ url: "https://example.com/rules?page=1" })));
press("sign-in", () => void signIn());
press("share-link", () => void step("share link", () => sdk.commands.shareLink({ message: "I won! @everyone come play", custom_id: "round 7" })));
press("invite", () => void step("invite", () => sdk.commands.openInviteDialog()));
press("upload", () => void step("upload", async () => (picture = (await sdk.commands.initiateImageUpload()).image_url)));
press("share-picture", () => void step("share picture", () => sdk.commands.openShareMomentDialog({ mediaUrl: picture })));
press("ad", () => void window.open("https://example.com/ad"));
press("leave", () => sdk.close(1000 as any, "bye"));
let presses = 0;
press("count", () => {
  results.presses = ++presses;
  document.getElementById("count")!.textContent = `Pressed ${presses}`;
});
let typed = "";
window.addEventListener("keydown", (event) => {
  if (event.key.length === 1) typed += event.key;
  results.typed = typed;
  document.getElementById("typed")!.textContent = typed;
});

await signIn();
console.log("the test game is ready");
say("finished", "ok", `${players} playing`);
