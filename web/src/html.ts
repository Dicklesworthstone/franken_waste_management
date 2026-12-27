/** Text helpers that both the build and the browser bundle use. Nothing here touches the DOM or the process. */

export const escape = (s: string) =>
  s.replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");

const NBSP = "\u00a0";
const WJ = "\u2060";
const UNITS =
  "st|t|kg|lb|cy|st/cy|m|km|m³|ha|h|days?|weeks?|months?|years?|yr|tons?|tonnes?|pounds?|metres?|records?|loads?|tickets?|cubic|million|billion|percent";
const MONTHS = "January|February|March|April|May|June|July|August|September|October|November|December";

/**
 * Keeps a figure whole at a line break: a no-break space between a number and its unit, inside a date and after a
 * section sign, and a word joiner after the dash of a range. Skip the builder's tags and whole code blocks.
 * The whitespace inside a command or JSON string has to survive copying it back to the CLI.
 */
export function keep(html: string) {
  return html.replace(/<(pre|code)\b[^>]*>[\s\S]*?<\/\1\s*>|<[^>]*>|[^<]+/gi, (text) => {
    if (text.startsWith("<")) return text;
    return text
      .replace(new RegExp(`(\\d[\\d,.]*) (?=(?:${UNITS})(?![\\w/]))`, "g"), `$1${NBSP}`)
      .replace(new RegExp(`\\b(${MONTHS}) (?=\\d)`, "g"), `$1${NBSP}`)
      .replace(/(\d)–(?=[$\d])/g, `$1–${WJ}`)
      .replace(/(§|\$) (?=\d)/g, `$1${NBSP}`);
  });
}
