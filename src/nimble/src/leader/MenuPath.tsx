export default function MenuPath({ crumbs, onBack }: { crumbs: string[]; onBack: () => void }) {
  return (
    <div className="ov-path">
      <nav aria-label="Menu path" className="ov-crumbs">
        {crumbs.flatMap((crumb, at) => [at > 0 && <i key={`${at}-then`}>›</i>, <b key={at}>{crumb}</b>])}
      </nav>
      <button type="button" tabIndex={-1} aria-label="Back" onClick={onBack}>
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.85" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
          <path d="M9 4H22V20H9L2 12Z M12 9L18 15M18 9L12 15" />
        </svg>
      </button>
    </div>
  );
}
