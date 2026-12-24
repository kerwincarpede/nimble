export function FolioSample() {
  return (
    <g>
      <rect y="-16" width="240" height="32" fill="var(--sample-surface)" />
      <path d="M0 15.5h240" stroke="var(--sample-ink)" strokeOpacity=".2" />
      <rect x="54" y="-16" width="56" height="32" fill="var(--sample-accent)" />
      {["Draft", "Notes", "Web"].map((name, index) => (
        <g key={name} textAnchor="start" transform={`translate(${[10, 64, 120][index]} 0)`} fill={index === 1 ? "var(--sample-on)" : "var(--sample-ink)"}>
          <text y="3.5" fontSize="8" opacity=".72">{index + 1}</text>
          <text x="8" y="4" fontSize="11" opacity={index === 2 ? 0.72 : 1}>{name}</text>
        </g>
      ))}
      <circle cx="178" r="5.5" fill="none" stroke="var(--sample-ink)" strokeOpacity=".24" strokeWidth="2" />
      <path d="M178 -5.5a5.5 5.5 0 1 1 -5.2 7.3" fill="none" stroke="var(--sample-ink)" strokeWidth="2" />
      <text x="212" y="5" textAnchor="middle" fontSize="15" fontFamily="Folio Serif, Georgia, serif" fontWeight="600" fill="var(--sample-ink)">9:41</text>
    </g>
  );
}
