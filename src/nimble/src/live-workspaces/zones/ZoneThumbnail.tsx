import { transpose } from "./geometry";
import { ZONE_SCALE, type Zone } from "./presets";

export default function ZoneThumbnail({ zones, portrait = false, away = false, large = false }: {
  zones: Zone[];
  portrait?: boolean;
  away?: boolean;
  large?: boolean;
}) {
  return <span className={`zone-thumbnail${portrait ? " portrait" : ""}${away ? " away" : ""}${large ? " large" : ""}`} aria-hidden="true">
    <span>{zones.map((zone) => {
      const { x, y, width, height } = portrait ? transpose(zone) : zone;
      return <i key={zone.id} style={{
        left: `${x * 100 / ZONE_SCALE}%`, top: `${y * 100 / ZONE_SCALE}%`,
        width: `${width * 100 / ZONE_SCALE}%`, height: `${height * 100 / ZONE_SCALE}%`,
      }} />;
    })}</span>
  </span>;
}
