/**
 * Typed wrappers around the Tauri IPC layer.
 *
 * Outside the Tauri runtime (plain `npm run dev` in a browser) the calls fall
 * back to a localStorage-backed mock so the interface can be previewed without
 * compiling the Rust side. The mock only lives in the webview preview: in the
 * real app every call goes straight to Rust, and no credential ever touches
 * this layer.
 */
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { DISCLAIMER, LICENSE_URL, PROJECT_URL } from "./brand";
import type {
  Account,
  Allowlist,
  AppInfo,
  BridgeLinkStatus,
  InstalledMod,
  ModSearchResult,
  ModVersionResult,
  SessionSnapshot,
  TunnelStatus,
  DeviceCodePrompt,
  NewProfileInput,
  Profile,
  UpdateProfileInput,
  WorldCover,
  WorldSnapshot,
} from "./types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/* -------------------------------------------------------------------------- */
/*  Browser-preview mock (dev only)                                           */
/* -------------------------------------------------------------------------- */

const MOCK_KEY = "brisk.preview.profiles.v1";
const MOCK_SNAPSHOT_KEY = "brisk.preview.snapshots.v1";
const MOCK_INFO: AppInfo = {
  name: "Brisk Launcher",
  version: "0.1.0",
  disclaimer: DISCLAIMER,
  projectUrl: PROJECT_URL,
  licenseUrl: LICENSE_URL,
  defaultMcVersion: "1.21.4",
  ramMinGb: 2,
  ramMaxGb: 16,
  ramDefaultGb: 4,
};

function mockRead(): Profile[] {
  try {
    const raw = localStorage.getItem(MOCK_KEY);
    if (!raw) return [];
    const parsed: unknown = JSON.parse(raw);
    if (!Array.isArray(parsed)) return [];
    return (parsed as Profile[]).map((p) => ({
      ...p,
      snapshots: Array.isArray(p.snapshots) ? p.snapshots : [],
    }));
  } catch {
    return [];
  }
}

function mockWrite(profiles: Profile[]): void {
  localStorage.setItem(MOCK_KEY, JSON.stringify(profiles));
}

function mockSnapshotRead(): Record<string, WorldSnapshot[]> {
  try {
    const raw = sessionStorage.getItem(MOCK_SNAPSHOT_KEY);
    if (!raw) return {};
    const parsed: unknown = JSON.parse(raw);
    if (!parsed || typeof parsed !== "object" || Array.isArray(parsed)) return {};
    return parsed as Record<string, WorldSnapshot[]>;
  } catch {
    return {};
  }
}

function mockSnapshotWrite(all: Record<string, WorldSnapshot[]>): void {
  try {
    sessionStorage.setItem(MOCK_SNAPSHOT_KEY, JSON.stringify(all));
  } catch {
    // Preview-only storage can hit quota limits with very large screenshots.
    // The real app writes to disk instead, so this never affects production.
  }
}

function snapshotKey(profileName: string): string {
  return profileName.trim().toLowerCase();
}

function mockSnapshotsFor(profileName: string): WorldSnapshot[] {
  return mockSnapshotRead()[snapshotKey(profileName)] ?? [];
}

const wait = (ms = 120) => new Promise<void>((resolve) => setTimeout(resolve, ms));

function mockValidateInput(
  input: NewProfileInput | UpdateProfileInput,
  profiles: Profile[],
  ignoreName?: string,
): string | null {
  const name = "name" in input ? input.name : (input.newName ?? ignoreName ?? "");
  const trimmed = name.trim();
  if (!trimmed) return "World name cannot be empty.";
  if (trimmed.length > 40) return "World name must be 40 characters or fewer.";
  if (/[\/\\:*?"<>|.]/.test(trimmed)) {
    return "World name can't contain / \\ : * ? \" < > | or dots.";
  }
  const duplicate = profiles.some(
    (p) =>
      p.name.toLowerCase() === trimmed.toLowerCase() &&
      (!ignoreName || p.name.toLowerCase() !== ignoreName.toLowerCase()),
  );
  if (duplicate) return `A world named "${trimmed}" already exists.`;
  if (!input.mcVersion.trim()) return "Minecraft version cannot be empty.";
  if (input.ramGb < 2 || input.ramGb > 16) {
    return "RAM must be between 2 GB and 16 GB.";
  }
  return null;
}

function readFileAsDataUrl(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(String(reader.result));
    reader.onerror = () => reject(reader.error ?? new Error("Could not read that image."));
    reader.readAsDataURL(file);
  });
}

