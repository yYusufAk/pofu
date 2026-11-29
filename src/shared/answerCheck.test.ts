import { expect, test } from "vitest";
import { checkAnswer, distance, suggestedRating } from "./answerCheck";

test("case, Turkish letters, accents and punctuation do not matter", () => {
  expect(checkAnswer("  ERTELEMEK. ", "ertelemek")).toBe("correct");
  expect(checkAnswer("ogrenmek", "öğrenmek")).toBe("correct");
  expect(checkAnswer("IŞIK", "ışık")).toBe("correct");
  expect(checkAnswer("istanbul", "İstanbul")).toBe("correct");
  expect(checkAnswer("cafe", "café")).toBe("correct");
  expect(checkAnswer("%50", "% 50")).toBe("close");
});

test("any of the listed answers is enough, notes in parentheses are optional", () => {
  expect(checkAnswer("oyalanmak", "ertelemek / oyalanmak")).toBe("correct");
  expect(checkAnswer("ertelemek, oyalanmak", "ertelemek / oyalanmak")).toBe("correct");
  expect(checkAnswer("elma", "elma (meyve)")).toBe("correct");
  expect(checkAnswer("kloroplast", "Kloroplast; bitki hücresinde")).toBe("correct");
  expect(checkAnswer("araba", "otomobil veya araba")).toBe("correct");
});

test("leading to / the / a is ignored", () => {
  expect(checkAnswer("procrastinate", "to procrastinate")).toBe("correct");
  expect(checkAnswer("to procrastinate", "procrastinate")).toBe("correct");
  expect(checkAnswer("an apple", "apple")).toBe("correct");
  expect(checkAnswer("to", "to")).toBe("correct");
});

test("small slips are close, the rest is wrong", () => {
  expect(checkAnswer("mitokondiri", "mitokondri")).toBe("close");
  expect(checkAnswer("procastinate", "procrastinate")).toBe("close");
  expect(checkAnswer("bat", "cat")).toBe("wrong");
  expect(checkAnswer("elma", "armut")).toBe("wrong");
  expect(checkAnswer("hücrenin enerji santrali", "hücrenin enerji üretim santrali")).toBe("close");
  expect(checkAnswer("hücre", "hücrenin enerji üretim santrali")).toBe("wrong");
});

test("nothing typed", () => {
  expect(checkAnswer("   ", "elma")).toBe("empty");
  expect(checkAnswer("?!", "elma")).toBe("empty");
});

test("suggestions and distance", () => {
  expect(["correct", "close", "wrong", "empty"].map((v) => suggestedRating(v as never))).toEqual(["good", "hard", "again", "again"]);
  expect(distance("kitap", "kitap")).toBe(0);
  expect(distance("kitap", "kita")).toBe(1);
  expect(distance("", "abc")).toBe(3);
});
