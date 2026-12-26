import { useEffect, useState } from "react";
import { ConfirmDialog } from "../components/ConfirmDialog";
import { ProfileModal } from "../components/ProfileModal";
import {
  createProfile,
  deleteProfile,
  updateProfile,
} from "../lib/ipc";
import type { AppInfo, NewProfileInput, Profile, WorldCover } from "../lib/types";
import { WorldCoverImage } from "../components/WorldCoverImage";

interface WorldsViewProps {
  profiles: Profile[];
  covers: WorldCover[];
  loading: boolean;
  error: string | null;
  info: AppInfo | null;
  /** Incremented by Home's "Create your first world" action to open the create dialog. */
  createSignal: number;
  onRefresh: () => Promise<void>;
}

type ModalState =
  | { mode: "create" }
  | { mode: "edit"; profile: Profile }
  | null;

function formatCreated(unixSeconds: number): string {
  if (!Number.isFinite(unixSeconds) || unixSeconds <= 0) return "just now";
  try {
    return new Intl.DateTimeFormat(undefined, {
      month: "short",
      day: "numeric",
      year: "numeric",
    }).format(new Date(unixSeconds * 1000));
  } catch {
    return "recently";
  }
}

export function WorldsView({
  profiles,
  covers,
  loading,
  error,
  info,
  createSignal,
  onRefresh,
}: WorldsViewProps) {
  const [modal, setModal] = useState<ModalState>(null);
  const [deleting, setDeleting] = useState<Profile | null>(null);
  const [deleteBusy, setDeleteBusy] = useState(false);
  const [actionError, setActionError] = useState<string | null>(null);

  useEffect(() => {
    if (createSignal > 0) setModal({ mode: "create" });
  }, [createSignal]);

  const coverFor = (profileName: string) =>
    covers.find((c) => c.profile === profileName) ?? null;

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
    <section className="view active" data-view-panel="worlds">
      <div className="page-head">
        <h2 className="page-title">Worlds</h2>
        <span className="page-sub">
          Each world keeps its own Java version, Fabric loader, memory, mods, and
          snapshots.
        </span>
        <div className="page-actions">
          <button
            className="btn sm"
            type="button"
            disabled
            title="Importing existing worlds arrives in a later phase"
          >
            Import world
          </button>
          <button
            className="btn sm primary"
            type="button"
            onClick={() => setModal({ mode: "create" })}
          >
            <svg width="11" height="11" aria-hidden="true">
              <use href="#i-plus" />
            </svg>
            New world
          </button>
        </div>
      </div>

      <div className="panel world-list" id="worldList">
        {(error || actionError) && (
          <div className="alert" role="alert" style={{ padding: "12px 16px" }}>
            {actionError ?? error}
          </div>
        )}

        {loading ? (
          <div className="card-grid" aria-busy="true" style={{ padding: "4px 0" }}>
            {[0, 1, 2].map((i) => (
              <div key={i} className="skeleton" style={{ height: 80 }} />
            ))}
          </div>
        ) : profiles.length === 0 ? (
          <div className="empty" style={{ gridColumn: "1 / -1", padding: "32px 0" }}>
            <div className="empty-ico">
              <svg aria-hidden="true">
                <use href="#i-worlds" />
              </svg>
            </div>
            <div className="empty-title">No worlds yet</div>
            <p className="empty-copy">
              Create your first world profile. Nothing is downloaded until you
              start a session — just a name, a Minecraft version, and your
              settings.
            </p>
            <button
              className="btn primary sm"
              type="button"
              onClick={() => setModal({ mode: "create" })}
            >
              <svg width="11" height="11" aria-hidden="true">
                <use href="#i-plus" />
              </svg>
              Create your first world
            </button>
          </div>
        ) : (
          profiles.map((profile) => {
            const cover = coverFor(profile.name);
            return (
              <div key={profile.name} className="world-row">
                <WorldCoverImage
                  cover={cover}
                  name={profile.name}
                  className="row-thumb"
                  caption={false}
                />
                <div className="row-info">
                  <div className="row-name">
                    <b>{profile.name}</b>
                  </div>
                  <div className="row-meta">
                    {profile.mcVersion} &nbsp;·&nbsp; Fabric{" "}
                    {profile.fabricVersion || "Latest"} &nbsp;·&nbsp; {profile.ramGb} GB
                  </div>
                  <div className="row-tags">
                    <span className="tag">
                      <i />
                      {profile.crossplayEnabled ? "Cross-play on" : "Java only"}
                    </span>
                    <span className="tag">
                      <i />
                      Created {formatCreated(profile.createdAt)}
                    </span>
                  </div>
                </div>
                <div className="row-actions">
                  <button
                    className="btn sm row-edit"
                    type="button"
                    onClick={() => setModal({ mode: "edit", profile })}
                  >
                    Edit
                  </button>
                  <button
                    className="btn sm row-online"
                    type="button"
                    disabled
                    title="Available in Phase 3"
                  >
                    <svg width="13" height="13" aria-hidden="true">
                      <use href="#i-online" />
                    </svg>
                    Go Online
                  </button>
                  <button
                    className="btn sm row-play"
                    type="button"
                    disabled
                    title="Available in Phase 3"
                  >
                    <svg width="10" height="11" aria-hidden="true">
                      <use href="#i-play" />
                    </svg>
                    Play Solo
                  </button>
                  <button
                    className="btn sm"
                    type="button"
                    onClick={() => {
                      setActionError(null);
                      setDeleting(profile);
                    }}
                  >
                    Delete
                  </button>
                </div>
              </div>
            );
          })
        )}
      </div>

      {modal && (
        <ProfileModal
          mode={modal.mode}
          profile={modal.mode === "edit" ? modal.profile : undefined}
          info={info}
          onClose={() => setModal(null)}
          onSubmit={handleSubmit}
          onAlbumChanged={onRefresh}
          onRequestDelete={(profile) => {
            setModal(null);
            setDeleting(profile);
          }}
        />
      )}

      {deleting && (
        <ConfirmDialog
          title={`Delete "${deleting.name}"?`}
          message={
            <>
              This permanently deletes the profile{" "}
              <strong>{deleting.name}</strong> and its world save, server files,
              mods, and snapshots from this PC. This cannot be undone.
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