/* -------------------------------------------------------------------------- */
/*  Public API                                                                */
/* -------------------------------------------------------------------------- */

export async function getAppInfo(): Promise<AppInfo> {
  if (!isTauriRuntime()) return { ...MOCK_INFO };
  return invoke<AppInfo>("app_info");
}

export async function listProfiles(): Promise<Profile[]> {
  if (!isTauriRuntime()) {
    await wait(80);
    return mockRead().sort(
      (a, b) => a.createdAt - b.createdAt || a.name.localeCompare(b.name),
    );
  }
  return invoke<Profile[]>("list_profiles");
}

export async function createProfile(input: NewProfileInput): Promise<Profile> {
  if (!isTauriRuntime()) {
    await wait();
    const profiles = mockRead();
    const problem = mockValidateInput(input, profiles);
    if (problem) throw new Error(problem);
    const profile: Profile = {
      name: input.name.trim(),
      mcVersion: input.mcVersion.trim(),
      fabricVersion: input.fabricVersion.trim(),
      ramGb: input.ramGb,
      crossplayEnabled: input.crossplayEnabled,
      createdAt: Math.floor(Date.now() / 1000),
      snapshots: [],
    };
    mockWrite([...profiles, profile]);
    return profile;
  }
  return invoke<Profile>("create_profile", { input });
}

export async function updateProfile(
  name: string,
  input: UpdateProfileInput,
): Promise<Profile> {
  if (!isTauriRuntime()) {
    await wait();
    const profiles = mockRead();
    const index = profiles.findIndex(
      (p) => p.name.toLowerCase() === name.toLowerCase(),
    );
    if (index === -1) throw new Error(`World "${name}" was not found.`);
    const problem = mockValidateInput(input, profiles, name);
    if (problem) throw new Error(problem);
    const current = profiles[index];
    const updated: Profile = {
      ...current,
      name: (input.newName ?? current.name).trim(),
      mcVersion: input.mcVersion.trim(),
      fabricVersion: input.fabricVersion.trim(),
      ramGb: input.ramGb,
      crossplayEnabled: input.crossplayEnabled,
      snapshots: current.snapshots ?? [],
    };
    profiles[index] = updated;
    mockWrite(profiles);
    if (current.name.toLowerCase() !== updated.name.toLowerCase()) {
      const all = mockSnapshotRead();
      const oldKey = snapshotKey(current.name);
      if (all[oldKey]) {
        all[snapshotKey(updated.name)] = all[oldKey];
        delete all[oldKey];
        mockSnapshotWrite(all);
      }
    }
    return updated;
  }
  return invoke<Profile>("update_profile", { name, input });
}

export async function deleteProfile(name: string): Promise<void> {
  if (!isTauriRuntime()) {
    await wait();
    const profiles = mockRead();
    const next = profiles.filter(
      (p) => p.name.toLowerCase() !== name.toLowerCase(),
    );
    if (next.length === profiles.length) {
      throw new Error(`World "${name}" was not found.`);
    }
    mockWrite(next);
    const all = mockSnapshotRead();
    delete all[snapshotKey(name)];
    mockSnapshotWrite(all);
    return;
  }
  return invoke<void>("delete_profile", { name });
}

/**
 * Attach a player-supplied screenshot to a world. Rust validates the image
 * format by magic bytes, stores it in the profile's `snapshots/` folder, and
 * returns the updated profile.
 */
export async function addWorldSnapshot(
  profileId: string,
  file: File,
): Promise<Profile> {
  if (!isTauriRuntime()) {
    await wait();
    if (!/^image\/(png|jpeg|webp)$/.test(file.type)) {
      throw new Error("Only PNG, JPEG, and WebP snapshots are supported.");
    }
    if (file.size > 12 * 1024 * 1024) {
      throw new Error("Snapshots must be 12 MB or smaller.");
    }
    const dataUrl = await readFileAsDataUrl(file);
    const ext = file.type === "image/png" ? "png" : file.type === "image/webp" ? "webp" : "jpg";
    const fileName = `snap-${Date.now()}-${Math.floor(Math.random() * 10000)}.${ext}`;
    const all = mockSnapshotRead();
    const key = snapshotKey(profileId);
    all[key] = [...(all[key] ?? []), { fileName, dataUrl }];
    mockSnapshotWrite(all);
    const profiles = mockRead();
    const index = profiles.findIndex((p) => p.name.toLowerCase() === key);
    if (index === -1) throw new Error(`World "${profileId}" was not found.`);
    const updated: Profile = {
      ...profiles[index],
      snapshots: [...(profiles[index].snapshots ?? []), fileName],
    };
    profiles[index] = updated;
    mockWrite(profiles);
    return updated;
  }
  const buffer = await file.arrayBuffer();
  return invoke<Profile>("add_world_snapshot", {
    profileId,
    bytes: Array.from(new Uint8Array(buffer)),
  });
}

