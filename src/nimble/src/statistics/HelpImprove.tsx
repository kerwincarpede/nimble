import { Icon, type IconName } from "../app/icons";
import ShareStatistics from "./ShareStatistics";
import type { Statistics } from "./useStatistics";

const SHARED = [
  "Your Nimble version, system and number of displays",
  "Which parts of Nimble are on, and which built-in theme and widgets",
  "Roughly how often you use them, such as 2-9 times",
  "Whether Nimble closed unexpectedly, refused a config file or lacked a permission",
];

const PRIVATE = [
  "A name or ID for you or this computer",
  "App names, window titles, commands, paths or keys",
  "Names you chose. Your own theme is sent as “custom”.",
];

function Facts({ title, icon, items }: { title: string; icon: IconName; items: string[] }) {
  return (
    <section className={`stats-facts ${icon}`}>
      <h4>{title}</h4>
      <ul aria-label={title}>{items.map((item) => <li key={item}><Icon name={icon} /><span>{item}</span></li>)}</ul>
    </section>
  );
}

export default function HelpImprove({ statistics }: { statistics: Statistics }) {
  return (
    <>
      <div className="stats-columns">
        <Facts title="Shared" icon="check" items={SHARED} />
        <Facts title="Never shared" icon="x" items={PRIVATE} />
      </div>
      <ShareStatistics statistics={statistics} />
      <p className="stats-note">Nothing is counted or sent until you choose Continue. Summaries go through Cloudflare, which sees your IP address on the way. Nimble uses it only to limit floods of requests and never stores it. You can change this in Settings, Privacy.</p>
    </>
  );
}
