// The parts of the code behind RAG as a class diagram.

import { classes } from "../uml.js";

export function mount(root) {
  classes(root, {
    title: "The parts of the module",
    boxes: [
      ["Retriever", "Retriever", { kind: "struct", methods: ["by_words()", "by_letters()", "search()", "explain()", "prompt()", "quote()"] }],
      ["Document", "Document", { kind: "struct", tone: "s3", fields: ["title", "text"], methods: ["split()", "sentences()"] }],
      ["Chunk", "Chunk", { kind: "struct", tone: "s3", fields: ["document", "words"] }],
      ["SearchIndex", "SearchIndex", { kind: "struct", fields: ["lists"], methods: ["search()"] }],
      ["LetterIndex", "LetterIndex", { kind: "struct", fields: ["arrows"], methods: ["similarities()"] }],
      ["Merge", "Merge", { kind: "enum", tone: "plain", fields: ["Ranks", "Scores"] }],
    ],
    arrows: [
      ["Retriever", "Document", "*", "has"], ["Retriever", "Chunk", "*", "has"],
      ["Retriever", "SearchIndex", "", "has"], ["Retriever", "LetterIndex", "", "has"], ["Retriever", "Merge", "", "uses"],
    ],
  });
  return {};
}
