/**
 * Original Brisk Launcher icon set, drawn by hand for this project.
 * No Lucide, Heroicons, or other third-party icon library is used.
 */

interface IconProps {
  id: string;
  className?: string;
  size?: number;
}

/** Render one symbol from the sprite below via <use href="#id">. */
export function Icon({ id, className, size }: IconProps) {
  return (
    <svg width={size} height={size} className={className} aria-hidden="true" focusable="false">
      <use href={`#${id}`} />
    </svg>
  );
}

/** Inline SVG sprite. Mount exactly once, near the app root. */
export function IconSprite() {
  return (
    <svg
      width="0"
      height="0"
      aria-hidden="true"
      focusable="false"
      style={{ position: "absolute", width: 0, height: 0, overflow: "hidden" }}
    >
      <defs>
        {/* Brand mark: two slanted fins and a turquoise pixel. */}
        <symbol id="mark" viewBox="0 0 28 28">
          <path d="M2.5 23 11 5h5.5L8 23Z" fill="#FF6B1A" />
          <path d="M12.5 23 21 5h4.5L17 23Z" fill="#FFD1B5" />
          <rect x="23.2" y="20.4" width="2.6" height="2.6" fill="#20E0D0" />
        </symbol>

        {/* Navigation */}
        <symbol id="i-home" viewBox="0 0 20 20">
          <path d="M3 4.2h3.1v9.1h7.8V4.2H17V17H3Z" fill="currentColor" />
          <path d="M8.1 7.6h3.8v3.2H8.1z" fill="currentColor" opacity=".55" />
        </symbol>
        <symbol id="i-worlds" viewBox="0 0 20 20">
          <path d="M10 2.8 17.2 6.6 10 10.4 2.8 6.6Z" fill="currentColor" />
          <path
            d="m3.1 10 6.9 3.7L16.9 10l.8.4v1.4L10 15.7 2.3 11.8v-1.4Z"
            fill="currentColor"
            opacity=".62"
          />
          <path
            d="m3.1 14 6.9 3.7L16.9 14l.8.4v1.1L10 19.3 2.3 15.5v-1.1Z"
            fill="currentColor"
            opacity=".34"
          />
        </symbol>
        <symbol id="i-mods" viewBox="0 0 20 20">
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M6.2 2.5h7.6l3.7 3.7v7.6l-3.7 3.7H6.2L2.5 13.8V6.2ZM7.7 7.7h4.6v4.6H7.7Z"
            fill="currentColor"
          />
        </symbol>
        <symbol id="i-console" viewBox="0 0 20 20">
          <rect
            x="2.5"
            y="3.5"
            width="15"
            height="13"
            rx="2"
            fill="currentColor"
            fillOpacity=".14"
            stroke="currentColor"
            strokeWidth="1.5"
          />
          <path
            d="m6.1 7.4 2.9 2.6-2.9 2.6"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.7"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
          <path d="M10.4 12.6h3.6" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
        </symbol>
        <symbol id="i-account" viewBox="0 0 20 20">
          <path
            d="M10 2.6 16.5 5v5.5L10 17.4 3.5 10.5V5Z"
            fill="currentColor"
            fillOpacity=".14"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
          <circle cx="10" cy="8.4" r="1.75" fill="currentColor" />
          <path d="M10 10.1v3.1" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" />
        </symbol>
        <symbol id="i-about" viewBox="0 0 20 20">
          <path
            fillRule="evenodd"
            clipRule="evenodd"
            d="M10 2.4 11.7 8.3 17.6 10 11.7 11.7 10 17.6 8.3 11.7 2.4 10 8.3 8.3ZM10 8.4 8.8 10 10 11.6 11.2 10Z"
            fill="currentColor"
          />
        </symbol>

        {/* Actions */}
        <symbol id="i-play" viewBox="0 0 12 14">
          <path d="M2 1.4 10.8 7 2 12.6Z" fill="currentColor" />
          <path d="M2 1.4 10.8 7H2Z" fill="currentColor" opacity=".55" />
        </symbol>
        <symbol id="i-online" viewBox="0 0 16 16">
          <path d="M8 6.2 9.8 8 8 9.8 6.2 8Z" fill="currentColor" />
          <path
            d="M4.8 4.8a4.6 4.6 0 0 0 0 6.4M11.2 4.8a4.6 4.6 0 0 1 0 6.4"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
          <path
            d="M2.5 2.8a7.2 7.2 0 0 0 0 10.4M13.5 2.8a7.2 7.2 0 0 1 0 10.4"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.3"
            strokeLinecap="round"
            opacity=".45"
          />
        </symbol>
        <symbol id="i-chev" viewBox="0 0 16 16">
          <path
            d="m4 6 4 4 4-4"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </symbol>
        <symbol id="i-arrow" viewBox="0 0 12 12">
          <path
            d="M1.5 6h8M6.5 2.5 10 6l-3.5 3.5"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </symbol>
        <symbol id="i-ext" viewBox="0 0 12 12">
          <path
            d="M4.6 2H2.2v7.8H10V7.4M6.8 2H10v3.2M10 2 5.2 6.8"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.3"
            strokeLinecap="round"
            strokeLinejoin="round"
          />
        </symbol>
        <symbol id="i-plus" viewBox="0 0 12 12">
          <path
            d="M6 1.8v8.4M1.8 6h8.4"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinecap="round"
          />
        </symbol>
        <symbol id="i-close" viewBox="0 0 12 12">
          <path
            d="m2.4 2.4 7.2 7.2M9.6 2.4 2.4 9.6"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.4"
            strokeLinecap="round"
          />
        </symbol>
        <symbol id="i-mark" viewBox="0 0 28 28">
          <path d="M2.5 23 11 5h5.5L8 23Z" fill="#FF6B1A" />
          <path d="M12.5 23 21 5h4.5L17 23Z" fill="#FFD1B5" />
          <rect x="23.2" y="20.4" width="2.6" height="2.6" fill="#20E0D0" />
        </symbol>
        <symbol id="i-copy" viewBox="0 0 14 14">
          <rect x="2" y="2" width="10" height="10" rx="1.4" fill="none" stroke="currentColor" strokeWidth="1.4" />
          <path d="M4 4h6v6H4Z" fill="currentColor" opacity=".14" />
        </symbol>
        <symbol id="i-camera" viewBox="0 0 20 20">
          <path
            d="M3 6.4h3l1.2-1.8h5.6L14 6.4h3v9.2H3Z"
            fill="currentColor"
            fillOpacity=".14"
            stroke="currentColor"
            strokeWidth="1.5"
            strokeLinejoin="round"
          />
          <circle cx="10" cy="11" r="2.8" fill="none" stroke="currentColor" strokeWidth="1.5" />
        </symbol>

        {/* Window chrome */}
        <symbol id="i-win-min" viewBox="0 0 12 12">
          <path d="M1.6 6h8.8" fill="none" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" />
        </symbol>
        <symbol id="i-win-max" viewBox="0 0 12 12">
          <rect x="1.7" y="1.7" width="8.6" height="8.6" rx=".8" fill="none" stroke="currentColor" strokeWidth="1.2" />
        </symbol>
        <symbol id="i-win-close" viewBox="0 0 12 12">
          <path
            d="m2.1 2.1 7.8 7.8M9.9 2.1 2.1 9.9"
            fill="none"
            stroke="currentColor"
            strokeWidth="1.2"
            strokeLinecap="round"
          />
        </symbol>
      </defs>
    </svg>
  );
}
