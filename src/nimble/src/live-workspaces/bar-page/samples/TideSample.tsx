export function TideSample({ rim }: { rim: string }) {
  return (
    <g>
      <rect x="10" y="-18" width="220" height="36" rx="18" fill="var(--sample-surface)" stroke={`url(#${rim})`} strokeWidth="1.5" />
      {[1, 2, 3].map((number, index) => (
        <g key={number} transform={`translate(${32 + index * 30} 0)`}>
          <circle r="12" fill={index === 1 ? `url(#${rim})` : "var(--sample-ink)"} fillOpacity={index === 1 ? 1 : 0.08} />
          <text y="5" fontSize="12" fill={index === 1 ? "var(--sample-on)" : "var(--sample-ink)"}>{number}</text>
        </g>
      ))}
      {["var(--sample-accent)", "var(--sample-accent-2)", "var(--sample-accent-3)"].map((colour, index) => (
        <g key={colour} transform={`translate(${128 + index * 23} 0)`} fill="none" strokeWidth="2.5">
          <circle r="8" stroke="var(--sample-track)" />
          <path d="M0 -8a8 8 0 1 1 -7 12" stroke={colour} strokeLinecap="round" />
        </g>
      ))}
      <text x="205" y="4" fontSize="11" fill="var(--sample-ink)">9:41</text>
    </g>
  );
}
