/** The usual map of the United States: an equal-area cone for the lower 48, with Alaska, Hawaii and Puerto Rico moved in. */
const RAD = Math.PI / 180;
function albers(lon0: number, lat0: number, lat1: number, lat2: number) {
  const [s1, s2] = [Math.sin(lat1 * RAD), Math.sin(lat2 * RAD)];
  const n = (s1 + s2) / 2;
  const c = Math.cos(lat1 * RAD) ** 2 + 2 * n * s1;
  const rho = (lat: number) => Math.sqrt(c - 2 * n * Math.sin(lat * RAD)) / n;
  const r0 = rho(lat0);
  return (lon: number, lat: number): [number, number] => {
    // Past the date line, the Aleutians carry on west.
    let d = lon - lon0;
    if (d > 180) d -= 360;
    const r = rho(lat);
    const a = n * d * RAD;
    return [r * Math.sin(a), r0 - r * Math.cos(a)];
  };
}
const main = albers(-96, 38, 29.5, 45.5);
const alaska = albers(-154, 62, 55, 65);
const hawaii = albers(-157, 20.6, 8, 18);
const caribbean = albers(-66.4, 18.2, 8, 18);
/** Units across for a radian. The lower 48 come out about 100 wide. */
const SIZE = 128;

/** East and south of the middle of the map. */
export function project(lon: number, lat: number, state = ""): [x: number, z: number] {
  if (state === "AK" || lat > 50.5) {
    const [x, y] = alaska(lon, lat);
    return [x * SIZE * 0.36 - 39, -y * SIZE * 0.36 + 25.5];
  }
  if (state === "HI" || lon < -140) {
    const [x, y] = hawaii(lon, lat);
    return [x * SIZE - 21, -y * SIZE + 29.5];
  }
  if (state === "PR" || state === "VI" || lat < 20) {
    const [x, y] = caribbean(lon, lat);
    return [x * SIZE * 1.3 + 40, -y * SIZE * 1.3 + 30];
  }
  const [x, y] = main(lon, lat);
  return [x * SIZE, -y * SIZE];
}
