import { useEffect, useState } from "react";
import { Icon } from "../../app/icons";
import { useToast } from "../../app/toast";
import type { Theme, ThemeWallpaper } from "../../bar/themes/themes";
import { prepareWallpaper, saveWallpaper, setWallpaper, wallpaperTargets, type WallpaperTargets } from "../../bar/themes/wallpaperApi";
import { chooseWallpaper, chosenWallpaper } from "../../bar/themes/wallpaperInk";
import { wallpaperUrl } from "../../bar/themes/wallpapers";
import { Card } from "../PageParts";

const NO_TARGETS: WallpaperTargets = { canSet: false, displays: [] };

/** What went wrong, without a closing full stop, so it reads inside a sentence. */
const reason = (error: unknown) => (error instanceof Error ? error.message : String(error)).trim().replace(/[.。]+$/, "");

/**
 * The theme's own wallpapers. Use wallpaper draws one for each display and
 * sets it; Save image is offered where Nimble can't set it, where what it
 * sets lasts only until the session restarts, or when setting fails. The bar's ink follows the wallpaper chosen here.
 */
export default function WallpaperCard({ theme, size }: { theme: Theme; size: [number, number] }) {
  const toast = useToast();
  const [targets, setTargets] = useState<WallpaperTargets | null>(null);
  const [chosen, setChosen] = useState(chosenWallpaper);
  const [busy, setBusy] = useState<string | null>(null);
  const [failed, setFailed] = useState<Record<string, string>>({});

  useEffect(() => {
    let live = true;
    wallpaperTargets().then((found) => { if (live) setTargets(found); }, () => { if (live) setTargets(NO_TARGETS); });
    return () => { live = false; };
  }, []);

  const pick = (wallpaper: ThemeWallpaper) => {
    chooseWallpaper(wallpaper.id);
    setChosen(wallpaper.id);
  };

  const use = async (wallpaper: ThemeWallpaper) => {
    setBusy(wallpaper.id);
    try {
      await setWallpaper(await prepareWallpaper(wallpaper.id, targets ?? NO_TARGETS));
      pick(wallpaper);
      setFailed((all) => {
        const rest = { ...all };
        delete rest[wallpaper.id];
        return rest;
      });
      toast(targets?.untilRestart
        ? `${wallpaper.name} is the wallpaper on every display until the session restarts. Save the image to keep it.`
        : `${wallpaper.name} is the wallpaper on every display.`, "ok");
    } catch (error) {
      setFailed((all) => ({ ...all, [wallpaper.id]: reason(error) }));
    } finally {
      setBusy(null);
    }
  };

  const save = async (wallpaper: ThemeWallpaper) => {
    setBusy(wallpaper.id);
    try {
      const [largest] = await prepareWallpaper(wallpaper.id, targets ?? NO_TARGETS);
      const saved = await saveWallpaper(largest, wallpaper.name);
      if (saved) {
        pick(wallpaper);
        toast(`Saved ${wallpaper.name}. Set it as your wallpaper in your system settings.`, "ok");
      }
    } catch (error) {
      toast(`Couldn’t save ${wallpaper.name}: ${reason(error)}`, "warn");
    } finally {
      setBusy(null);
    }
  };

  const [width, height] = size;
  const thumb: [number, number] = [320, Math.max(1, Math.round((320 * height) / Math.max(1, width)))];
  return (
    <Card id="ws-bar-wallpapers" title="Wallpapers" className="bp-wallpapers"
      note={`Drawn for ${theme.name} at each display’s size. The bar’s text follows the wallpaper you pick here.`}>
      <ul className="bp-walls" aria-label={`${theme.name} wallpapers`}>
        {theme.wallpapers.map((wallpaper) => {
          const problem = failed[wallpaper.id];
          const canSet = targets?.canSet !== false;
          const offerSave = !canSet || targets?.untilRestart === true || problem !== undefined;
          const working = busy === wallpaper.id;
          return (
            <li key={wallpaper.id} className="bp-wall" data-checked={chosen === wallpaper.id || undefined}>
              <img className="bp-wall-art" src={wallpaperUrl(wallpaper.id, ...thumb)} alt="" width={thumb[0]} height={thumb[1]} />
              <span className="bp-name">
                <strong id={`${wallpaper.id}-name`}>{wallpaper.name}</strong>
                <span className="badge">{wallpaper.appearance === "dark" ? "Dark" : "Light"}</span>
                {chosen === wallpaper.id && <Icon name="check" className="bp-check" />}
              </span>
              <span className="bp-line">{wallpaper.description}</span>
              {problem && <p className="notice warn" role="status"><Icon name="warn" /><span>Couldn’t set it: {problem}. Save the image and set it yourself.</span></p>}
              <span className="bp-wall-actions">
                {canSet && <button type="button" className="btn" disabled={busy !== null || targets === null} aria-busy={working || undefined}
                  aria-describedby={`${wallpaper.id}-name`} onClick={() => void use(wallpaper)}>Use wallpaper</button>}
                {offerSave && <button type="button" className="btn" disabled={busy !== null}
                  aria-describedby={`${wallpaper.id}-name`} onClick={() => void save(wallpaper)}>Save image</button>}
              </span>
            </li>
          );
        })}
      </ul>
    </Card>
  );
}
