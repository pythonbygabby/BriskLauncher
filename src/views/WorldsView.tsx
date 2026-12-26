import { useState } from "react";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { ProfileModal } from "../components/ProfileModal";
import { createProfile, deleteProfile, updateProfile } from "../lib/ipc";
import type { AppInfo, NewProfileInput, Profile } from "../lib/types";

interface WorldsViewProps {
  profiles: Profile[];
  loading: boolean;
  error: string | null;
  info: AppInfo | null;
  onRefresh: () => Promise<void>;
}

type ModalState = { mode: "create" } | { mode: "edit"; profile: Profile } | null;

function formatCreated(unixSeconds: number): string {
  if (!Number.isFinite(unixSeconds) || unixSeconds <= 0) return "just now";
  try {
    return new Intl.DateTimeFormat(undefined, { month: "short", day: "numeric", year: "numeric" }).format(
      new Date(unixSeconds * 1000),
    );
  } catch {
    return "recently";
  }
}

export function WorldsView({ profiles, loading, error, info, onRefresh }: WorldsViewProps) {
  const [modal, setModal] = useState<ModalState>(null);
  const [deleting, setDeleting] = useState<Profile | null>(null);
  const [deleteBusy, setDeleteBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  async function handleSubmit(values: NewProfileInput) {
    if (modal?.mode === "edit") {
      await updateProfile(modal.profile.name, {
        newName: values.name,
        mcVersion: values.mcVersion,
        fabricVersion: values.fabricVersion,
        ramGb: values.ramGb,
        crossplayEnabled: values.crossplayEnabled,
      });
    } else {
      await createProfile(values);
    }
    await onRefresh();
    setModal(null);
  }

  async function handleDelete() {
    if (!deleting) return;
    setDeleteBusy(true);
    setActionError(null);
    try {
      await deleteProfile(deleting.name);
      setDeleting(null);
      await onRefresh();
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setDeleteBusy(false);
    }
  }

  return (
    <section className="view">
      <header className="view-header">
        <div>
          <h1>Worlds</h1>
          <p className="view-subtitle">
            Each world is its own server, save, and mod list. Play alone in <strong>Solo</strong>, or open it to
            friends with <strong>Go Online</strong>.
          </p>
        </div>
        <button type="button" className="btn btn-primary" onClick={() => setModal({ mode: "create" })}>
          <span aria-hidden="true">＋</span> New World
        </button>
      </header>

      <div className="notice">
        <span className="notice-dot" aria-hidden="true" />
        <span>
          <strong>Phase 1 preview:</strong> creating, editing, and removing world profiles works today. Launching
          a session (Play Solo / Go Online) arrives with Phase 3.
        </span>
      </div>

      {(error || actionError) && (
        <div className="alert alert-error" role="alert">
          {actionError ?? error}
        </div>
      )}

      {loading ? (
        <div className="card-grid" aria-busy="true">
          {[0, 1].map((i) => (
            <div key={i} className="card skeleton" />
          ))}
        </div>
      ) : profiles.length === 0 ? (
        <div className="empty-state">
          <div className="empty-art" aria-hidden="true">
            <svg viewBox="0 0 64 64">
              <circle cx="32" cy="32" r="24" />
              <path d="M14 30h36M14 38h36M32 8c7 7 10.5 15 10.5 24S39 49 32 58C25 49 21.5 41 21.5 32S25 15 32 8Z" />
            </svg>
          </div>
          <h2>No worlds yet</h2>
          <p>
            Create your first world profile. Nothing is downloaded until you start a session — for now a profile is
            just a name, a Minecraft version, and your settings.
          </p>
          <button type="button" className="btn btn-primary" onClick={() => setModal({ mode: "create" })}>
            Create your first world
          </button>
        </div>
      ) : (
        <div className="card-grid">
          {profiles.map((profile) => (
            <article key={profile.name} className="card profile-card">
              <div className="card-top">
                <div className="card-title-row">
                  <span className="card-glyph" aria-hidden="true">
                    {profile.name.charAt(0).toUpperCase()}
                  </span>
                  <div>
                    <h2 className="card-title">{profile.name}</h2>
                    <span className="card-meta">Created {formatCreated(profile.createdAt)}</span>
                  </div>
                </div>
                <span className={`pill ${profile.crossplayEnabled ? "pill-accent" : "pill-muted"}`}>
                  {profile.crossplayEnabled ? "Cross-play on" : "Java only"}
                </span>
              </div>

              <dl className="spec-list">
                <div>
                  <dt>Minecraft</dt>
                  <dd>{profile.mcVersion}</dd>
                </div>
                <div>
                  <dt>Fabric</dt>
                  <dd>{profile.fabricVersion || "Latest stable"}</dd>
                </div>
                <div>
                  <dt>RAM</dt>
                  <dd>{profile.ramGb} GB</dd>
                </div>
              </dl>

              <div className="card-actions">
                <button type="button" className="btn btn-primary btn-sm" disabled title="Available in Phase 3">
                  Play Solo
                </button>
                <button type="button" className="btn btn-outline btn-sm" disabled title="Available in Phase 3">
                  Start Online
                </button>
                <span className="card-spacer" />
                <button type="button" className="btn btn-ghost btn-sm" onClick={() => setModal({ mode: "edit", profile })}>
                  Edit
                </button>
                <button
                  type="button"
                  className="btn btn-ghost btn-sm btn-danger-text"
                  onClick={() => {
                    setActionError(null);
                    setDeleting(profile);
                  }}
                >
                  Delete
                </button>
              </div>
            </article>
          ))}
        </div>
      )}

      {modal && (
        <ProfileModal
          mode={modal.mode}
          profile={modal.mode === "edit" ? modal.profile : undefined}
          info={info}
          onClose={() => setModal(null)}
          onSubmit={handleSubmit}
        />
      )}

      {deleting && (
        <ConfirmDialog
          title={`Delete "${deleting.name}"?`}
          message={
            <>
              This permanently deletes the profile <strong>{deleting.name}</strong> and its world save, server files,
              and mods from this PC. This cannot be undone.
            </>
          }
          confirmLabel="Delete World"
          busy={deleteBusy}
          onCancel={() => setDeleting(null)}
          onConfirm={() => void handleDelete()}
        />
      )}
    </section>
  );
}
