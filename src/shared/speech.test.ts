import { expect, test } from "vitest";
import { detectLang, pickVoice } from "./speech";

test("plain latin text is read as English", () => {
  expect(detectLang("procrastinate")).toBe("en-US");
  expect(detectLang("It's a well-known fact.")).toBe("en-US");
});
test("Turkish characters or Turkish-only words switch to Turkish", () => {
  expect(detectLang("ertelemek")).toBe("en-US");
  expect(detectLang("çalışmak")).toBe("tr-TR");
  expect(detectLang("Işık hızı")).toBe("tr-TR");
});
test("a Turkish voice is never used for English text", () => {
  const tolga = { lang: "tr-TR" };
  expect(pickVoice([tolga], "en-US")).toBeUndefined();
  expect(pickVoice([tolga, { lang: "en-GB" }], "en-US")).toEqual({ lang: "en-GB" });
  expect(pickVoice([{ lang: "en-GB" }, { lang: "en-US" }], "en-US")).toEqual({ lang: "en-US" });
  expect(pickVoice([tolga], "tr-TR")).toBe(tolga);
});
