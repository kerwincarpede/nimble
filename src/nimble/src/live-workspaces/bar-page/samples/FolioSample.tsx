export function FolioSample() {
  return (
    <g>
      <rect y="-16" width="240" height="32" fill="var(--sample-surface)" />
      <path d="M0 16h240" stroke="var(--sample-track)" />
      <rect x="48" y="-16" width="52" height="32" fill="var(--sample-accent)" />
      {["Draft", "Notes", "Web"].map((name, index) => (
        <g key={name} transform={`translate(${22 + index * 52} 0)`} fill={index === 1 ? "var(--sample-on)" : "var(--sample-ink)"} opacity={index === 2 ? 0.64 : 1}>
          <text x="-15" y="3.5" fontSize="8" opacity=".75">{index + 1}</text>
          <text x="5" y="4" fontSize="11">{name}</text>
        </g>
      ))}
      <text x="214" y="4.5" fontSize="12" fill="var(--sample-ink)">9:41</text>
    </g>
  );
}
