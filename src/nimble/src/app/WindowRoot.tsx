import { lazy, Suspense, type ComponentType } from "react";

type Page = { default: ComponentType };

const desktop = (page: () => Promise<Page>) => lazy(() => Promise.all([page(), import("./desktopPage")]).then(([loaded]) => loaded));

const BarWindow = lazy(() => import("../bar/BarWindow"));
const ZoneOverlayWindow = lazy(() => import("../live-workspaces/zones/ZoneOverlayWindow"));
const OverlayWindow = desktop(() => import("../leader/OverlayWindow"));
const DropZoneWindow = desktop(() => import("../dropzone/DropZoneWindow"));
const App = desktop(() => import("../App"));

const PAGES: Record<string, ComponentType> = {
  bar: BarWindow,
  "zone-overlay": ZoneOverlayWindow,
  overlay: OverlayWindow,
  dropzone: DropZoneWindow,
};

export default function WindowRoot({ which }: { which: string | null }) {
  const Page = PAGES[which ?? ""] ?? App;
  return (
    <Suspense>
      <Page />
    </Suspense>
  );
}
