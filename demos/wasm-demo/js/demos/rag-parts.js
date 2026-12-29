// The parts of the code behind RAG as a class diagram.

import { classes } from "../uml.js";

export function mount(root) {
  classes(root, {
    title: "The parts of the module",
    boxes: [
      ["Retriever", "Retriever", { kind: "struct", methods: ["by_words(question)", "by_letters(question)", "search(question, merge)", "explain(question, chunk)", "prompt(question, chunks)", "quote(question, chunks)"] }],
      ["Document", "Document", { kind: "struct", tone: "s3", fields: ["title", "text"], methods: ["split(text)", "sentences()"] }],
      ["Chunk", "Chunk", { kind: "struct", tone: "s3", fields: ["document", "words"] }],
      ["SearchIndex", "SearchIndex", { kind: "struct", fields: ["a list for each word"], methods: ["search(words)"] }],
      ["LetterIndex", "LetterIndex", { kind: "struct", fields: ["an arrow for each chunk"], methods: ["similarities(words)"] }],
      ["Merge", "Merge", { kind: "enum", tone: "plain", fields: ["Ranks { k }", "Scores { words }"] }],
    ],
    arrows: [
      ["Retriever", "Document", "many", "has"], ["Retriever", "Chunk", "many", "has"],
      ["Retriever", "SearchIndex", "", "has"], ["Retriever", "LetterIndex", "", "has"], ["Retriever", "Merge", "", "uses"],
    ],
  });
  return {};
}
