/** The usual map of the United States: an equal-area cone for the lower 48, with Alaska, Hawaii, Puerto Rico and Guam moved in. */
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
const guam = albers(144.8, 13.45, 8, 18);
/** What each piece of the map covers: west, east, south, north. */
const PIECES = [[-125, -66.5, 24, 49.7], [-180, -129, 50.5, 72], [172, 180, 50.5, 72], [-161, -154, 18.5, 22.5], [-68, -64, 17.5, 18.7], [144.5, 145.1, 13.1, 13.8]] as const;
/** Whether the map has a place for a point. It leaves out the smaller Pacific islands, and a few misfiled locations. */
export const mapped = (lon: number, lat: number) => PIECES.some(([w, e, s, n]) => lon >= w && lon <= e && lat >= s && lat <= n);
/** Units across for a radian. The lower 48 come out about 100 wide. */
const SIZE = 128;

/** East and south of the middle of the map. */
export function project(lon: number, lat: number, state = ""): [x: number, z: number] {
  if (state === "AK" || lat > 50.5) {
    const [x, y] = alaska(lon, lat);
    return [x * SIZE * 0.36 - 39, -y * SIZE * 0.36 + 25.5];
  }
  if (state === "GU" || lon > 140) {
    const [x, y] = guam(lon, lat);
    return [x * SIZE * 3.6 - 8.5, -y * SIZE * 3.6 + 31.5];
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