/** Snapshot data URLs for a world, in the order they were added. */
export async function listWorldSnapshots(profileId: string): Promise<WorldSnapshot[]> {
  if (!isTauriRuntime()) return mockSnapshotsFor(profileId);
  return invoke<WorldSnapshot[]>("list_world_snapshots", { profileId });
}

/**
 * The newest snapshot for each world that has one. Preview mode derives the
 * same list from its in-session snapshot store.
 */
export async function listWorldCovers(): Promise<WorldCover[]> {
  if (!isTauriRuntime()) {
    const covers: WorldCover[] = [];
    for (const profile of mockRead()) {
      const album = mockSnapshotsFor(profile.name);
      const latest = album[album.length - 1];
      if (latest) {
        covers.push({ profile: profile.name, fileName: latest.fileName, dataUrl: latest.dataUrl });
      }
    }
    return covers;
  }
  return invoke<WorldCover[]>("list_world_covers");
}

export async function removeWorldSnapshot(
  profileId: string,
  fileName: string,
): Promise<Profile> {
  if (!isTauriRuntime()) {
    await wait(60);
    const all = mockSnapshotRead();
    const key = snapshotKey(profileId);
    all[key] = (all[key] ?? []).filter((s) => s.fileName !== fileName);
    mockSnapshotWrite(all);
    const profiles = mockRead();
    const index = profiles.findIndex((p) => p.name.toLowerCase() === key);
    if (index === -1) throw new Error(`World "${profileId}" was not found.`);
    const updated: Profile = {
      ...profiles[index],
      snapshots: (profiles[index].snapshots ?? []).filter((f) => f !== fileName),
    };
    profiles[index] = updated;
    mockWrite(profiles);
    return updated;
  }
  return invoke<Profile>("remove_world_snapshot", { profileId, fileName });
}

/** Open an https link in the system browser (validated again on the Rust side). */
export async function openExternal(url: string): Promise<void> {
  if (!isTauriRuntime()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  return invoke<void>("open_external", { url });
}

/* -------------------------------------------------------------------------- */
/*  Official Microsoft account (Phase 2)                                      */
/* -------------------------------------------------------------------------- */

const MOCK_SIGNED_OUT: Account = {
  signedIn: false,
  username: null,
  uuid: null,
  skinUrl: null,
  ownershipVerified: false,
};

/**
 * Current account state. When a Microsoft refresh token is stored in Windows
 * Credential Manager, Rust silently refreshes the Minecraft session here.
 */
export async function getAccount(): Promise<Account> {
  if (!isTauriRuntime()) return { ...MOCK_SIGNED_OUT };
  return invoke<Account>("get_account");
}

/**
 * Start official Microsoft OAuth 2.0 sign-in (Authorization Code + PKCE in the
 * system browser, device-code fallback). Resolves once the Xbox Live → XSTS →
 * Minecraft chain and ownership check succeed.
 */
export async function signIn(): Promise<Account> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Microsoft sign-in is only available in the Brisk Launcher desktop app.",
    );
  }
  return invoke<Account>("sign_in");
}

/** Forget the in-memory session and delete the refresh token from Windows Credential Manager. */
export async function signOut(): Promise<Account> {
  if (!isTauriRuntime()) return { ...MOCK_SIGNED_OUT };
  return invoke<Account>("sign_out");
}

/**
 * Subscribe to device-code prompts emitted when sign-in falls back to the
 * device-code flow. The handler receives `null` when the prompt is cleared.
 */
