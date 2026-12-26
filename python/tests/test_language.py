"""Tests of `dimension.language`: values arrive on both sides, and wrong input raises a ValueError."""

import unittest

from dimension import language


class Search(unittest.TestCase):
    def test_the_best_text_comes_first(self):
        index = language.SearchIndex(["A cat and a dog", "The dog eats", "Birds sing"])
        hits = index.search("dog eats")
        self.assertEqual([text for text, _ in hits], [1, 0])
        self.assertGreater(hits[0][1], hits[1][1])
        self.assertEqual(index.add("dog eats dog"), 3)
        self.assertEqual(len(index), 4)
        self.assertEqual(index.search("dog", limit=1)[0][0], 3)
        self.assertEqual(index.search("fish"), [])
        for wrong in ({"k1": -1.0}, {"b": 1.5}, {"k1": float("nan")}):
            with self.assertRaises(ValueError):
                index.search("dog", **wrong)


class Words(unittest.TestCase):
    def test_tokenizer(self):
        tokenizer = language.Tokenizer("low lower lowest slow " * 10, vocabulary=270)
        text = "slower, été 🐢"
        tokens = tokenizer.encode(text)
        self.assertEqual(tokenizer.decode(tokens), text)
        self.assertLess(len(tokens), len(text.encode()))
        self.assertGreater(len(tokenizer), 256)
        with self.assertRaises(ValueError):
            tokenizer.decode([100_000])

    def test_edit_distance(self):
        self.assertEqual(language.edit_distance("kitten", "sitting"), 3)
        self.assertEqual(language.edit_distance("été", "ete"), 2)
        words = ["the", "there", "cat"]
        self.assertEqual(language.suggest("thre", words, most=1), [("the", 1), ("there", 1)])

    def test_classifier(self):
        classifier = language.TextClassifier(["spam", "mail"])
        classifier.learn("win money now", "spam")
        classifier.learn("see you at lunch", "mail")
        chances = classifier.classify("win a lunch, win money")
        self.assertEqual(max(chances, key=chances.get), "spam")
        self.assertAlmostEqual(sum(chances.values()), 1)
        with self.assertRaises(ValueError):
            classifier.learn("hello", "unknown")
        with self.assertRaises(ValueError):
            language.TextClassifier([])

    def test_word_vectors(self):
        texts = ["the cat eats", "the dog eats", "red is a color", "blue is a color"] * 5
        sentences = [text.split() for text in texts]
        vectors = language.word_vectors(sentences, size=8, rounds=3)
        self.assertEqual(len(vectors["cat"]), 8)
        self.assertEqual(set(vectors), set(" ".join(texts).split()))


class Model(unittest.TestCase):
    def test_a_small_model_learns_a_rhyme(self):
        text = "one two three four five. " * 20
        model = language.LetterModel(text, context=16, width=16, heads=2, blocks=1)
        losses = model.train(120, rate=0.01)
        self.assertLess(losses[-1], losses[0] / 3)
        written = model.write("one two ", length=10, temperature=0)
        self.assertEqual(written, "three four")
        self.assertEqual(model.write("one", seed=5), model.write("one", seed=5))
        with self.assertRaises(ValueError):
            model.write("ONE")
        with self.assertRaises(ValueError):
            model.write("")


if __name__ == "__main__":
    unittest.main()
