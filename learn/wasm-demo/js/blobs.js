// What the formulas on the pages about Gaussians share.

/** A matrix as HTML for a formula. `rows` holds the text of each entry. */
export const matrix = (rows) =>
  `<span class="matrix" style="grid-template-columns: repeat(${rows[0].length}, auto)">${rows.flat().map((v) => `<span>${v}</span>`).join("")}</span>`;

/** One of several parts of a formula. On a narrow screen, the next part starts on a new line. */
export const part = (html) => `<span style="display: inline-block; margin-right: 1.2em">${html}</span>`;