export function onDeviceCode(
  handler: (prompt: DeviceCodePrompt | null) => void,
): () => void {
  if (!isTauriRuntime()) return () => {};
  const unlistenPrompt = listen<DeviceCodePrompt>("auth://device-code", (event) => {
    handler(event.payload);
  });
  const unlistenClear = listen("auth://device-code-cleared", () => {
    handler(null);
  });
  return () => {
    void unlistenPrompt.then((dispose) => dispose());
    void unlistenClear.then((dispose) => dispose());
  };
}

/* -------------------------------------------------------------------------- */
/*  Session management (Phase 3)                                              */
/* -------------------------------------------------------------------------- */

/** Current session state snapshot. */
export async function getSessionState(): Promise<SessionSnapshot> {
  if (!isTauriRuntime()) {
    return {
      state: "idle",
      profile: null,
      mode: null,
      running: false,
      tunnel: null,
    };
  }
  return invoke<SessionSnapshot>("get_session_state");
}

/**
 * Start a session for a profile: "solo" or "online".
 * Requires a signed-in, ownership-verified Microsoft account.
 */
export async function startSession(
  profile: string,
  mode: "solo" | "online",
): Promise<SessionSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Sessions are only available in the Brisk Launcher desktop app.",
    );
  }
  return invoke<SessionSnapshot>("start_session", { profile, mode });
}

/** Stop the running session. */
export async function stopSession(): Promise<SessionSnapshot> {
  if (!isTauriRuntime()) {
    return {
      state: "idle",
      profile: null,
      mode: null,
      running: false,
      tunnel: null,
    };
  }
  return invoke<SessionSnapshot>("stop_session");
}

/** Send a command to the running server's stdin. */
export async function sendConsoleCommand(command: string): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("send_console_command", { command });
}

/**
 * Subscribe to session state changes (`session://state` events from Rust).
 */
export function onSessionState(
  handler: (snapshot: SessionSnapshot) => void,
): () => void {
  if (!isTauriRuntime()) return () => {};
  const unlisten = listen<SessionSnapshot>("session://state", (event) => {
    handler(event.payload);
  });
  return () => {
    void unlisten.then((dispose) => dispose());
  };
}

/**
 * Subscribe to server log lines (`session://log` events from Rust).
 */
export function onSessionLog(handler: (line: string) => void): () => void {
  if (!isTauriRuntime()) return () => {};
  const unlisten = listen<string>("session://log", (event) => {
    handler(event.payload);
  });
  return () => {
    void unlisten.then((dispose) => dispose());
  };
}

/* -------------------------------------------------------------------------- */
/*  Player allowlist                                                          */
/* -------------------------------------------------------------------------- */

const mockAllowlists = new Map<string, Allowlist>();

/** Read a world's player allowlist. */
export async function getAllowlist(profile: string): Promise<Allowlist> {
  if (!isTauriRuntime()) {
    return mockAllowlists.get(profile) ?? { enabled: false, entries: [] };
  }
  return invoke<Allowlist>("get_allowlist", { profile });
}

/** Validate and save a world's player allowlist. */
export async function setAllowlist(
  profile: string,
  allowlist: Allowlist,
): Promise<Allowlist> {
  if (!isTauriRuntime()) {
    const cleaned: Allowlist = {
      enabled: allowlist.enabled,
      entries: allowlist.entries.map((entry) => ({
        ...entry,
        platform: entry.platform === "bedrock" ? "bedrock" : "java",
      })),
    };
    mockAllowlists.set(profile, cleaned);
    return cleaned;
  }
  return invoke<Allowlist>("set_allowlist", { profile, allowlist });
}

/* -------------------------------------------------------------------------- */
/*  Modrinth mod browser & smart mod router (Phase 5)                         */
/* -------------------------------------------------------------------------- */

/** Search Modrinth for Fabric mods matching the query. */
export async function searchMods(
  query: string,
  facets?: string[],
): Promise<ModSearchResult[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<ModSearchResult[]>("search_mods", {
    query,
    facets: facets ?? [],
  });
}

/** List available versions for a mod, filtered by game version and loader. */
export async function getModVersions(
  modId: string,
  gameVersion: string,
  loader: string,
): Promise<ModVersionResult[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<ModVersionResult[]>("get_mod_versions", {
    modId,
    gameVersion,
    loader,
  });
}

