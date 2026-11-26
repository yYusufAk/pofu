/** Enter sadece odak bir düğmede/alanda değilken "Başladım" sayılır; aksi halde Enter o düğmenin kendi işini yapar. */
export function enterStartsTask(key: string, target: EventTarget | null): boolean {
  if (key !== "Enter") return false;
  if (!(target instanceof HTMLElement)) return true;
  return !target.closest("button, input, textarea, select, a, [role=menuitem]");
}
