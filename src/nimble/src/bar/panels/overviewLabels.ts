interface Box { x: number; y: number; width: number; height: number }

const LEAST = { width: 0.08, height: 0.14 };

const areaOf = ({ width, height }: Box) => width * height;

function besides(space: Box, front: Box): Box[] {
  const right = space.x + space.width;
  const bottom = space.y + space.height;
  const frontRight = front.x + front.width;
  const frontBottom = front.y + front.height;
  if (front.x >= right || frontRight <= space.x || front.y >= bottom || frontBottom <= space.y) return [space];
  return [
    { ...space, width: front.x - space.x },
    { ...space, x: frontRight, width: right - frontRight },
    { ...space, height: front.y - space.y },
    { ...space, y: frontBottom, height: bottom - frontBottom },
  ].filter(({ width, height }) => width >= LEAST.width && height >= LEAST.height);
}

export function labelSpace(tiles: readonly Box[], index: number): Box {
  const { x, y, width, height } = tiles[index];
  const tile = { x, y, width, height };
  const spaces = tiles.slice(index + 1).reduce((left, front) => left.flatMap((space) => besides(space, front)), [tile]);
  return spaces.length ? spaces.reduce((best, next) => areaOf(next) > areaOf(best) ? next : best) : tile;
}
