/**
 * Dosya baytlarını metne çevirir. Önce katı UTF-8 denenir (BOM atılır); geçersizse Türkçe Windows/Excel'in
 * varsayılanı olan Windows-1254 kullanılır. Böylece "öğrenci" "��renci" olarak kaydedilmez.
 */
export function decodeText(bytes: Uint8Array): string {
  try {
    return new TextDecoder("utf-8", { fatal: true }).decode(bytes);
  } catch {
    return new TextDecoder("windows-1254").decode(bytes);
  }
}
