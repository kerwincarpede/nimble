import { Icon, type IconName } from "../app/icons";
import type { Snippet } from "./api";
import { MARKER } from "./placeholders";

export interface Starter {
  icon: IconName;
  snippet: Snippet;
}

const STARTERS: Starter[] = [
  { icon: "mail", snippet: { name: "Email address", text: "me@example.com", apps: [] } },
  { icon: "link", snippet: { name: "Meeting link", text: "https://example.com/meet/me", apps: [] } },
  { icon: "reply", snippet: { name: "Quick reply", text: `Hi ${MARKER},\n\nThanks for getting in touch. I'll come back to you today.`, apps: [] } },
];

export function Welcome({ onStart }: { onStart: (snippet: Snippet) => void }) {
  return (
    <div className="snip-welcome">
      <div>
        <h2>Type it once, paste it anywhere</h2>
        <p className="sub">Save text you use often. Then find it from your leader menu, and Nimble pastes it into the app in front.</p>
      </div>
      <ul aria-label="Start with an example">
        {STARTERS.map(({ icon, snippet }) => {
          const [before, after] = snippet.text.split(MARKER);
          return (
            <li key={snippet.name}>
              <button type="button" className="idea" aria-label={`Start with ${snippet.name}`} onClick={() => onStart(snippet)}>
                <span className="ihd"><Icon name={icon} /><b>{snippet.name}</b></span>
                <small>{before}{after !== undefined && <><i className="snip-caret" />{after}</>}</small>
              </button>
            </li>
          );
        })}
      </ul>
      <p className="faint">Choose one and make it yours, or choose New to start with nothing.</p>
    </div>
  );
}
