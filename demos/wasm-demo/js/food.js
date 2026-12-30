// Ratings for the page about recommendations, all made up. Three tastes are hidden in them.

export const PEOPLE = ["Ada", "Ben", "Cleo", "Dan", "Eva", "Finn", "Gia", "Hugo"];
export const FOOD = ["Pancakes", "Ice cream", "Chocolate cake", "Apple pie", "Curry", "Chili", "Ramen", "Salad", "Sushi", "Tomato soup"];

/** One row of stars for each person. 0 is an empty cell. */
export const STARS = [
  [5, 4, 5, 0, 2, 1, 0, 3, 0, 2],
  [4, 0, 5, 5, 1, 0, 2, 0, 3, 3],
  [5, 5, 0, 4, 0, 2, 3, 2, 2, 0],
  [2, 3, 0, 2, 5, 5, 4, 0, 3, 0],
  [0, 2, 2, 1, 5, 4, 0, 3, 0, 4],
  [3, 0, 3, 0, 4, 5, 5, 2, 0, 3],
  [2, 3, 1, 0, 3, 0, 4, 5, 5, 0],
  [0, 2, 2, 3, 2, 3, 0, 4, 5, 5],
];

/** Sweet, spicy, warm and fresh for each food. */
export const TAGS = [
  [1, 0, 1, 0], [1, 0, 0, 1], [1, 0, 0, 0], [1, 0, 1, 0],
  [0, 1, 1, 0], [0, 1, 1, 0], [0, 1, 1, 0],
  [0, 0, 0, 1], [0, 0, 0, 1], [0, 0, 1, 1],
];
