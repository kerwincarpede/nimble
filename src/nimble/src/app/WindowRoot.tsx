import { lazy, Suspense } from "react";

const BarWindow = lazy(() => import("../bar/BarWindow"));
const ZoneOverlayWindow = lazy(() => import("../live-workspaces/zones/ZoneOverlayWindow"));
const LeaderMenuWindow = lazy(() => import("./LeaderMenuWindow"));
const DropPreviewWindow = lazy(() => import("./DropPreviewWindow"));
const MainWindow = lazy(() => import("./MainWindow"));

function pageOf(which: string | null) {
  if (which === "bar") return <BarWindow />;
  if (which === "zone-overlay") return <ZoneOverlayWindow />;
  if (which === "overlay") return <LeaderMenuWindow />;
  if (which === "dropzone") return <DropPreviewWindow />;
  return <MainWindow />;
}

export default function WindowRoot({ which }: { which: string | null }) {
  return <Suspense>{pageOf(which)}</Suspense>;
}
