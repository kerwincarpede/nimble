import { useToast } from "../app/toast";
import { accentNow } from "./accentNow";
import { COMPOSITOR_NAMES, waylandSnippet, type HighlightSupport, type Look, type ThemeAccent } from "./highlight";
import "./focus.css";

export default function SupportNote({ support, look, accent }: { support: HighlightSupport | null; look: Look; accent: ThemeAccent }) {
  const toast = useToast();
  if (!support || support.backend === "macos" || support.backend === "windows" || support.backend === "compositor") return null;
  if (support.backend === "gnome") {
    return <p className="msg info">On GNOME, Nimble’s extension draws a plain border. Colour, opacity, width, roundness, placement and skipped apps apply; glow, motion, Show signals and Hide while moving don’t.</p>;
  }
  if (support.backend === "x11") {
    return support.composited ? null : <p className="msg info">No compositor is running, so the mark is drawn solid, without glow or fading.</p>;
  }
  if (support.backend === "none") return <p className="msg warn">Window focus isn’t available on this system.</p>;
  const snippet = waylandSnippet(support.compositor, look, accentNow(accent));
  if (!snippet || !support.compositor) {
    return <p className="msg warn">Wayland doesn’t let apps draw over other windows. Your compositor’s own focus border is the way to mark the focused window.</p>;
  }
  const name = COMPOSITOR_NAMES[support.compositor];
  const copy = () => {
    navigator.clipboard
      .writeText(snippet)
      .then(() => toast("Copied", "ok"))
      .catch(() => toast("Couldn’t copy. Select the text and copy it instead.", "warn"));
  };
  return (
    <section className="focus-snippet" aria-label={`${name} snippet`}>
      <div className="focus-snippet-head">
        <div>
          <b>Draw it with {name}</b>
          <p>Wayland doesn’t let apps draw over other windows. Add this to your {name} config to get the same mark from the compositor.</p>
        </div>
        <button type="button" className="btn sm" onClick={copy}>Copy</button>
      </div>
      <pre>{snippet}</pre>
    </section>
  );
}