/** Install a mod version file into a profile. Routes server/client automatically. */
export async function installMod(
  profile: string,
  modId: string,
  versionId: string,
  fileIndex: number,
  preferServer?: boolean,
): Promise<InstalledMod> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Mod installation is only available in the Brisk Launcher desktop app.",
    );
  }
  return invoke<InstalledMod>("install_mod", {
    profile,
    modId,
    versionId,
    fileIndex,
    preferServer: preferServer ?? true,
  });
}

/** Remove an installed mod from a profile. */
export async function removeMod(
  profile: string,
  filename: string,
  location: "server" | "client",
): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("remove_mod", { profile, filename, location });
}

/** List installed mods for a profile. */
export async function listInstalledMods(
  profile: string,
): Promise<InstalledMod[]> {
  if (!isTauriRuntime()) return [];
  return invoke<InstalledMod[]>("list_installed_mods", { profile });
}

/* -------------------------------------------------------------------------- */
/*  First-run onboarding (Phase 7)                                            */
/* -------------------------------------------------------------------------- */

/** Returns true if this is the very first launch of the app. */
export async function checkFirstRun(): Promise<boolean> {
  if (!isTauriRuntime()) return false;
  return invoke<boolean>("check_first_run");
}

/** Marks the first run as seen so the onboarding is not shown again. */
export async function markFirstRunSeen(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("mark_first_run_seen");
}

/* -------------------------------------------------------------------------- */
/*  playit.gg tunnel & Go Online / Go Offline (Phase 6)                       */
/* -------------------------------------------------------------------------- */

/** Start the tunnel for an already-running session (Go Online). */
export async function goOnline(): Promise<SessionSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Go Online is only available in the Brisk Launcher desktop app.",
    );
  }
  return invoke<SessionSnapshot>("go_online");
}

/** Stop the tunnel and return to Solo mode (Go Offline). */
export async function goOffline(): Promise<SessionSnapshot> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Go Offline is only available in the Brisk Launcher desktop app.",
    );
  }
  return invoke<SessionSnapshot>("go_offline");
}

/** Get the current tunnel status. */
export async function getTunnelStatus(): Promise<TunnelStatus> {
  if (!isTauriRuntime()) {
    return {
      running: false,
      javaAddress: null,
      bedrockAddress: null,
      claimUrl: null,
    };
  }
  return invoke<TunnelStatus>("get_tunnel_status");
}

/**
 * Subscribe to tunnel status changes (`tunnel://status` events from Rust).
 */
export function onTunnelStatus(
  handler: (status: TunnelStatus) => void,
): () => void {
  if (!isTauriRuntime()) return () => {};
  const unlisten = listen<TunnelStatus>("tunnel://status", (event) => {
    handler(event.payload);
  });
  return () => {
    void unlisten.then((dispose) => dispose());
  };
}

/* -------------------------------------------------------------------------- */
/*  MCXboxBroadcast bridge linking (Phase 4)                                  */
/* -------------------------------------------------------------------------- */

const MOCK_BRIDGE_STATUS: BridgeLinkStatus = {
  linked: false,
  deviceCode: null,
  userCode: null,
  verificationUri: null,
  expiresAt: null,
};

/** Get the MCXboxBroadcast bridge link status. */
export async function getBridgeStatus(): Promise<BridgeLinkStatus> {
  if (!isTauriRuntime()) return { ...MOCK_BRIDGE_STATUS };
  return invoke<BridgeLinkStatus>("get_bridge_status");
}

/**
 * Start the MCXboxBroadcast device-code linking flow.
 * Opens Microsoft's device-login page and returns the status to display.
 */
export async function linkBridge(): Promise<BridgeLinkStatus> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Bridge linking is only available in the Brisk Launcher desktop app.",
    );
  }
  return invoke<BridgeLinkStatus>("link_bridge");
}

/** Unlink the MCXboxBroadcast bridge (clear stored link status). */
export async function unlinkBridge(): Promise<void> {
  if (!isTauriRuntime()) return;
  return invoke<void>("unlink_bridge");
}

/**
 * Subscribe to bridge status changes (`bridge://status` events from Rust).
 */
export function onBridgeStatus(
  handler: (status: BridgeLinkStatus | null) => void,
): () => void {
  if (!isTauriRuntime()) return () => {};
  const unlisten = listen<BridgeLinkStatus>("bridge://status", (event) => {
    handler(event.payload);
  });
  return () => {
    void unlisten.then((dispose) => dispose());
  };
}
