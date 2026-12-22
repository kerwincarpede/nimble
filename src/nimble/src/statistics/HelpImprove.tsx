import { Icon, type IconName } from "../app/icons";
import ShareStatistics from "./ShareStatistics";
import type { Statistics } from "./useStatistics";

const SHARED = [
  "Nimble’s version and channel, your system and number of displays",
  "Roughly how long you’ve had it, and whether this is the first summary this week or month",
  "How you set it up, and roughly how many Workspaces, Benches and Leader Cuts you have",
  "Your built-in theme and widgets, and if window management, Hyper and the focus highlight are on",
  "Roughly how often you switch Workspaces, focus, move or snap windows, and use Leader Cuts, Benches and the command line",
  "Which layouts and bar panels you use",
  "Whether it closed unexpectedly, refused a config file or lacked a permission",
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
      <Facts title="Shared" icon="check" items={SHARED} />
      <Facts title="Never shared" icon="x" items={PRIVATE} />
      <ShareStatistics statistics={statistics} />
      <p className="stats-note">Nothing is counted or sent until you choose Continue. Summaries go through Cloudflare, which sees your IP address on the way. Nimble uses it only to limit floods of requests and never stores it. You can change this in Settings, Privacy.</p>
    </>
  );
}
