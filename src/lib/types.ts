export interface Profile {
  name: string;
  mcVersion: string;
  fabricVersion: string;
  ramGb: number;
  crossplayEnabled: boolean;
  createdAt: number;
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

export type ViewId = "worlds" | "mods" | "console" | "account" | "about";
