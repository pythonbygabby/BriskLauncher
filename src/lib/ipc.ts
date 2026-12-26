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
import { DISCLAIMER, LICENSE_URL, PROJECT_URL } from "./brand";
import type {
  AppInfo,
  NewProfileInput,
  Profile,
  UpdateProfileInput,
} from "./types";

function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

/* -------------------------------------------------------------------------- */
/*  Browser-preview mock (dev only)                                           */
/* -------------------------------------------------------------------------- */

const MOCK_KEY = "brisk.preview.profiles.v1";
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
    return Array.isArray(parsed) ? (parsed as Profile[]) : [];
  } catch {
    return [];
  }
}

function mockWrite(profiles: Profile[]): void {
  localStorage.setItem(MOCK_KEY, JSON.stringify(profiles));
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

/* -------------------------------------------------------------------------- */
/*  Public API                                                                */
/* -------------------------------------------------------------------------- */

export async function getAppInfo(): Promise<AppInfo> {
  if (!inTauri()) return { ...MOCK_INFO };
  return invoke<AppInfo>("app_info");
}

export async function listProfiles(): Promise<Profile[]> {
  if (!inTauri()) {
    await wait(80);
    return mockRead().sort(
      (a, b) => a.createdAt - b.createdAt || a.name.localeCompare(b.name),
    );
  }
  return invoke<Profile[]>("list_profiles");
}

export async function createProfile(input: NewProfileInput): Promise<Profile> {
  if (!inTauri()) {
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
  if (!inTauri()) {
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
    };
    profiles[index] = updated;
    mockWrite(profiles);
    return updated;
  }
  return invoke<Profile>("update_profile", { name, input });
}

export async function deleteProfile(name: string): Promise<void> {
  if (!inTauri()) {
    await wait();
    const profiles = mockRead();
    const next = profiles.filter(
      (p) => p.name.toLowerCase() !== name.toLowerCase(),
    );
    if (next.length === profiles.length) {
      throw new Error(`World "${name}" was not found.`);
    }
    mockWrite(next);
    return;
  }
  return invoke<void>("delete_profile", { name });
}

/** Open an https link in the system browser (validated again on the Rust side). */
export async function openExternal(url: string): Promise<void> {
  if (!inTauri()) {
    window.open(url, "_blank", "noopener,noreferrer");
    return;
  }
  return invoke<void>("open_external", { url });
}
