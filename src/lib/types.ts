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
}

export type ViewId = "home" | "worlds" | "mods" | "console" | "account" | "about";
