export interface Profile {
  name: string;
  mcVersion: string;
  fabricVersion: string;
  ramGb: number;
  crossplayEnabled: boolean;
  createdAt: number;
  /** File names stored inside the profile's `snapshots/` folder. */
  snapshots: string[];
}

export interface WorldSnapshot {
  fileName: string;
  /** Ready-to-render `data:image/...;base64,...` URL for the player's own screenshot. */
  dataUrl: string;
}

/** Newest snapshot for one world; drives shelf cards, list rows, and the Home hero. */
export interface WorldCover {
  profile: string;
  fileName: string;
  dataUrl: string;
}

export interface NewProfileInput {
  name: string;
  mcVersion: string;
  fabricVersion: string;
  ramGb: number;
  crossplayEnabled: boolean;
}

export interface UpdateProfileInput {
  newName?: string | null;
  mcVersion: string;
  fabricVersion: string;
  ramGb: number;
  crossplayEnabled: boolean;
}

export interface AppInfo {
  name: string;
  version: string;
  disclaimer: string;
  projectUrl: string;
  licenseUrl: string;
  defaultMcVersion: string;
  ramMinGb: number;
  ramMaxGb: number;
  ramDefaultGb: number;
}

/** Non-sensitive account view returned by Rust. Tokens never cross the IPC boundary. */
export interface Account {
  signedIn: boolean;
  username: string | null;
  uuid: string | null;
  skinUrl: string | null;
  ownershipVerified: boolean;
}

/** Prompt shown when Microsoft sign-in falls back to the device-code flow. */
export interface DeviceCodePrompt {
  userCode: string;
  verificationUri: string;
  message: string;
}

/** Snapshot of session state returned by Rust. */
export interface SessionSnapshot {
  state: "idle" | "starting" | "solo" | "online" | "stopping" | "crashed";
  profile: string | null;
  mode: string | null;
  running: boolean;
  /** Tunnel status (Phase 6). */
  tunnel: TunnelStatus | null;
}

/** One approved player. Java players own Minecraft: Java Edition; Bedrock
 *  players (mobile/console) own Minecraft: Bedrock Edition and sign in with
 *  Xbox Live — no Java account required. */
export interface AllowEntry {
  name: string;
  platform: "java" | "bedrock";
}

/** Per-world player allowlist. When enabled, only these players (plus the
 *  host) can join. */
export interface Allowlist {
  enabled: boolean;
  entries: AllowEntry[];
}

/** A mod search result from Modrinth. */
export interface ModSearchResult {
  id: string;
  title: string;
  description: string;
  iconUrl: string | null;
  downloads: number;
  followers: number;
  categories: string[];
  clientSide: boolean | null;
  serverSide: boolean | null;
  crossPlaySafety: "safe" | "unsafe" | "mixed";
}

/** One file in a Modrinth version. */
export interface ModVersionFile {
  url: string;
  filename: string;
  primary: boolean;
  size: number;
  hash: { sha1: string } | null;
}

/** A Modrinth version. */
export interface ModVersionResult {
  id: string;
  versionNumber: string;
  gameVersions: string[];
  loaders: string[];
  files: ModVersionFile[];
}

/** An installed mod on disk. */
export interface InstalledMod {
  filename: string;
  location: "server" | "client";
  size: number;
}

/** playit.gg tunnel status (Phase 6). */
export interface TunnelStatus {
  running: boolean;
  javaAddress: string | null;
  bedrockAddress: string | null;
  claimUrl: string | null;
}

/** MCXboxBroadcast bridge link status (Phase 4). */
export interface BridgeLinkStatus {
  linked: boolean;
  deviceCode: string | null;
  userCode: string | null;
  verificationUri: string | null;
  expiresAt: number | null;
}

export type ViewId = "home" | "worlds" | "mods" | "console" | "account" | "about";
