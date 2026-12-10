import { useState } from "react";
import { mergeZones, neighbours, reorderZones, setZoneSize, splitZone, type Axis } from "./edits";
import type { ZoneGeometry } from "./geometry";
import type { Zone } from "./presets";

export function useZoneEdits(zones: Zone[], geometry: ZoneGeometry, onChange: (zones: Zone[]) => void) {
  const [selection, setSelection] = useState<string[]>([]);
  const [message, setMessage] = useState("");
  const selected = selection.filter((id) => zones.some((zone) => zone.id === id));
  const clear = () => { setSelection([]); setMessage(""); };
  const select = (id: string, add: boolean) => {
    setMessage("");
    setSelection(add ? selected.includes(id) ? selected.filter((item) => item !== id) : [...selected, id]
      : selected.length === 1 && selected[0] === id ? [] : [id]);
  };
  const selectMany = (ids: string[]) => {
    setMessage("");
    setSelection(ids);
  };
  const commit = (next: Zone[]) => { if (next !== zones) onChange(next); };
  const split = (zone: Zone, axis: Axis, fraction: number) => {
    const next = splitZone(zones, zone, axis, fraction, globalThis.crypto.randomUUID());
    if (next === zones) setMessage("That zone is too small to split.");
    else {
      setSelection([zone.id]);
      setMessage("");
      commit(next);
    }
  };
  const merge = (ids: string[], keep = zones.find((zone) => ids.includes(zone.id))?.id) => {
    const next = mergeZones(zones, ids, keep);
    if (next !== zones && keep) {
      setSelection([keep]);
      setMessage("");
      commit(next);
    }
  };
  const remove = (id: string) => {
    const neighbour = neighbours(zones, id)[0];
    if (neighbour) merge([id, neighbour.id], neighbour.id);
    else setMessage("Remove needs a neighbour that shares a whole side.");
  };
  const size = (zone: Zone, axis: Axis, points: number) => {
    const next = setZoneSize(zones, zone, axis, points, geometry);
    setMessage(next.constrained ? "The display or neighbouring zones need that space." : "");
    commit(next.zones);
  };
  const order = (id: string, direction: -1 | 1) => {
    setMessage("");
    commit(reorderZones(zones, id, direction));
  };
  const keyEdit = (key: string, id: string) => {
    const zone = zones.find((item) => item.id === id);
    if (!zone) return false;
    switch (key) {
      case "v": case "h": split(zone, key === "v" ? "x" : "y", 0.5); return true;
      case "m": if (selected.length > 1) merge(selected); return true;
      case "backspace": case "delete": remove(id); return true;
      default: return false;
    }
  };
  return { selected, message, setMessage, clear, select, selectMany, commit, split, merge, remove, size, order, keyEdit };
}
