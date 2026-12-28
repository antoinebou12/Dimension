// Amounts of money that grow and shrink by large factors, given as natural logarithms.

import { digits } from "./ui.js";

/** What a player starts with. */
export const START = 100;

const raised = (n) => [...String(n)].map((c) => (c === "-" ? "⁻" : "⁰¹²³⁴⁵⁶⁷⁸⁹"[c])).join("");

/** The money of a player whose money has grown by the factor exp(`log`). */
export function money(log) {
  if (log === -Infinity) return "0";
  const decade = (log + Math.log(START)) / Math.LN10;
  if (decade >= 9) return `10${raised(Math.floor(decade))}`;
  const value = 10 ** decade;
  if (value >= 1e6) return `${digits(value / 1e6)} million`;
  if (value >= 1000) return Math.round(value).toLocaleString("en-US");
  return value < 0.01 ? "less than 0.01" : digits(value);
}

/** Ten to the power of a whole number, as a label for an axis. */
export const power = (n) => (n >= 0 && n < 6 ? (10 ** n).toLocaleString("en-US") : n < 0 && n > -4 ? (10 ** n).toFixed(-n) : `10${raised(n)}`);

/** Growth per round as a percentage, from its logarithm. */
export const growth = (log, places = 2) => {
  const value = 100 * Math.expm1(log);
  const text = Math.abs(value).toFixed(places);
  return `${Number(text) === 0 ? "" : value < 0 ? "−" : "+"}${text}%`;
};

export const percent = (share, places = 0) => `${(100 * share).toFixed(places)}%`;
