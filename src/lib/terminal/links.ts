// Which links in the terminal output Odyn opens in the browser.

/** The address to open, or null when the link is not an http or https address. */
export function webUrl(link: string): string | null {
  let url: URL;
  try {
    url = new URL(link.trim());
  } catch {
    return null;
  }
  return url.protocol === "http:" || url.protocol === "https:" ? url.href : null;
}
