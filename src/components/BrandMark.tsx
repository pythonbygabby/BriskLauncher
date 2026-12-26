import type { SVGProps } from "react";

/** Original Brisk Launcher mark: mint gradient tile with a bold "B" and speed accents. */
export function BrandMark({ size = 28, ...rest }: { size?: number } & SVGProps<SVGSVGElement>) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      aria-hidden="true"
      {...rest}
    >
      <defs>
        <linearGradient id="brisk-mark-gradient" x1="6" y1="4" x2="58" y2="60" gradientUnits="userSpaceOnUse">
          <stop stopColor="#2dd4bf" />
          <stop offset="1" stopColor="#0d7488" />
        </linearGradient>
      </defs>
      <rect x="3" y="3" width="58" height="58" rx="15" fill="url(#brisk-mark-gradient)" />
      <rect x="3.75" y="3.75" width="56.5" height="56.5" rx="14.25" stroke="rgba(255,255,255,0.22)" strokeWidth="1.5" />
      <text
        x="27"
        y="46.5"
        textAnchor="middle"
        fontFamily="'Segoe UI', system-ui, sans-serif"
        fontWeight="800"
        fontSize="38"
        fill="#ffffff"
      >
        B
      </text>
      <path d="M43 18h7" stroke="#ffffff" strokeOpacity="0.9" strokeWidth="3.4" strokeLinecap="round" />
      <path d="M46.5 24h6" stroke="#ffffff" strokeOpacity="0.55" strokeWidth="2.8" strokeLinecap="round" />
    </svg>
  );
}
