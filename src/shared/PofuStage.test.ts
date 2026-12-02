import { describe, expect, it } from "vitest";
import { pickAct } from "./PofuStage";

describe("pickAct", () => {
  it("son üç hareketi tekrar etmez", () => {
    for (let i = 0; i < 200; i++) {
      const a = pickAct(["walk", "climb", "peek"]);
      expect(["walk", "climb", "peek"]).not.toContain(a);
    }
  });

  it("yerinde bir şey yaptıysa sonra mutlaka yer değiştirir", () => {
    for (let i = 0; i < 200; i++) {
      expect(["walk", "umbrella", "peek", "climb"]).toContain(pickAct(["walk", "hop"]));
    }
  });

  it("uzun vadede hareketleri dağıtır, zıplama azınlıkta kalır", () => {
    const history: ReturnType<typeof pickAct>[] = [];
    const count: Record<string, number> = {};
    for (let i = 0; i < 2000; i++) {
      const a = pickAct(history);
      history.push(a);
      count[a] = (count[a] ?? 0) + 1;
    }
    expect(Object.keys(count).length).toBe(7);
    expect(count.hop).toBeLessThan(2000 * 0.12);
    for (let i = 1; i < history.length; i++) expect(history[i]).not.toBe(history[i - 1]);
  });
});
