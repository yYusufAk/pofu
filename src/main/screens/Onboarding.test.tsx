import { MotionGlobalConfig } from "motion/react";
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeAll, beforeEach, expect, test } from "vitest";
import "../../shared/i18n";
import tr from "../../shared/i18n/tr.json";
import { useApp } from "../store";
import Onboarding from "./Onboarding";

let host: HTMLDivElement;
let root: Root;

beforeAll(() => {
  (globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true;
  MotionGlobalConfig.skipAnimations = true;
});

beforeEach(() => {
  host = document.body.appendChild(document.createElement("div"));
  root = createRoot(host);
});

afterEach(() => {
  act(() => root.unmount());
  host.remove();
});

const pause = () => act(() => new Promise((r) => setTimeout(r, 220)));

async function click(el: Element | null | undefined) {
  if (!el) throw new Error("tıklanacak düğme yok");
  await act(async () => (el as HTMLButtonElement).click());
  await pause();
}

const button = (label: string) => [...host.querySelectorAll("button")].find((b) => b.textContent?.trim() === label);

/** Karşılama, kalkış, yatış ve 5 soru geçilip son adıma gelinir. */
async function goToLastStep() {
  await act(async () => root.render(<Onboarding />));
  for (let i = 0; i < 3; i++) await click(button(tr.onboarding.next));
  for (let q = 0; q < 5; q++) await click(host.querySelector('[role="radio"]'));
  expect(host.textContent).toContain(tr.onboarding.intensity);
}

test("ilk kurulumda, açılışta kendiliğinden başlayacağı son adımda söylenir", async () => {
  useApp.setState({ profile: null });
  await goToLastStep();
  expect(host.textContent).toContain("Windows açılışında kendiliğinden başlar");
});

test("anket yeniden yapılırken bu not çıkmaz (otomatik başlatmaya dokunulmaz)", async () => {
  useApp.setState({ profile: { wakeMin: 450, sleepMin: 1410, rmeqScore: 14, chronotype: "neither", learnedShiftMin: 0 } });
  await goToLastStep();
  expect(host.textContent).not.toContain("Windows açılışında kendiliğinden başlar");
});
