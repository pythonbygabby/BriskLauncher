import type { WorldCover } from "../lib/types";

interface WorldCoverImageProps {
  cover?: WorldCover | null;
  /** World name, used for the neutral placeholder's initial and alt text. */
  name: string;
  /** Visual slot: shelf card, list row, picker thumb, or Home hero. */
  className: string;
  /** Whether the neutral placeholder should spell out "No snapshot yet". */
  caption?: boolean;
}

/**
 * A world's picture is always one of the player's own in-game snapshots.
 * Brisk ships no per-world artwork, so a world without a snapshot shows a
 * plain, honest placeholder instead of an illustration.
 */
export function WorldCoverImage({ cover, name, className, caption = true }: WorldCoverImageProps) {
  if (cover) {
    return (
      <img
        className={className}
        src={cover.dataUrl}
        alt={`Latest snapshot from ${name}`}
        draggable={false}
      />
    );
  }
  const initial = name.trim().charAt(0).toUpperCase() || "?";
  return (
    <span className={`${className} cover-empty`} role="img" aria-label={`${name} has no snapshot yet`}>
      <b aria-hidden="true">{initial}</b>
      {caption && <i aria-hidden="true">No snapshot yet</i>}
    </span>
  );
}
