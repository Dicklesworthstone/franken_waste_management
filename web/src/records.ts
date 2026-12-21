/** Four counts from the committed README and docs. Each is a field of dots, one per record, with the survivors lit. */
export interface Finding {
  id: string;
  tab: string;
  total: number;
  lit: number;
  big: string;
  text: string;
  alt: string;
}
export const FINDINGS: Finding[] = [
  {
    id: "lidar",
    tab: "Can we measure it twice?",
    total: 4184,
    lit: 26,
    big: "26 <small>of 4,184</small>",
    text: "USGS has flown lidar over 4,184 of these landfill records more than once, which sounds like enough to watch them fill. After checks on dates, coverage and location, only 26 support a real before-and-after measurement.",
    alt: "4,184 dots, one for each landfill record with repeat lidar coverage. 26 are lit.",
  },
  {
    id: "plume",
    tab: "Whose methane is it?",
    total: 99,
    lit: 9,
    big: "9 <small>of 99</small>",
    text: "A NASA instrument on the space station spots methane plumes. Of 99 plume groups within a kilometre of a landfill record, 90 have more than one record nearby, so the picture alone can’t say whose gas it is.",
    alt: "99 dots, one for each methane plume group near a landfill record. 9 have a single candidate and are lit.",
  },
  {
    id: "gauge",
    tab: "Which rain gauge?",
    total: 2392,
    lit: 1870,
    big: "522 <small>flipped</small>",
    text: "For 2,392 landfill links with two usable rain gauges in 2025, switching to the other gauge changed whether the storage held in 522 cases. Using the other reported location changed it in 151.",
    alt: "2,392 dots, one for each link with two usable rain gauges. 1,870 keep the same outcome and are lit; 522 are dark.",
  },
  {
    id: "match",
    tab: "Is it the same site?",
    total: 1120,
    lit: 1119,
    big: "1,119 <small>of 1,120</small>",
    text: "The project requires 1,120 one-to-one matches between two EPA programs before it will build on them. It has 1,119, because one site’s ID appears on two landfills. So the check still fails, and the software says so.",
    alt: "1,120 dots, one for each match required between two EPA programs. 1,119 are lit and one is not.",
  },
];
