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

export type ViewId = "home" | "worlds" | "mods" | "console" | "account" | "about";
