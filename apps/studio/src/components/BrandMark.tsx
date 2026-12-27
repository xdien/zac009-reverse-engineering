export function BrandMark() {
  return (
    <svg
      className="brand-mark"
      viewBox="0 0 48 48"
      width="40"
      height="40"
      aria-hidden="true"
      focusable="false"
    >
      <rect
        x="1"
        y="1"
        width="46"
        height="46"
        rx="12"
        fill="#0b1118"
        stroke="rgba(95, 224, 200, 0.45)"
        strokeWidth="1.5"
      />
      <g fill="#5fe0c8">
        <rect x="7" y="20" width="4" height="20" rx="2" />
        <rect x="14" y="14" width="4" height="26" rx="2" />
        <rect x="28" y="10" width="4" height="30" rx="2" />
        <rect x="35" y="17" width="4" height="23" rx="2" />
      </g>
      <rect x="21" y="22" width="4" height="18" rx="2" fill="#ffb45c" />
      <path
        d="M5 31 L15 27 L21 30 L28 18 L35 22 L43 13"
        fill="none"
        stroke="#eaf0f5"
        strokeWidth="2.2"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
