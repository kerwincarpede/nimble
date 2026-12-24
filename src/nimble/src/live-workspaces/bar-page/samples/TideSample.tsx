const DISCS = [
  { x: 32, path: "M-3 -3.5-6.5 0-3 3.5M3 -3.5 6.5 0 3 3.5" },
  { x: 61, path: "M-1.5 1.2a3.6 3.6 0 1 1 3.4-4.6M-.8 -.8h6v6h-6Z" },
  { x: 90, path: "M-5 5l.9-3.6L2.9-4.4a1.6 1.6 0 0 1 2.4 2.4L-1.4 4.1Z" },
];

const RINGS = [
  { x: 128, value: 38, colour: "var(--sample-accent)" },
  { x: 151, value: 62, colour: "var(--sample-accent-2)" },
  { x: 174, value: 84, colour: "var(--sample-accent-3)" },
];

export function TideSample({ rim }: { rim: string }) {
  const disc = `${rim}-disc`;
  const across = `${rim}-across`;
  return (
    <g fill="none" strokeLinecap="round" strokeLinejoin="round">
      <defs>
        <linearGradient id={disc} x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="var(--sample-accent)" />
          <stop offset="1" stopColor="var(--sample-accent-2)" />
        </linearGradient>
        <linearGradient id={across}>
          <stop offset="0" stopColor="var(--sample-accent)" />
          <stop offset=".55" stopColor="var(--sample-accent-2)" />
          <stop offset="1" stopColor="var(--sample-accent-3)" />
        </linearGradient>
      </defs>
      <rect x="10" y="-18" width="220" height="36" rx="18" fill="var(--sample-surface)" stroke={`url(#${across})`} strokeWidth="1.5" />
      {DISCS.map(({ x, path }, index) => (
        <g key={x} transform={`translate(${x} 0)`}>
          <circle r="12.5" fill={index === 1 ? `url(#${disc})` : "var(--sample-segment)"} />
          <path d={path} stroke={index === 1 ? "var(--sample-on)" : "var(--sample-ink)"} strokeWidth="1.6" />
        </g>
      ))}
      <path d="M110 -7v14" stroke="var(--sample-track)" />
      {RINGS.map(({ x, value, colour }) => (
        <g key={x} transform={`translate(${x} 0) rotate(-90)`} strokeWidth="2.4">
          <circle r="7.6" stroke="var(--sample-track)" />
          <circle r="7.6" pathLength="100" strokeDasharray={`${value} 100`} stroke={colour} />
          <circle r="1.7" fill={colour} />
        </g>
      ))}
      <text x="206" y="4" fontSize="11.5" fill="var(--sample-ink)">9:41</text>
    </g>
  );
}
