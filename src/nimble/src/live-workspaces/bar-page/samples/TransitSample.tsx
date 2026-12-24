const STOPS = [
  { at: 25, mark: "m-2.5-4-4 4 4 4M2.5-4l4 4-4 4" },
  { at: 69, mark: "M-5.5-4.5h7.5v7.5h-7.5zM-1.5 1.5a4 4 0 1 0 3-5" },
  { at: 113, mark: "M-6-4.5h12v9h-12zm0 1.5 6 4 6-4" },
];

export function TransitSample() {
  return (
    <g>
      <rect y="-20" width="240" height="40" fill="var(--sample-surface)" />
      <path d="M25 0h88" stroke="var(--sample-accent-2)" strokeWidth="3" />
      {STOPS.map(({ at, mark }, index) => {
        const current = index === 1;
        return (
          <g key={at} transform={`translate(${at} 0)`}>
            <circle r="13.5" fill={current ? "var(--sample-accent)" : "var(--sample-surface)"} stroke={current ? "var(--sample-accent)" : "var(--sample-accent-2)"} strokeWidth="2" />
            <path d={mark} transform="translate(-1 -1)" fill="none" stroke={current ? "var(--sample-on)" : "var(--sample-ink)"} strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
            <circle cx="11.5" cy="10" r="7" fill={current ? "var(--sample-surface)" : "var(--sample-accent-2)"} stroke={current ? "var(--sample-accent)" : "var(--sample-surface)"} strokeWidth="1.5" />
            <text x="11.5" y="13.3" fontSize="9.5" fontWeight="700" fill={current ? "var(--sample-accent)" : "var(--sample-surface)"}>{index + 1}</text>
          </g>
        );
      })}
      <circle cx="160" r="10" fill="none" stroke="var(--sample-track)" strokeWidth="2.5" />
      <path d="M160-10a10 10 0 1 1-9.5 13" fill="none" stroke="var(--sample-accent-2)" strokeWidth="2.5" strokeLinecap="round" />
      <rect x="183" y="-12.5" width="46" height="25" rx="8" fill="none" stroke="var(--sample-accent)" strokeWidth="1.8" />
      <text x="206" y="4.5" fontSize="12.5" fill="var(--sample-ink)">9:41</text>
    </g>
  );
}
