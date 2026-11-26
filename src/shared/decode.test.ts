import { expect, test } from "vitest";
import { decodeText } from "./decode";

test("valid UTF-8 stays UTF-8", () => {
  expect(decodeText(new TextEncoder().encode("öğrenci;student"))).toBe("öğrenci;student");
});
test("UTF-8 BOM is dropped", () => {
  expect(decodeText(new Uint8Array([0xef, 0xbb, 0xbf, 0x61]))).toBe("a");
});
test("Turkish Excel (Windows-1254) falls back correctly", () => {
  // "öğrenci" in Windows-1254: ö=F6 ğ=F0 r e n c i
  expect(decodeText(new Uint8Array([0xf6, 0xf0, 0x72, 0x65, 0x6e, 0x63, 0x69]))).toBe("öğrenci");
});
