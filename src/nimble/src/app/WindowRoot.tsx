import { lazy, Suspense } from "react";

const BarWindow = lazy(() => import("../bar/BarWindow"));
const ZoneOverlayWindow = lazy(() => import("../live-workspaces/zones/ZoneOverlayWindow"));
const DesktopWindows = lazy(() => import("./DesktopWindows"));

export default function WindowRoot({ which }: { which: string | null }) {
  return (
    <Suspense>
      {which === "bar" ? <BarWindow /> : which === "zone-overlay" ? <ZoneOverlayWindow /> : <DesktopWindows which={which} />}
    </Suspense>
  );
}
