/**
 * Which trees grow in each part of the country, and how tall they get there: Silvics of North America, USDA Agriculture
 * Handbook 654, with Forest Inventory and Analysis state reports for which are common.
 */
import { SPECIES, type Species } from "./species";

export interface Kind {
  /** The tree that is grown for it, and the name it goes by there. */
  species: Species;
  name: string;
  /** Metres: a grown tree's height in that region, and its crown's radius. */
  height: number;
  crown: number;
  /** Share of the local woods. */
  share: number;
}
const kind = (species: Species, name: string, height: number, crown: number, share: number): Kind => ({ species, name, height, crown, share });
/** One of the local kinds, as often as each grows there. `roll` runs from 0 to 1. */
export const pick = (local: Kind[], roll: number): Kind => {
  let left = roll * local.reduce((a, k) => a + k.share, 0);
  return local.find((k) => (left -= k.share) < 0) ?? local.at(-1)!;
};
/** Dark from the air. Pond cypress has needles, but pale ones that it drops in winter. */
export const needles = (k: Kind) => SPECIES[k.species].conifer && k.species !== "pondcypress";
const NORTH = [
  kind("sugarmaple", "Sugar maple", 25, 6, 0.26), kind("redmaple", "Red maple", 22, 5.4, 0.22), kind("blackcherry", "Black cherry", 24, 4.8, 0.14), kind("whiteash", "White ash", 25, 5, 0.12),
  kind("hemlock", "Eastern hemlock", 24, 4.6, 0.14), kind("whitepine", "Eastern white pine", 30, 5, 0.12),
];
const BOREAL = [
  kind("redspruce", "Red spruce", 21, 3.4, 0.26), kind("balsamfir", "Balsam fir", 17, 2.9, 0.22), kind("whitepine", "Eastern white pine", 28, 4.8, 0.12), kind("redmaple", "Red maple", 20, 5, 0.22),
  kind("paperbirch", "Paper birch", 19, 4, 0.18),
];
const CENTRAL = [
  kind("whiteoak", "White oak", 25, 7, 0.28), kind("redoak", "Northern red oak", 25, 6.6, 0.18), kind("shagbark", "Shagbark hickory", 24, 4.8, 0.14), kind("poplar", "Yellow-poplar", 31, 5.4, 0.14),
  kind("sugarmaple", "Sugar maple", 24, 6, 0.14), kind("redcedar", "Eastern redcedar", 11, 2.2, 0.12),
];
const SOUTH = [
  kind("loblolly", "Loblolly pine", 25, 4.3, 0.42), kind("sweetgum", "Sweetgum", 25, 5.2, 0.18), kind("poplar", "Yellow-poplar", 31, 5.6, 0.1), kind("whiteoak", "White oak", 24, 7, 0.14),
  kind("wateroak", "Water oak", 21, 6, 0.1), kind("redcedar", "Eastern redcedar", 11, 2.1, 0.06),
];
const GULF = [
  kind("slashpine", "Slash pine", 23, 3.9, 0.4), kind("liveoak", "Southern live oak", 15, 8.5, 0.18), kind("laureloak", "Laurel oak", 20, 6, 0.16), kind("pondcypress", "Pond cypress", 19, 3.2, 0.16),
  kind("redmaple", "Red maple", 18, 4.6, 0.1),
];
const PLAINS = [
  kind("cottonwood", "Eastern cottonwood", 27, 7, 0.26), kind("greenash", "Green ash", 17, 5.2, 0.24), kind("buroak", "Bur oak", 18, 6.2, 0.22), kind("hackberry", "Hackberry", 16, 5.4, 0.14),
  kind("redcedar", "Eastern redcedar", 9, 2.1, 0.14),
];
const TEXAS = [
  kind("ashejuniper", "Ashe juniper", 7.5, 2.8, 0.3), kind("plateauoak", "Plateau live oak", 9, 5.4, 0.26), kind("mesquite", "Honey mesquite", 7, 4.2, 0.22), kind("cedarelm", "Cedar elm", 14, 4.8, 0.14),
  kind("pecan", "Pecan", 23, 7.4, 0.08),
];
const ROCKIES = [
  kind("ponderosa", "Ponderosa pine", 24, 4, 0.34), kind("rockyfir", "Rocky Mountain Douglas-fir", 24, 3.8, 0.24), kind("aspen", "Quaking aspen", 15, 3, 0.16), kind("rockyjuniper", "Rocky Mountain juniper", 7, 2.1, 0.16),
  kind("cottonwood", "Plains cottonwood", 21, 6.4, 0.1),
];
const BASIN = [
  kind("utahjuniper", "Utah juniper", 5.5, 2.4, 0.42), kind("pinyon", "Singleleaf pinyon", 7, 2.7, 0.24), kind("mesquite", "Velvet mesquite", 7, 4, 0.2), kind("cottonwood", "Fremont cottonwood", 20, 7, 0.14),
];
const COAST = [
  kind("coastoak", "Coast live oak", 13, 6.6, 0.34), kind("blueoak", "Blue oak", 12, 4.8, 0.2), kind("graypine", "Gray pine", 17, 4.6, 0.14), kind("bluegum", "Blue gum", 35, 5.2, 0.16),
  kind("bay", "California bay", 15, 4.8, 0.16),
];
const CASCADES = [
  kind("douglasfir", "Coast Douglas-fir", 42, 5.4, 0.48), kind("westernhemlock", "Western hemlock", 37, 4.6, 0.16), kind("westernredcedar", "Western redcedar", 34, 4.8, 0.1), kind("bigleafmaple", "Bigleaf maple", 20, 7, 0.14),
  kind("redalder", "Red alder", 23, 4.8, 0.12),
];
const ALASKA = [kind("whitespruce", "White spruce", 20, 2.6, 0.46), kind("paperbirch", "Paper birch", 17, 3.4, 0.36), kind("balsampoplar", "Balsam poplar", 20, 3.8, 0.18)];
const ISLANDS = [kind("mesquite", "Kiawe", 9, 5.2, 0.4), kind("africantulip", "African tuliptree", 18, 5, 0.3), kind("monkeypod", "Monkeypod", 16, 9, 0.3)];
/** The kinds of tree that stand around a point, by state and, where a range splits one, by which side it is on. */
export function kinds(state: string, [lon, lat]: [number, number]): Kind[] {
  if (["ME", "NH", "VT"].includes(state) || (state === "MN" && lat > 46.3) || (state === "MI" && lat > 45.4)) return BOREAL;
  if (["NY", "MA", "CT", "RI", "PA", "WI", "MI", "MN", "NJ"].includes(state)) return NORTH;
  if (["FL", "LA"].includes(state) && lat < 30.7) return GULF;
  if (["NC", "SC", "GA", "AL", "MS", "LA", "AR", "FL"].includes(state) || (state === "TX" && lon > -95.6) || (state === "VA" && lon > -78.5) || (state === "TN" && lon < -88)) return SOUTH;
  if (["OH", "IN", "IL", "MO", "IA", "KY", "TN", "WV", "VA", "MD", "DE", "DC"].includes(state)) return CENTRAL;
  if (["ND", "SD", "NE", "KS", "OK"].includes(state)) return PLAINS;
  if (state === "TX") return TEXAS;
  if (state === "WA" || state === "OR") return lon < -121.3 ? CASCADES : ROCKIES;
  if (state === "CA") return lat > 40.4 || (lon > -121 && lat > 37.5) ? [...CASCADES.slice(0, 1), ...ROCKIES.slice(0, 1), ...COAST.slice(1, 3)] : COAST;
  if (state === "NV" || state === "AZ" || (state === "UT" && lat < 40)) return BASIN;
  if (state === "AK") return ALASKA;
  if (["HI", "PR", "GU", "VI"].includes(state)) return ISLANDS;
  return ROCKIES;
}
