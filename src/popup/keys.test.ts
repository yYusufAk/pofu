import { expect, test } from "vitest";
import { enterStartsTask } from "./keys";

test("Enter on the page body starts the task", () => {
  expect(enterStartsTask("Enter", document.body)).toBe(true);
});
test("Enter on a focused button belongs to that button", () => {
  expect(enterStartsTask("Enter", document.createElement("button"))).toBe(false);
});
test("Enter in a text field does not start the task", () => {
  expect(enterStartsTask("Enter", document.createElement("input"))).toBe(false);
});
test("other keys never start the task", () => {
  expect(enterStartsTask("a", document.body)).toBe(false);
});
