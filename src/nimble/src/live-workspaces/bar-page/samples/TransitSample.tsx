export function TransitSample() {
  return (
    <g>
      <rect y="-20" width="240" height="40" fill="var(--sample-surface)" />
      <path d="M28 0h92" stroke="var(--sample-accent-2)" strokeWidth="3" strokeLinecap="round" />
      {[1, 2, 3].map((number, index) => (
        <g key={number} transform={`translate(${28 + index * 46} 0)`}>
          <circle r="14" fill={index === 1 ? "var(--sample-accent)" : "var(--sample-surface)"} stroke={index === 1 ? "none" : "var(--sample-accent-2)"} strokeWidth="2" />
          <text y="5" fill={index === 1 ? "var(--sample-on)" : "var(--sample-ink)"}>{number}</text>
        </g>
      ))}
      <circle cx="160" r="9" fill="none" stroke="var(--sample-track)" strokeWidth="2.5" />
      <path d="M160 -9a9 9 0 0 1 7 14.6" fill="none" stroke="var(--sample-accent)" strokeWidth="2.5" strokeLinecap="round" />
      <text x="206" y="4.5" fontSize="12" fill="var(--sample-ink)">9:41</text>
    </g>
  );
}
