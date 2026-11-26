import { expect, test } from "vitest";
import { detectLang } from "./speech";

test("plain latin text is read as English", () => {
  expect(detectLang("procrastinate")).toBe("en-US");
  expect(detectLang("It's a well-known fact.")).toBe("en-US");
});
test("Turkish characters or Turkish-only words switch to Turkish", () => {
  expect(detectLang("ertelemek")).toBe("en-US");
  expect(detectLang("çalışmak")).toBe("tr-TR");
  expect(detectLang("Işık hızı")).toBe("tr-TR");
});
